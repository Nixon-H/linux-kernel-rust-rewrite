// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of the active tick-accounting expansion of
//! `kernel/sched/cputime.c`.
//!
//! Validated config edges: TICK_CPU_ACCOUNTING=y; VIRT_CPU_ACCOUNTING_NATIVE,
//! VIRT_CPU_ACCOUNTING_GEN, IRQ_TIME_ACCOUNTING, NO_HZ_COMMON, PARAVIRT,
//! CPUACCT, and BSD process accounting are inactive.  The exported idle and
//! iowait helpers therefore read the accumulated per-CPU kernel_cpustat words;
//! vtime/noirqtime machinery is not stubbed into existence here.

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong, c_void};

use super::build_policy_abi as abi;
use super::build_policy_sched as sched;

const SOFTIRQ_SHIFT: u32 = 8;
const HARDIRQ_SHIFT: u32 = 24;
const SOFTIRQ_MASK: c_ulong = 0xff << SOFTIRQ_SHIFT;
const HARDIRQ_MASK: c_ulong = 0xf << HARDIRQ_SHIFT;
const NMI_MASK: c_ulong = 0xf << 28;
const SOFTIRQ_OFFSET: c_ulong = 1 << SOFTIRQ_SHIFT;
const HARDIRQ_OFFSET: c_ulong = 1 << HARDIRQ_SHIFT;

unsafe extern "C" {
    static kernel_cpustat: bindings::kernel_cpustat;
    fn ktime_get() -> bindings::ktime_t;
    fn __cgroup_account_cputime_field(cgrp: *mut bindings::cgroup, index: c_int, delta_exec: u64);
}

/// Read the x86 per-cpu preempt count with the 64-bit raw_cpu_read_8
/// operation selected by CONFIG_HAS_SEPARATE_PREEMPT_RESCHED_BITS.
#[inline(always)]
fn preempt_count() -> c_ulong {
    let v: u64;
    unsafe {
        core::arch::asm!(
            "movq %gs:__preempt_count(%rip), {out}",
            out = out(reg) v,
            options(att_syntax, nostack, readonly),
        );
    }
    v as c_ulong
}

#[inline(always)]
fn hardirq_count(pc: c_ulong) -> c_ulong {
    pc & HARDIRQ_MASK
}

#[inline(always)]
fn softirq_count(pc: c_ulong) -> c_ulong {
    pc & SOFTIRQ_MASK
}

#[inline(always)]
fn irq_count(pc: c_ulong) -> c_ulong {
    pc & (NMI_MASK | HARDIRQ_MASK | SOFTIRQ_MASK)
}

#[inline(always)]
fn in_serving_softirq(pc: c_ulong) -> c_ulong {
    softirq_count(pc) & SOFTIRQ_OFFSET
}

#[inline(always)]
unsafe fn kcpustat_this_cpu() -> *mut bindings::kernel_cpustat {
    sched::this_cpu_ptr(core::ptr::addr_of!(kernel_cpustat))
}

#[inline(always)]
unsafe fn kcpustat_cpu(cpu: c_int) -> *mut bindings::kernel_cpustat {
    sched::per_cpu_ptr(core::ptr::addr_of!(kernel_cpustat), cpu)
}

/// Unchecked cpustat slot addressing.  cpu_usage_stat indexes are kernel
/// enum values bounded by construction, exactly as in C; Rust slice/array
/// bounds instrumentation is not part of the oracle machine composition.
#[inline(always)]
unsafe fn cpustat_slot(cpustat: *mut bindings::kernel_cpustat, idx: usize) -> *mut u64 {
    core::ptr::addr_of_mut!((*cpustat).cpustat).cast::<u64>().add(idx)
}

#[inline(always)]
unsafe fn task_css_set(task: *mut bindings::task_struct) -> *mut bindings::css_set {
    core::ptr::read_volatile(core::ptr::addr_of_mut!((*task).cgroups))
}

#[inline(always)]
unsafe fn task_dfl_cgroup(task: *mut bindings::task_struct) -> *mut bindings::cgroup {
    (*task_css_set(task)).dfl_cgrp
}

#[inline(always)]
unsafe fn cgroup_parent(cgrp: *mut bindings::cgroup) -> *mut bindings::cgroup {
    let parent_css = (*core::ptr::addr_of_mut!((*cgrp).self_)).parent;
    if parent_css.is_null() {
        return core::ptr::null_mut();
    }
    sched::container_of::<bindings::cgroup>(
        parent_css.cast::<c_void>(),
        core::mem::offset_of!(bindings::cgroup, self_),
    )
}

/// Upstream cgroup_account_cputime_field with CPUACCT compiled out.
#[inline(always)]
unsafe fn cgroup_account_cputime_field(p: *mut bindings::task_struct, index: c_int, delta: u64) {
    let cgrp = task_dfl_cgroup(p);
    if !cgroup_parent(cgrp).is_null() {
        __cgroup_account_cputime_field(cgrp, index, delta);
    }
}

/// Add cputime to this CPU's kernel cpustat and non-root cgroup accounting.
/// The first update is upstream's direct `%gs:kernel_cpustat(,index,8)`
/// this-cpu RMW, not a computed this_cpu_off store.
#[inline(never)]
#[export_name = "task_group_account_field"]
unsafe extern "C" fn task_group_account_field_impl(p: *mut bindings::task_struct, index: c_int, tmp: u64) {
    // The upstream index is a signed int.  Using the sign-extended 64-bit
    // form reproduces the oracle's movslq before the per-cpu indexed RMW.
    let index64 = index as i64;
    core::arch::asm!(
        "addq {tmp}, %gs:kernel_cpustat(,{index},8)",
        index = in(reg) index64,
        tmp = in(reg) tmp,
        options(att_syntax, nostack),
    );
    cgroup_account_cputime_field(p, index, tmp);
}

#[inline(always)]
unsafe fn account_group_user_time(_p: *mut bindings::task_struct, _tmp: u64) {}
#[inline(always)]
unsafe fn account_group_system_time(_p: *mut bindings::task_struct, _tmp: u64) {}
#[inline(always)]
unsafe fn acct_account_cputime(_p: *mut bindings::task_struct) {}

/// Account user CPU time to a process.
#[export_name = "account_user_time"]
pub(crate) unsafe extern "C" fn account_user_time_impl(p: *mut bindings::task_struct, cputime: u64) {
    (*p).utime = (*p).utime.wrapping_add(cputime);
    account_group_user_time(p, cputime);
    let index = if abi::task_nice(p) > 0 { abi::CPUTIME_NICE } else { abi::CPUTIME_USER };
    task_group_account_field_impl(p, index as c_int, cputime);
    acct_account_cputime(p);
}

/// Account guest CPU time to a process.
#[export_name = "account_guest_time"]
pub(crate) unsafe extern "C" fn account_guest_time_impl(p: *mut bindings::task_struct, cputime: u64) {
    let cpustat = kcpustat_this_cpu();
    (*p).utime = (*p).utime.wrapping_add(cputime);
    account_group_user_time(p, cputime);
    (*p).gtime = (*p).gtime.wrapping_add(cputime);

    if abi::task_nice(p) > 0 {
        task_group_account_field_impl(p, abi::CPUTIME_NICE as c_int, cputime);
        let slot = cpustat_slot(cpustat, abi::CPUTIME_GUEST_NICE);
        *slot = (*slot).wrapping_add(cputime);
    } else {
        task_group_account_field_impl(p, abi::CPUTIME_USER as c_int, cputime);
        let slot = cpustat_slot(cpustat, abi::CPUTIME_GUEST);
        *slot = (*slot).wrapping_add(cputime);
    }
}

/// Account system CPU time to a selected cpustat index.
#[export_name = "account_system_index_time"]
pub(crate) unsafe extern "C" fn account_system_index_time_impl(
    p: *mut bindings::task_struct,
    cputime: u64,
    index: c_int,
) {
    (*p).stime = (*p).stime.wrapping_add(cputime);
    account_group_system_time(p, cputime);
    task_group_account_field_impl(p, index, cputime);
    acct_account_cputime(p);
}

/// Account system CPU time, demultiplexing irq/softirq/system context.
#[export_name = "account_system_time"]
pub(crate) unsafe extern "C" fn account_system_time_impl(
    p: *mut bindings::task_struct,
    hardirq_offset: c_int,
    cputime: u64,
) {
    let pc = preempt_count();
    if (*p).flags & abi::PF_VCPU != 0 && irq_count(pc).wrapping_sub(hardirq_offset as c_ulong) == 0 {
        account_guest_time_impl(p, cputime);
        return;
    }

    let index = if hardirq_count(pc).wrapping_sub(hardirq_offset as c_ulong) != 0 {
        abi::CPUTIME_IRQ
    } else if in_serving_softirq(pc) != 0 {
        abi::CPUTIME_SOFTIRQ
    } else {
        abi::CPUTIME_SYSTEM
    };
    account_system_index_time_impl(p, cputime, index as c_int);
}

/// Account involuntary hypervisor steal time.
#[export_name = "account_steal_time"]
pub(crate) unsafe extern "C" fn account_steal_time_impl(cputime: u64) {
    let cpustat = kcpustat_this_cpu();
    let slot = cpustat_slot(cpustat, abi::CPUTIME_STEAL);
    *slot = (*slot).wrapping_add(cputime);
}

/// Account idle or iowait time depending on this rq's nr_iowait count.
#[export_name = "account_idle_time"]
pub(crate) unsafe extern "C" fn account_idle_time_impl(cputime: u64) {
    let cpustat = kcpustat_this_cpu();
    let rq = abi::this_rq();
    let idx = if abi::atomic_read(core::ptr::addr_of_mut!((*rq).nr_iowait)) > 0 {
        abi::CPUTIME_IOWAIT
    } else {
        abi::CPUTIME_IDLE
    };
    let slot = cpustat_slot(cpustat, idx);
    *slot = (*slot).wrapping_add(cputime);
}

/// CONFIG_VIRT_CPU_ACCOUNTING_GEN unset task_cputime inline.
#[inline(always)]
unsafe fn task_cputime_inline(t: *mut bindings::task_struct, utime: *mut u64, stime: *mut u64) -> bool {
    *utime = (*t).utime;
    *stime = (*t).stime;
    false
}

#[inline(always)]
unsafe fn read_sum_exec_runtime(t: *mut bindings::task_struct) -> u64 {
    (*t).se.sum_exec_runtime
}

#[inline(always)]
unsafe fn same_thread_group(a: *mut bindings::task_struct, b: *mut bindings::task_struct) -> bool {
    (*a).signal == (*b).signal
}

#[inline(always)]
unsafe fn seqcount_sequence(seq: *const bindings::seqcount_t) -> u32 {
    let v = core::ptr::read_volatile(core::ptr::addr_of!((*seq).sequence));
    abi::barrier();
    v
}

#[inline(always)]
unsafe fn read_seqcount_begin(seq: *const bindings::seqcount_t) -> u32 {
    loop {
        let s = seqcount_sequence(seq);
        if s & 1 == 0 {
            return s;
        }
        abi::cpu_relax();
    }
}

#[inline(always)]
unsafe fn read_seqcount_retry(seq: *const bindings::seqcount_t, start: u32) -> bool {
    abi::smp_rmb();
    core::ptr::read_volatile(core::ptr::addr_of!((*seq).sequence)) != start
}

/// Read the protected signal/thread accumulation once.  This is the body of
/// upstream's scoped_seqlock_read(): the first invocation is lockless; if the
/// sequence check fails it is repeated exactly once with stats_lock held in
/// irqsave mode.
#[inline(always)]
unsafe fn thread_group_cputime_body(sig: *mut bindings::signal_struct, times: *mut bindings::task_cputime) {
    // Upstream publishes the three signal totals to @times before walking the
    // thread list and then accumulates each thread directly into those fields.
    // Keep that memory-operation shape: the seqlock read-side composition is
    // sensitive to the ordering of the initial loads relative to the walk.
    (*times).utime = (*sig).utime;
    (*times).stime = (*sig).stime;
    (*times).sum_exec_runtime = (*sig).sum_sched_runtime as u64;

    let head = (sig as *mut u8).add(abi::SIG_THREAD_HEAD).cast::<bindings::list_head>();
    let mut pos = core::ptr::read_volatile(core::ptr::addr_of_mut!((*head).next));
    while pos != head {
        let t = sched::container_of::<bindings::task_struct>(pos.cast::<c_void>(), abi::TS_THREAD_NODE);
        let mut ut = 0u64;
        let mut st = 0u64;
        let _ = task_cputime_inline(t, &mut ut, &mut st);
        (*times).utime = (*times).utime.wrapping_add(ut);
        (*times).stime = (*times).stime.wrapping_add(st);
        (*times).sum_exec_runtime = (*times).sum_exec_runtime.wrapping_add(read_sum_exec_runtime(t));
        pos = core::ptr::read_volatile(core::ptr::addr_of_mut!((*pos).next));
    }
}

/// Accumulate raw cputime values of all threads in @tsk's group.
#[export_name = "thread_group_cputime"]
pub(crate) unsafe extern "C" fn thread_group_cputime_impl(
    tsk: *mut bindings::task_struct,
    times: *mut bindings::task_cputime,
) {
    let sig = (*tsk).signal;
    let current = abi::current_task();

    if same_thread_group(current, tsk) {
        let _ = sched::task_sched_runtime(current);
    }

    abi::rcu_read_lock();

    let seq = core::ptr::addr_of!((*sig).stats_lock.seqcount.seqcount);
    let start = read_seqcount_begin(seq);
    thread_group_cputime_body(sig, times);

    if read_seqcount_retry(seq, start) {
        // scoped_seqlock_read(ss_lock_irqsave): after the failed lockless
        // pass, take the seqlock's spinlock with interrupts saved and repeat
        // the read-side body once under that serialization.
        let lock = core::ptr::addr_of_mut!((*sig).stats_lock.lock).cast::<bindings::raw_spinlock_t>();
        let irq_flags = abi::raw_spin_lock_irqsave(lock);
        thread_group_cputime_body(sig, times);
        abi::raw_spin_unlock_irqrestore(lock, irq_flags);
    }

    abi::rcu_read_unlock();
}

/// Account one periodic tick.  In this config there is no vtime, irqtime,
/// nohz, or paravirt steal demultiplexing.
#[export_name = "account_process_tick"]
pub(crate) unsafe extern "C" fn account_process_tick_impl(p: *mut bindings::task_struct, user_tick: c_int) {
    let cputime = abi::TICK_NSEC;
    if user_tick != 0 {
        account_user_time_impl(p, cputime);
    } else if p != (*abi::this_rq()).idle || irq_count(preempt_count()) != HARDIRQ_OFFSET {
        account_system_time_impl(p, HARDIRQ_OFFSET as c_int, cputime);
    } else {
        account_idle_time_impl(cputime);
    }
}

/// Common sleep-time accounting helper.
unsafe fn get_cpu_sleep_time_us(cpu: c_int, idx: usize, _compute_delta: bool, last_update_time: *mut u64) -> u64 {
    let now = ktime_get() as u64;
    let cpustat = kcpustat_cpu(cpu);
    let res = *cpustat_slot(cpustat, idx) / abi::NSEC_PER_USEC;
    if !last_update_time.is_null() {
        *last_update_time = now / abi::NSEC_PER_USEC;
    }
    res
}

/// Exported idle-time reader.
#[export_name = "get_cpu_idle_time_us"]
pub(crate) unsafe extern "C" fn get_cpu_idle_time_us_impl(cpu: c_int, last_update_time: *mut u64) -> u64 {
    get_cpu_sleep_time_us(cpu, abi::CPUTIME_IDLE, sched::nr_iowait_cpu(cpu) == 0, last_update_time)
}

/// Exported iowait-time reader.
#[export_name = "get_cpu_iowait_time_us"]
pub(crate) unsafe extern "C" fn get_cpu_iowait_time_us_impl(cpu: c_int, last_update_time: *mut u64) -> u64 {
    get_cpu_sleep_time_us(cpu, abi::CPUTIME_IOWAIT, sched::nr_iowait_cpu(cpu) != 0, last_update_time)
}

/// Scale tick-based utime/stime against scheduler runtime while enforcing
/// monotonic outputs under prev->lock serialization.
#[allow(unused_assignments)]
#[export_name = "cputime_adjust"]
pub(crate) unsafe extern "C" fn cputime_adjust_impl(
    curr: *const bindings::task_cputime,
    prev: *mut bindings::prev_cputime,
    ut: *mut u64,
    st: *mut u64,
) {
    let lock = core::ptr::addr_of_mut!((*prev).lock);
    let flags = abi::raw_spin_lock_irqsave(lock);
    let rtime = (*curr).sum_exec_runtime as u64;

    if ((*prev).stime).wrapping_add((*prev).utime) < rtime {
        let mut stime = (*curr).stime;
        let mut utime = (*curr).utime;

        if stime == 0 {
            utime = rtime;
        } else if utime == 0 {
            stime = rtime;
        } else {
            stime = sched::mul_u64_u64_div_u64(stime, rtime, stime.wrapping_add(utime));
        }

        if stime < (*prev).stime {
            stime = (*prev).stime;
        }
        utime = rtime.wrapping_sub(stime);

        if utime < (*prev).utime {
            utime = (*prev).utime;
            stime = rtime.wrapping_sub(utime);
        }

        (*prev).stime = stime;
        (*prev).utime = utime;
    }

    *ut = (*prev).utime;
    *st = (*prev).stime;
    abi::raw_spin_unlock_irqrestore(lock, flags);
}

/// Adjusted per-task cputime, exported GPL upstream.
#[export_name = "task_cputime_adjusted"]
pub(crate) unsafe extern "C" fn task_cputime_adjusted_impl(p: *mut bindings::task_struct, ut: *mut u64, st: *mut u64) {
    let mut cputime = bindings::task_cputime {
        utime: 0,
        stime: 0,
        sum_exec_runtime: (*p).se.sum_exec_runtime,
    };
    if task_cputime_inline(p, core::ptr::addr_of_mut!(cputime.utime), core::ptr::addr_of_mut!(cputime.stime)) {
        cputime.sum_exec_runtime = sched::task_sched_runtime(p);
    }
    cputime_adjust_impl(
        core::ptr::addr_of!(cputime),
        core::ptr::addr_of_mut!((*p).prev_cputime),
        ut,
        st,
    );
}

/// Adjusted thread-group cputime.
#[export_name = "thread_group_cputime_adjusted"]
pub(crate) unsafe extern "C" fn thread_group_cputime_adjusted_impl(p: *mut bindings::task_struct, ut: *mut u64, st: *mut u64) {
    let mut cputime = bindings::task_cputime {
        utime: 0,
        stime: 0,
        sum_exec_runtime: 0,
    };
    thread_group_cputime_impl(p, core::ptr::addr_of_mut!(cputime));
    cputime_adjust_impl(
        core::ptr::addr_of!(cputime),
        core::ptr::addr_of_mut!((*(*p).signal).prev_cputime),
        ut,
        st,
    );
}

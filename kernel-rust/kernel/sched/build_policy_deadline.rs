// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of the active CONFIG_SCHED_CLASS_EXT=n
//! expansion of `kernel/sched/deadline.c`.
//!
//! This implements the complete EDF+CBS class, including GRUB accounting,
//! zero-lag inactive timers, deferrable fair-server state transitions,
//! push/pull deadline balancing, root-domain bandwidth accounting, and the
//! parameter-validation interfaces used by the scheduler syscalls.

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong, c_void};

use super::build_policy_abi as abi;
use super::build_policy_cpudeadline as cpudl;
use super::build_policy_pelt as pelt;
use super::build_policy_rt as rt;
use super::build_policy_sched as sched;

const ENQUEUE_WAKEUP: c_int = 0x1;
const ENQUEUE_RESTORE: c_int = 0x2;
const ENQUEUE_MOVE: c_int = 0x4;
const ENQUEUE_MIGRATING: c_int = 0x10;
const ENQUEUE_REPLENISH: c_int = 0x2_0000;
const ENQUEUE_MIGRATED: c_int = 0x4_0000;
const DEQUEUE_SLEEP: c_int = 0x1;
const DEQUEUE_SAVE: c_int = 0x2;
const DEQUEUE_MIGRATING: c_int = 0x10;
const WF_TTWU: c_int = 0x8;
const DL_MAX_TRIES: c_int = 3;
const DL_SCALE: u32 = 10;
const BW_SHIFT: u32 = 20;
const RATIO_SHIFT: u32 = 8;
const NSEC_PER_USEC: u64 = 1_000;
const NSEC_PER_MSEC: u64 = 1_000_000;
const DL_SERVER_MIN_RES: u64 = NSEC_PER_MSEC;

unsafe extern "C" {
    static sysctl_sched_dl_period_max: c_uint;
    static sysctl_sched_dl_period_min: c_uint;
}

#[export_name = "dl_cookie"]
pub(crate) static mut DL_COOKIE: u64 = 0;

unsafe extern "C" {
    static mut dl_push_head: abi::BalanceCallback;
    static mut dl_pull_head: abi::BalanceCallback;
    static mut local_cpu_mask_dl: c_ulong;
}

#[link_section = ".data..once"]
#[export_name = "__already_done.0"]
static mut REPLENISH_LAG_ONCE: u8 = 0;
#[link_section = ".data..once"]
#[export_name = "__already_done.1"]
static mut DEBOOST_ONCE: u8 = 0;

const REPLENISH_LAG_MSG: &[u8] = b"sched: DL replenish lagged too much\n\0";
const DEBOOST_MSG: &[u8] = b"sched: DL de-boosted task PID %d: REPLENISH flag missing\n\0";

#[inline(always)]
unsafe fn rq_of_dl_rq(dl_rq: *mut abi::DlRunqueue) -> sched::RqPtr {
    sched::container_of::<abi::RunqueueMirror>(
        dl_rq.cast::<c_void>(),
        core::mem::offset_of!(abi::RunqueueMirror, dl),
    )
}

#[inline(never)]
#[export_name = "rq_of_dl_se"]
unsafe fn rq_of_dl_se(dl_se: *mut bindings::sched_dl_entity) -> sched::RqPtr {
    if dl_server(dl_se) {
        (*dl_se).rq.cast::<abi::RunqueueMirror>()
    } else {
        sched::task_rq(dl_task_of(dl_se))
    }
}

#[inline(always)]
unsafe fn dl_rq_of_se(dl_se: *mut bindings::sched_dl_entity) -> *mut abi::DlRunqueue {
    core::ptr::addr_of_mut!((*rq_of_dl_se(dl_se)).dl)
}

#[inline(never)]
#[export_name = "dl_task_of"]
unsafe fn dl_task_of(dl_se: *mut bindings::sched_dl_entity) -> sched::TaskPtr {
    sched::container_of::<bindings::task_struct>(
        dl_se.cast::<c_void>(),
        core::mem::offset_of!(bindings::task_struct, dl),
    )
}

#[inline(always)]
unsafe fn dl_server(dl_se: *mut bindings::sched_dl_entity) -> bool {
    sched::dlse_get_server(dl_se)
}

#[inline(always)]
unsafe fn dl_server_active(dl_se: *mut bindings::sched_dl_entity) -> bool {
    sched::dlse_get_server_active(dl_se)
}

#[inline(always)]
unsafe fn dl_entity_is_special(dl_se: *mut bindings::sched_dl_entity) -> bool {
    (*dl_se).flags & sched::SCHED_FLAG_SUGOV_VAL != 0
}

#[inline(always)]
unsafe fn pi_of(dl_se: *mut bindings::sched_dl_entity) -> *mut bindings::sched_dl_entity {
    dl_se
}

#[inline(always)]
fn is_dl_boosted(_dl_se: *mut bindings::sched_dl_entity) -> bool {
    false
}

#[inline(never)]
#[export_name = "dl_entity_preempt"]
unsafe fn dl_entity_preempt(a: *mut bindings::sched_dl_entity, b: *mut bindings::sched_dl_entity) -> bool {
    dl_entity_is_special(a) || sched::dl_time_before((*a).deadline, (*b).deadline)
}

#[inline(always)]
unsafe fn on_dl_rq(dl_se: *mut bindings::sched_dl_entity) -> bool {
    !sched::rb_empty_node(core::ptr::addr_of!((*dl_se).rb_node))
}

#[inline(always)]
unsafe fn dl_is_implicit(dl_se: *mut bindings::sched_dl_entity) -> bool {
    (*dl_se).dl_deadline == (*dl_se).dl_period
}

#[inline(always)]
unsafe fn global_rt_period() -> u64 {
    (core::ptr::read_volatile(core::ptr::addr_of!(rt::SYSCTL_SCHED_RT_PERIOD)) as u64).wrapping_mul(1_000)
}

#[inline(never)]
#[export_name = "global_rt_runtime"]
unsafe fn global_rt_runtime() -> u64 {
    let v = core::ptr::read_volatile(core::ptr::addr_of!(rt::SYSCTL_SCHED_RT_RUNTIME));
    if v < 0 { sched::RUNTIME_INF_VAL } else { (v as u64).wrapping_mul(1_000) }
}

#[inline(never)]
#[export_name = "dl_bw_of"]
unsafe fn dl_bw_of(i: c_int) -> *mut abi::DlBwMirror {
    core::ptr::addr_of_mut!((*(*abi::cpu_rq(i)).rd).dl_bw)
}

#[inline(never)]
#[export_name = "dl_bw_cpus"]
unsafe fn dl_bw_cpus(i: c_int) -> c_int {
    let rd = (*abi::cpu_rq(i)).rd;
    sched::cpumask_weight_and(core::ptr::addr_of!((*rd).span), abi::cpu_active_mask_ptr())
}

#[inline(never)]
#[export_name = "__dl_bw_capacity"]
unsafe fn __dl_bw_capacity(mask: *const bindings::cpumask) -> c_ulong {
    let mut cap = 0u64;
    let mut cpu = 0;
    loop {
        cpu = abi::cpumask_next_and(cpu, mask, abi::cpu_active_mask_ptr());
        if cpu >= abi::small_cpumask_bits() {
            break;
        }
        cap = cap.wrapping_add(sched::arch_scale_cpu_capacity(cpu) as u64);
        cpu = cpu.wrapping_add(1);
    }
    cap as c_ulong
}

#[inline(never)]
#[export_name = "dl_bw_capacity"]
unsafe fn dl_bw_capacity(i: c_int) -> c_ulong {
    if !sched::sched_asym_cpucap_active()
        && sched::arch_scale_cpu_capacity(i) as u64 == (1u64 << abi::SCHED_CAPACITY_SHIFT)
    {
        (dl_bw_cpus(i) as c_ulong) << abi::SCHED_CAPACITY_SHIFT
    } else {
        __dl_bw_capacity(core::ptr::addr_of!((*(*abi::cpu_rq(i)).rd).span))
    }
}

/// Return whether this root domain was already visited for @cookie.
#[export_name = "dl_bw_visited"]
pub(crate) unsafe extern "C" fn dl_bw_visited_impl(cpu: c_int, cookie: u64) -> bool {
    let rd = (*abi::cpu_rq(cpu)).rd;
    if (*rd).visit_cookie == cookie {
        return true;
    }
    (*rd).visit_cookie = cookie;
    false
}

#[inline(never)]
#[export_name = "__dl_update"]
unsafe extern "C" fn __dl_update_impl(dl_b: *mut abi::DlBwMirror, bw: i64) {
    let rd = sched::container_of::<abi::RootDomain>(
        dl_b.cast::<c_void>(),
        core::mem::offset_of!(abi::RootDomain, dl_bw),
    );
    let mut cpu = 0;
    loop {
        cpu = abi::cpumask_next_and(cpu, core::ptr::addr_of!((*rd).span), abi::cpu_active_mask_ptr());
        if cpu >= abi::small_cpumask_bits() {
            break;
        }
        (*abi::cpu_rq(cpu)).dl.extra_bw = (*abi::cpu_rq(cpu)).dl.extra_bw.wrapping_add(bw as u64);
        cpu = cpu.wrapping_add(1);
    }
}

#[inline(never)]
#[export_name = "__dl_sub"]
unsafe extern "C" fn __dl_sub_impl(dl_b: *mut abi::DlBwMirror, tsk_bw: u64, cpus: c_int) {
    (*dl_b).total_bw = (*dl_b).total_bw.wrapping_sub(tsk_bw);
    let delta = sched::div_s32_machine(tsk_bw as u32 as i32, cpus) as i64;
    __dl_update_impl(dl_b, delta);
}

#[inline(never)]
#[export_name = "__dl_add"]
unsafe extern "C" fn __dl_add_impl(dl_b: *mut abi::DlBwMirror, tsk_bw: u64, cpus: c_int) {
    (*dl_b).total_bw = (*dl_b).total_bw.wrapping_add(tsk_bw);
    let delta = sched::div_s32_machine(tsk_bw as u32 as i32, cpus) as i64;
    __dl_update_impl(dl_b, delta.wrapping_neg());
}

#[inline(never)]
#[export_name = "__dl_overflow"]
unsafe extern "C" fn __dl_overflow_impl(dl_b: *mut abi::DlBwMirror, cap: c_ulong, old_bw: u64, new_bw: u64) -> bool {
    (*dl_b).bw != u64::MAX
        && sched::cap_scale((*dl_b).bw, cap)
            < (*dl_b).total_bw.wrapping_sub(old_bw).wrapping_add(new_bw)
}

#[inline(always)]
unsafe extern "C" fn __add_running_bw_impl(dl_bw: u64, dl_rq: *mut abi::DlRunqueue) {
    (*dl_rq).running_bw = (*dl_rq).running_bw.wrapping_add(dl_bw);
    sched::cpufreq_update_util(rq_of_dl_rq(dl_rq), 0);
}

#[inline(always)]
unsafe extern "C" fn __sub_running_bw_impl(dl_bw: u64, dl_rq: *mut abi::DlRunqueue) {
    let old = (*dl_rq).running_bw;
    (*dl_rq).running_bw = old.wrapping_sub(dl_bw);
    if (*dl_rq).running_bw > old {
        (*dl_rq).running_bw = 0;
    }
    sched::cpufreq_update_util(rq_of_dl_rq(dl_rq), 0);
}

#[inline(always)]
unsafe extern "C" fn __add_rq_bw_impl(dl_bw: u64, dl_rq: *mut abi::DlRunqueue) {
    (*dl_rq).this_bw = (*dl_rq).this_bw.wrapping_add(dl_bw);
}

#[inline(always)]
unsafe extern "C" fn __sub_rq_bw_impl(dl_bw: u64, dl_rq: *mut abi::DlRunqueue) {
    let old = (*dl_rq).this_bw;
    (*dl_rq).this_bw = old.wrapping_sub(dl_bw);
    if (*dl_rq).this_bw > old {
        (*dl_rq).this_bw = 0;
    }
}

#[inline(never)]
#[export_name = "add_rq_bw"]
unsafe extern "C" fn add_rq_bw_impl(dl_se: *mut bindings::sched_dl_entity, dl_rq: *mut abi::DlRunqueue) {
    if !dl_entity_is_special(dl_se) {
        __add_rq_bw_impl((*dl_se).dl_bw, dl_rq);
    }
}

#[inline(never)]
#[export_name = "sub_rq_bw"]
unsafe extern "C" fn sub_rq_bw_impl(dl_se: *mut bindings::sched_dl_entity, dl_rq: *mut abi::DlRunqueue) {
    if !dl_entity_is_special(dl_se) {
        __sub_rq_bw_impl((*dl_se).dl_bw, dl_rq);
    }
}

#[inline(never)]
#[export_name = "add_running_bw"]
unsafe extern "C" fn add_running_bw_impl(dl_se: *mut bindings::sched_dl_entity, dl_rq: *mut abi::DlRunqueue) {
    if !dl_entity_is_special(dl_se) {
        __add_running_bw_impl((*dl_se).dl_bw, dl_rq);
    }
}

#[inline(never)]
#[export_name = "sub_running_bw"]
unsafe extern "C" fn sub_running_bw_impl(dl_se: *mut bindings::sched_dl_entity, dl_rq: *mut abi::DlRunqueue) {
    if !dl_entity_is_special(dl_se) {
        __sub_running_bw_impl((*dl_se).dl_bw, dl_rq);
    }
}

#[inline(never)]
#[export_name = "dl_rq_change_utilization"]
unsafe extern "C" fn dl_rq_change_utilization_impl(rq: sched::RqPtr, dl_se: *mut bindings::sched_dl_entity, new_bw: u64) {
    if sched::dlse_get_non_contending(dl_se) {
        sub_running_bw_impl(dl_se, core::ptr::addr_of_mut!((*rq).dl));
        sched::dlse_set_non_contending(dl_se, false);
        if sched::hrtimer_try_to_cancel(core::ptr::addr_of_mut!((*dl_se).inactive_timer)) == 1 && !dl_server(dl_se) {
            sched::put_task_struct(dl_task_of(dl_se));
        }
    }
    __sub_rq_bw_impl((*dl_se).dl_bw, core::ptr::addr_of_mut!((*rq).dl));
    __add_rq_bw_impl(new_bw, core::ptr::addr_of_mut!((*rq).dl));
}

#[inline(always)]
unsafe fn cancel_dl_timer(dl_se: *mut bindings::sched_dl_entity, timer: *mut bindings::hrtimer) {
    if sched::hrtimer_try_to_cancel(timer) == 1 && !dl_server(dl_se) {
        sched::put_task_struct(dl_task_of(dl_se));
    }
}

#[inline(always)]
unsafe fn cancel_replenish_timer(dl_se: *mut bindings::sched_dl_entity) {
    cancel_dl_timer(dl_se, core::ptr::addr_of_mut!((*dl_se).dl_timer));
}

#[inline(always)]
unsafe fn cancel_inactive_timer(dl_se: *mut bindings::sched_dl_entity) {
    cancel_dl_timer(dl_se, core::ptr::addr_of_mut!((*dl_se).inactive_timer));
}

#[inline(never)]
unsafe fn dl_change_utilization(p: sched::TaskPtr, new_bw: u64) {
    if sched::task_on_rq_queued(p) {
        return;
    }
    dl_rq_change_utilization_impl(sched::task_rq(p), core::ptr::addr_of_mut!((*p).dl), new_bw);
}

#[inline(always)]
unsafe extern "C" fn __dl_clear_params_impl(dl_se: *mut bindings::sched_dl_entity) {
    (*dl_se).dl_runtime = 0;
    (*dl_se).dl_deadline = 0;
    (*dl_se).dl_period = 0;
    (*dl_se).flags = 0;
    (*dl_se).dl_bw = 0;
    (*dl_se).dl_density = 0;
    sched::dlse_set_throttled(dl_se, false);
    sched::dlse_set_yielded(dl_se, false);
    sched::dlse_set_non_contending(dl_se, false);
    sched::dlse_set_overrun(dl_se, false);
    sched::dlse_set_server(dl_se, false);
    sched::dlse_set_defer(dl_se, false);
    sched::dlse_set_defer_running(dl_se, false);
    sched::dlse_set_defer_armed(dl_se, false);
}

/// Move a blocked DL reservation into active-noncontending state.
#[inline(never)]
#[export_name = "task_non_contending"]
unsafe extern "C" fn task_non_contending_impl(dl_se: *mut bindings::sched_dl_entity, dl_task: bool) {
    let timer = core::ptr::addr_of_mut!((*dl_se).inactive_timer);
    let rq = rq_of_dl_se(dl_se);
    let dl_rq = core::ptr::addr_of_mut!((*rq).dl);

    if (*dl_se).dl_runtime == 0 || dl_entity_is_special(dl_se) {
        return;
    }

    // Upstream arithmetic is 64-bit wrapping C arithmetic: the s64/u64
    // multiply is modulo 2^64, and div64_long() then reinterprets both
    // operands as signed 64-bit values for a hardware idiv.  No 128-bit
    // helper exists in the x86-64 oracle.
    let numerator = ((*dl_se).runtime as u64).wrapping_mul((*dl_se).dl_period);
    let quotient = sched::div64_s64_machine(numerator as i64, (*dl_se).dl_runtime as i64);
    let mut zerolag_time = ((*dl_se).deadline as i64).wrapping_sub(quotient);
    zerolag_time = zerolag_time.wrapping_sub(abi::rq_clock(rq) as i64);

    if zerolag_time < 0 || sched::hrtimer_active(timer) != 0 {
        if dl_server(dl_se) {
            sub_running_bw_impl(dl_se, dl_rq);
        } else {
            let p = dl_task_of(dl_se);
            if dl_task {
                sub_running_bw_impl(dl_se, dl_rq);
            }
            // Keep the two upstream READ_ONCE(p->__state) operations separate:
            // the first is short-circuited entirely when !dl_task, and the
            // second is a fresh volatile read rather than a reuse of the first
            // snapshot.  The state can race with exit/reaping and the oracle
            // preserves both loads.
            if !dl_task || core::ptr::read_volatile(core::ptr::addr_of!((*p).__state)) == bindings::TASK_DEAD {
                let dl_b = dl_bw_of(sched::task_cpu(p));
                if dl_task && core::ptr::read_volatile(core::ptr::addr_of!((*p).__state)) == bindings::TASK_DEAD {
                    sub_rq_bw_impl(dl_se, core::ptr::addr_of_mut!((*rq).dl));
                }
                abi::raw_spin_lock(core::ptr::addr_of_mut!((*dl_b).lock).cast::<bindings::raw_spinlock_t>());
                __dl_sub_impl(dl_b, (*dl_se).dl_bw, dl_bw_cpus(sched::task_cpu(p)));
                abi::raw_spin_unlock(core::ptr::addr_of_mut!((*dl_b).lock).cast::<bindings::raw_spinlock_t>());
                __dl_clear_params_impl(dl_se);
            }
        }
        return;
    }

    sched::dlse_set_non_contending(dl_se, true);
    if !dl_server(dl_se) {
        sched::get_task_struct(dl_task_of(dl_se));
    }
    sched::hrtimer_start(timer, zerolag_time, bindings::hrtimer_mode_HRTIMER_MODE_REL_HARD);
}

/// Move a waking reservation back into contending accounting.
#[inline(never)]
#[export_name = "task_contending"]
unsafe extern "C" fn task_contending_impl(dl_se: *mut bindings::sched_dl_entity, flags: c_int) {
    let dl_rq = dl_rq_of_se(dl_se);
    if (*dl_se).dl_runtime == 0 {
        return;
    }
    if flags & ENQUEUE_MIGRATED != 0 {
        add_rq_bw_impl(dl_se, dl_rq);
    }
    if sched::dlse_get_non_contending(dl_se) {
        sched::dlse_set_non_contending(dl_se, false);
        cancel_inactive_timer(dl_se);
    } else {
        add_running_bw_impl(dl_se, dl_rq);
    }
}

#[inline(always)]
unsafe fn is_leftmost(dl_se: *mut bindings::sched_dl_entity, dl_rq: *mut abi::DlRunqueue) -> bool {
    sched::rb_first_cached(core::ptr::addr_of!((*dl_rq).root)) == core::ptr::addr_of_mut!((*dl_se).rb_node)
}

#[inline(never)]
#[export_name = "init_dl_rq_bw_ratio"]
unsafe fn init_dl_rq_bw_ratio_impl(dl_rq: *mut abi::DlRunqueue) {
    if global_rt_runtime() == sched::RUNTIME_INF_VAL {
        (*dl_rq).bw_ratio = 1u64 << RATIO_SHIFT;
        (*dl_rq).max_bw = 1u64 << BW_SHIFT;
        (*dl_rq).extra_bw = 1u64 << BW_SHIFT;
    } else {
        (*dl_rq).bw_ratio = sched::to_ratio(global_rt_runtime(), global_rt_period()) >> (BW_SHIFT - RATIO_SHIFT);
        (*dl_rq).max_bw = sched::to_ratio(global_rt_period(), global_rt_runtime());
        (*dl_rq).extra_bw = (*dl_rq).max_bw;
    }
}

/// Initialize deadline root-domain bandwidth state.
#[export_name = "init_dl_bw"]
pub(crate) unsafe extern "C" fn init_dl_bw_impl(dl_b: *mut abi::DlBwMirror) {
    *core::ptr::addr_of_mut!((*dl_b).lock) = abi::RawSpinLockWord(0);
    if global_rt_runtime() == sched::RUNTIME_INF_VAL {
        (*dl_b).bw = u64::MAX;
    } else {
        (*dl_b).bw = sched::to_ratio(global_rt_period(), global_rt_runtime());
    }
    (*dl_b).total_bw = 0;
}

/// Initialize one per-CPU deadline runqueue.
#[export_name = "init_dl_rq"]
pub(crate) unsafe extern "C" fn init_dl_rq_impl(dl_rq: *mut abi::DlRunqueue) {
    (*dl_rq).root.rb_root.rb_node = core::ptr::null_mut();
    (*dl_rq).root.rb_leftmost = core::ptr::null_mut();
    (*dl_rq).earliest_dl_curr = 0;
    (*dl_rq).earliest_dl_next = 0;
    (*dl_rq).overloaded = false;
    (*dl_rq).pushable_dl_tasks_root.rb_root.rb_node = core::ptr::null_mut();
    (*dl_rq).pushable_dl_tasks_root.rb_leftmost = core::ptr::null_mut();
    (*dl_rq).running_bw = 0;
    (*dl_rq).this_bw = 0;
    (*dl_rq).extra_bw = 0;
    (*dl_rq).max_bw = 0;
    (*dl_rq).bw_ratio = 0;
    (*dl_rq).dl_nr_running = 0;
    (*dl_rq).curr = core::ptr::null_mut();
    init_dl_rq_bw_ratio_impl(dl_rq);
}

#[inline(always)]
unsafe fn dl_overloaded(rq: sched::RqPtr) -> c_int {
    abi::atomic_read(core::ptr::addr_of!((*(*rq).rd).dlo_count))
}

#[inline(always)]
unsafe fn dl_set_overload(rq: sched::RqPtr) {
    if (*rq).online == 0 {
        return;
    }
    let rd = (*rq).rd;
    sched::cpumask_set_cpu((*rq).cpu, core::ptr::addr_of_mut!((*rd).dlo_mask));
    abi::smp_wmb();
    abi::atomic_inc(core::ptr::addr_of_mut!((*rd).dlo_count));
}

#[inline(always)]
unsafe fn dl_clear_overload(rq: sched::RqPtr) {
    if (*rq).online == 0 {
        return;
    }
    let rd = (*rq).rd;
    abi::atomic_dec(core::ptr::addr_of_mut!((*rd).dlo_count));
    sched::cpumask_clear_cpu((*rq).cpu, core::ptr::addr_of_mut!((*rd).dlo_mask));
}

#[inline(always)]
unsafe fn node_2_pdl(node: *mut bindings::rb_node) -> sched::TaskPtr {
    sched::container_of::<bindings::task_struct>(
        node.cast::<c_void>(),
        core::mem::offset_of!(bindings::task_struct, pushable_dl_tasks),
    )
}

#[inline(always)]
unsafe fn node_2_dle(node: *mut bindings::rb_node) -> *mut bindings::sched_dl_entity {
    sched::container_of::<bindings::sched_dl_entity>(
        node.cast::<c_void>(),
        core::mem::offset_of!(bindings::sched_dl_entity, rb_node),
    )
}

unsafe fn pushable_less(a: *mut bindings::rb_node, b: *const bindings::rb_node) -> bool {
    dl_entity_preempt(
        core::ptr::addr_of_mut!((*node_2_pdl(a)).dl),
        core::ptr::addr_of_mut!((*node_2_pdl(b as *mut bindings::rb_node)).dl),
    )
}

#[inline(always)]
unsafe fn has_pushable_dl_tasks(rq: sched::RqPtr) -> bool {
    !sched::rb_empty_root(core::ptr::addr_of!((*rq).dl.pushable_dl_tasks_root.rb_root))
}

/// Insert @p in the deadline pushable rb-tree.
#[inline(never)]
#[export_name = "enqueue_pushable_dl_task"]
unsafe extern "C" fn enqueue_pushable_dl_task_impl(rq: sched::RqPtr, p: sched::TaskPtr) {
    let leftmost = sched::rb_add_cached(
        core::ptr::addr_of_mut!((*p).pushable_dl_tasks),
        core::ptr::addr_of_mut!((*rq).dl.pushable_dl_tasks_root),
        pushable_less,
    );
    if !leftmost.is_null() {
        (*rq).dl.earliest_dl_next = (*p).dl.deadline;
    }
    if !(*rq).dl.overloaded {
        dl_set_overload(rq);
        (*rq).dl.overloaded = true;
    }
}

/// Remove @p from the deadline pushable rb-tree.
#[inline(never)]
#[export_name = "dequeue_pushable_dl_task"]
unsafe extern "C" fn dequeue_pushable_dl_task_impl(rq: sched::RqPtr, p: sched::TaskPtr) {
    let node = core::ptr::addr_of_mut!((*p).pushable_dl_tasks);
    if sched::rb_empty_node(node) {
        return;
    }
    let root = core::ptr::addr_of_mut!((*rq).dl.pushable_dl_tasks_root);
    let leftmost = sched::rb_erase_cached(node, root);
    if !leftmost.is_null() {
        (*rq).dl.earliest_dl_next = (*node_2_pdl(leftmost)).dl.deadline;
    }
    sched::rb_clear_node(node);
    if !has_pushable_dl_tasks(rq) && (*rq).dl.overloaded {
        dl_clear_overload(rq);
        (*rq).dl.overloaded = false;
    }
}

#[inline(always)]
unsafe fn need_pull_dl_task(rq: sched::RqPtr, prev: sched::TaskPtr) -> bool {
    (*rq).online != 0 && sched::dl_task(prev)
}

#[inline(always)]
unsafe fn deadline_queue_push_tasks(rq: sched::RqPtr) {
    if !has_pushable_dl_tasks(rq) {
        return;
    }
    let head = sched::per_cpu_ptr(core::ptr::addr_of!(dl_push_head), (*rq).cpu);
    sched::queue_balance_callback(rq, head, push_dl_tasks_impl);
}

#[inline(never)]
#[export_name = "deadline_queue_pull_task"]
unsafe fn deadline_queue_pull_task(rq: sched::RqPtr) {
    let head = sched::per_cpu_ptr(core::ptr::addr_of!(dl_pull_head), (*rq).cpu);
    sched::queue_balance_callback(rq, head, pull_dl_task_impl);
}

/// Offline migration helper for a throttled/non-contending deadline task.
#[inline(always)]
unsafe extern "C" fn dl_task_offline_migration_impl(rq: sched::RqPtr, p: sched::TaskPtr) -> sched::RqPtr {
    let mut later_rq = find_lock_later_rq_impl(p, rq);
    if later_rq.is_null() {
        let mut cpu = sched::cpumask_first_and(abi::cpu_active_mask_ptr(), (*p).cpus_ptr.cast::<bindings::cpumask>());
        if cpu >= abi::nr_cpu_ids_value() {
            cpu = abi::cpumask_first(abi::cpu_active_mask_ptr());
        }
        later_rq = abi::cpu_rq(cpu);
        sched::double_lock_balance(rq, later_rq);
    }

    if sched::dlse_get_non_contending(core::ptr::addr_of_mut!((*p).dl))
        || sched::dlse_get_throttled(core::ptr::addr_of_mut!((*p).dl))
    {
        sub_running_bw_impl(core::ptr::addr_of_mut!((*p).dl), core::ptr::addr_of_mut!((*rq).dl));
        sub_rq_bw_impl(core::ptr::addr_of_mut!((*p).dl), core::ptr::addr_of_mut!((*rq).dl));
        add_rq_bw_impl(core::ptr::addr_of_mut!((*p).dl), core::ptr::addr_of_mut!((*later_rq).dl));
        add_running_bw_impl(core::ptr::addr_of_mut!((*p).dl), core::ptr::addr_of_mut!((*later_rq).dl));
    } else {
        sub_rq_bw_impl(core::ptr::addr_of_mut!((*p).dl), core::ptr::addr_of_mut!((*rq).dl));
        add_rq_bw_impl(core::ptr::addr_of_mut!((*p).dl), core::ptr::addr_of_mut!((*later_rq).dl));
    }

    let mut dl_b = core::ptr::addr_of_mut!((*(*rq).rd).dl_bw);
    abi::raw_spin_lock(core::ptr::addr_of_mut!((*dl_b).lock).cast::<bindings::raw_spinlock_t>());
    __dl_sub_impl(dl_b, (*p).dl.dl_bw, sched::cpumask_weight(core::ptr::addr_of!((*(*rq).rd).span)));
    abi::raw_spin_unlock(core::ptr::addr_of_mut!((*dl_b).lock).cast::<bindings::raw_spinlock_t>());

    dl_b = core::ptr::addr_of_mut!((*(*later_rq).rd).dl_bw);
    abi::raw_spin_lock(core::ptr::addr_of_mut!((*dl_b).lock).cast::<bindings::raw_spinlock_t>());
    __dl_add_impl(dl_b, (*p).dl.dl_bw, sched::cpumask_weight(core::ptr::addr_of!((*(*later_rq).rd).span)));
    abi::raw_spin_unlock(core::ptr::addr_of_mut!((*dl_b).lock).cast::<bindings::raw_spinlock_t>());

    sched::set_task_cpu(p, (*later_rq).cpu as c_uint);
    sched::double_unlock_balance(later_rq, rq);
    later_rq
}

#[inline(always)]
unsafe fn replenish_dl_new_period_impl(dl_se: *mut bindings::sched_dl_entity, rq: sched::RqPtr) {
    (*dl_se).deadline = abi::rq_clock(rq).wrapping_add((*pi_of(dl_se)).dl_deadline);
    (*dl_se).runtime = (*pi_of(dl_se)).dl_runtime as i64;
    if sched::dlse_get_defer(dl_se) && !sched::dlse_get_defer_running(dl_se) {
        sched::dlse_set_throttled(dl_se, true);
        sched::dlse_set_defer_armed(dl_se, true);
    }
}

/// Establish a fresh deadline/runtime pair for a newly activated entity.
#[inline(never)]
#[export_name = "setup_new_dl_entity"]
unsafe extern "C" fn setup_new_dl_entity_impl(dl_se: *mut bindings::sched_dl_entity) {
    let rq = rq_of_dl_se(dl_se);
    if sched::dlse_get_throttled(dl_se) {
        return;
    }
    replenish_dl_new_period_impl(dl_se, rq);
}

#[inline(never)]
unsafe fn dl_entity_overflow_impl(dl_se: *mut bindings::sched_dl_entity, t: u64) -> bool {
    let pi = pi_of(dl_se);
    // The right multiplicand is an arithmetic signed shift in the C oracle:
    // `dl_se->runtime >> DL_SCALE` is performed in s64 before the usual
    // unsigned conversion for the multiplication.  A logical u64 shift would
    // decode negative overrun runtime differently and can reuse a deadline
    // that CBS must discard.
    let runtime_scaled = ((*dl_se).runtime >> DL_SCALE) as u64;
    let left = ((*pi).dl_deadline >> DL_SCALE).wrapping_mul(runtime_scaled);
    let right = ((*dl_se).deadline.wrapping_sub(t) >> DL_SCALE).wrapping_mul((*pi).dl_runtime >> DL_SCALE);
    sched::dl_time_before(right, left)
}

/// CBS replenishment, including deferrable-server zero-laxity handling.
#[inline(never)]
#[export_name = "replenish_dl_entity"]
unsafe extern "C" fn replenish_dl_entity_impl(dl_se: *mut bindings::sched_dl_entity) {
    let rq = rq_of_dl_se(dl_se);

    if (*dl_se).dl_deadline == 0
        || (sched::dlse_get_defer_armed(dl_se) && dl_entity_overflow_impl(dl_se, abi::rq_clock(rq)))
    {
        (*dl_se).deadline = abi::rq_clock(rq).wrapping_add((*pi_of(dl_se)).dl_deadline);
        (*dl_se).runtime = (*pi_of(dl_se)).dl_runtime as i64;
    }

    if sched::dlse_get_yielded(dl_se) && (*dl_se).runtime > 0 {
        (*dl_se).runtime = 0;
    }

    while (*dl_se).runtime <= 0 {
        (*dl_se).deadline = (*dl_se).deadline.wrapping_add((*pi_of(dl_se)).dl_period);
        (*dl_se).runtime = (*dl_se).runtime.wrapping_add((*pi_of(dl_se)).dl_runtime as i64);
    }

    if sched::dl_time_before((*dl_se).deadline, abi::rq_clock(rq)) {
        if REPLENISH_LAG_ONCE == 0 {
            REPLENISH_LAG_ONCE = 1;
            sched::_printk_deferred(REPLENISH_LAG_MSG.as_ptr().cast());
        }
        replenish_dl_new_period_impl(dl_se, rq);
    }

    if sched::dlse_get_yielded(dl_se) {
        sched::dlse_set_yielded(dl_se, false);
    }
    if sched::dlse_get_throttled(dl_se) {
        sched::dlse_set_throttled(dl_se, false);
    }

    if sched::dlse_get_defer_armed(dl_se) {
        sched::dlse_set_defer_armed(dl_se, false);
        return;
    }

    if sched::dlse_get_defer(dl_se)
        && !sched::dlse_get_defer_running(dl_se)
        && sched::dl_time_before(
            abi::rq_clock((*dl_se).rq.cast::<abi::RunqueueMirror>()),
            (*dl_se).deadline.wrapping_sub((*dl_se).runtime as u64),
        )
    {
        if !is_dl_boosted(dl_se) {
            sched::dlse_set_defer_armed(dl_se, true);
            sched::dlse_set_throttled(dl_se, true);
            if start_dl_timer_impl(dl_se) == 0 {
                sched::hrtimer_try_to_cancel(core::ptr::addr_of_mut!((*dl_se).dl_timer));
                sched::dlse_set_defer_armed(dl_se, false);
                sched::dlse_set_throttled(dl_se, false);
            }
        }
    }
}

#[inline(never)]
unsafe fn update_dl_revised_wakeup_impl(dl_se: *mut bindings::sched_dl_entity, rq: sched::RqPtr) {
    let laxity = (*dl_se).deadline.wrapping_sub(abi::rq_clock(rq));
    (*dl_se).runtime = (((*dl_se).dl_density.wrapping_mul(laxity)) >> BW_SHIFT) as i64;
}

#[inline(never)]
unsafe fn update_dl_entity_impl(dl_se: *mut bindings::sched_dl_entity) {
    let rq = rq_of_dl_se(dl_se);
    if sched::dl_time_before((*dl_se).deadline, abi::rq_clock(rq))
        || dl_entity_overflow_impl(dl_se, abi::rq_clock(rq))
    {
        if (!dl_is_implicit(dl_se) || (sched::dlse_get_defer(dl_se) && sched::dlse_get_defer_running(dl_se)))
            && !sched::dl_time_before((*dl_se).deadline, abi::rq_clock(rq))
            && !is_dl_boosted(dl_se)
        {
            update_dl_revised_wakeup_impl(dl_se, rq);
            return;
        }

        sched::dlse_set_defer_running(dl_se, false);
        replenish_dl_new_period_impl(dl_se, rq);
    } else if dl_server(dl_se) && sched::dlse_get_defer(dl_se) {
        if !sched::dlse_get_defer_running(dl_se) {
            sched::dlse_set_defer_armed(dl_se, true);
            sched::dlse_set_throttled(dl_se, true);
        }
    }
}

#[inline(always)]
unsafe fn dl_next_period(dl_se: *mut bindings::sched_dl_entity) -> u64 {
    (*dl_se).deadline
        .wrapping_sub((*dl_se).dl_deadline)
        .wrapping_add((*dl_se).dl_period)
}

/// Start the CBS replenishment/defer timer when its instant is in the future.
#[inline(never)]
#[export_name = "start_dl_timer"]
unsafe extern "C" fn start_dl_timer_impl(dl_se: *mut bindings::sched_dl_entity) -> c_int {
    let timer = core::ptr::addr_of_mut!((*dl_se).dl_timer);
    let rq = rq_of_dl_se(dl_se);
    let now = sched::ktime_get();
    let act0 = if sched::dlse_get_defer_armed(dl_se) {
        (*dl_se).deadline.wrapping_sub((*dl_se).runtime as u64)
    } else {
        dl_next_period(dl_se)
    };
    let delta = (now as u64).wrapping_sub(abi::rq_clock(rq)) as i64;
    let act = act0.wrapping_add(delta as u64) as bindings::ktime_t;

    if act.wrapping_sub(now) / 1_000 < 0 {
        return 0;
    }

    if !sched::hrtimer_is_queued(timer) {
        if !dl_server(dl_se) {
            sched::get_task_struct(dl_task_of(dl_se));
        }
        sched::hrtimer_start(timer, act, bindings::hrtimer_mode_HRTIMER_MODE_ABS_HARD);
    }
    1
}

#[inline(always)]
unsafe fn __push_dl_task(rq: sched::RqPtr, rf: *mut abi::RqFlags) {
    if has_pushable_dl_tasks(rq) {
        abi::rq_unpin_lock(rq, rf);
        push_dl_task_impl(rq);
        abi::rq_repin_lock(rq, rf);
    }
}

/// Timer callback for a deadline server entity.
#[inline(always)]
unsafe extern "C" fn dl_server_timer_impl(timer: *mut bindings::hrtimer, dl_se: *mut bindings::sched_dl_entity) -> bindings::hrtimer_restart {
    let rq = rq_of_dl_se(dl_se);
    let mut rf = abi::RqFlags { flags: 0, clock_update_flags: 0, _pad: 0 };
    abi::rq_lock(rq, core::ptr::addr_of_mut!(rf));

    if !sched::dlse_get_throttled(dl_se) || (*dl_se).dl_runtime == 0 {
        abi::rq_unlock(rq, core::ptr::addr_of_mut!(rf));
        return bindings::hrtimer_restart::HRTIMER_NORESTART;
    }

    sched::sched_clock_tick();
    sched::update_rq_clock(rq);
    sched::sched_class_update_curr(rq);

    if sched::dlse_get_defer_idle(dl_se) {
        dl_server_stop_impl(dl_se);
        abi::rq_unlock(rq, core::ptr::addr_of_mut!(rf));
        return bindings::hrtimer_restart::HRTIMER_NORESTART;
    }

    if sched::dlse_get_defer_armed(dl_se) {
        let srv_rq = (*dl_se).rq.cast::<abi::RunqueueMirror>();
        if sched::dl_time_before(
            abi::rq_clock(srv_rq),
            (*dl_se).deadline
                .wrapping_sub((*dl_se).runtime as u64)
                .wrapping_sub(DL_SERVER_MIN_RES),
        ) {
            let fw = (*dl_se).deadline
                .wrapping_sub(abi::rq_clock(srv_rq))
                .wrapping_sub((*dl_se).runtime as u64);
            sched::hrtimer_forward_now(timer, fw as bindings::ktime_t);
            abi::rq_unlock(rq, core::ptr::addr_of_mut!(rf));
            return bindings::hrtimer_restart::HRTIMER_RESTART;
        }
        sched::dlse_set_defer_running(dl_se, true);
    }

    enqueue_dl_entity_impl(dl_se, ENQUEUE_REPLENISH);
    let server_rq = (*dl_se).rq.cast::<abi::RunqueueMirror>();
    if !sched::dl_task((*server_rq).curr)
        || dl_entity_preempt(dl_se, core::ptr::addr_of_mut!((*(*server_rq).curr).dl))
    {
        sched::resched_curr(rq);
    }
    __push_dl_task(rq, core::ptr::addr_of_mut!(rf));
    abi::rq_unlock(rq, core::ptr::addr_of_mut!(rf));
    bindings::hrtimer_restart::HRTIMER_NORESTART
}

/// CBS replenishment timer callback for normal deadline tasks and servers.
#[export_name = "dl_task_timer"]
unsafe extern "C" fn dl_task_timer_impl(timer: *mut bindings::hrtimer) -> bindings::hrtimer_restart {
    let dl_se = sched::container_of::<bindings::sched_dl_entity>(
        timer.cast::<c_void>(),
        core::mem::offset_of!(bindings::sched_dl_entity, dl_timer),
    );
    if dl_server(dl_se) {
        return dl_server_timer_impl(timer, dl_se);
    }

    let p = dl_task_of(dl_se);
    let mut rf = abi::RqFlags { flags: 0, clock_update_flags: 0, _pad: 0 };
    let mut rq = sched::task_rq_lock(p, core::ptr::addr_of_mut!(rf));
    if sched::dl_task(p) && !is_dl_boosted(dl_se) && sched::dlse_get_throttled(dl_se) {
        sched::sched_clock_tick();
        sched::update_rq_clock(rq);

        if !sched::task_on_rq_queued(p) {
            replenish_dl_entity_impl(dl_se);
        } else {
            if (*rq).online == 0 {
                rq = dl_task_offline_migration_impl(rq, p);
                sched::update_rq_clock(rq);
            }
            enqueue_task_dl_impl(rq, p, ENQUEUE_REPLENISH);
            if sched::dl_task((*rq).curr) {
                wakeup_preempt_dl_impl(rq, p, 0);
            } else {
                sched::resched_curr(rq);
            }
            __push_dl_task(rq, core::ptr::addr_of_mut!(rf));
        }
    }

    abi::task_rq_unlock(rq, p, core::ptr::addr_of_mut!(rf));
    sched::put_task_struct(p);
    bindings::hrtimer_restart::HRTIMER_NORESTART
}

#[inline(never)]
unsafe fn init_dl_task_timer_impl(dl_se: *mut bindings::sched_dl_entity) {
    sched::hrtimer_setup(
        core::ptr::addr_of_mut!((*dl_se).dl_timer),
        Some(dl_task_timer_impl),
        bindings::CLOCK_MONOTONIC as bindings::clockid_t,
        bindings::hrtimer_mode_HRTIMER_MODE_REL_HARD,
    );
}

#[inline(never)]
unsafe fn dl_check_constrained_dl_impl(dl_se: *mut bindings::sched_dl_entity) {
    let rq = rq_of_dl_se(dl_se);
    if sched::dl_time_before((*dl_se).deadline, abi::rq_clock(rq))
        && sched::dl_time_before(abi::rq_clock(rq), dl_next_period(dl_se))
    {
        if is_dl_boosted(dl_se) || start_dl_timer_impl(dl_se) == 0 {
            return;
        }
        sched::dlse_set_throttled(dl_se, true);
        if (*dl_se).runtime > 0 {
            (*dl_se).runtime = 0;
        }
    }
}

#[inline(always)]
unsafe fn dl_runtime_exceeded(dl_se: *mut bindings::sched_dl_entity) -> bool {
    (*dl_se).runtime <= 0
}

/// GRUB bandwidth-reclaim runtime conversion.
#[inline(never)]
unsafe fn grub_reclaim(delta: u64, rq: sched::RqPtr, dl_se: *mut bindings::sched_dl_entity) -> u64 {
    let u_inact = (*rq).dl.this_bw.wrapping_sub((*rq).dl.running_bw);
    let u_act = if u_inact.wrapping_add((*rq).dl.extra_bw) > (*rq).dl.max_bw.wrapping_sub((*dl_se).dl_bw) {
        (*dl_se).dl_bw
    } else {
        (*rq).dl.max_bw.wrapping_sub(u_inact).wrapping_sub((*rq).dl.extra_bw)
    };
    let u_act = u_act.wrapping_mul((*rq).dl.bw_ratio) >> RATIO_SHIFT;
    delta.wrapping_mul(u_act) >> BW_SHIFT
}

/// Convert wall execution time to reservation runtime under GRUB or capacity scaling.
#[export_name = "dl_scaled_delta_exec"]
pub(crate) unsafe extern "C" fn dl_scaled_delta_exec_impl(rq: sched::RqPtr, dl_se: *mut bindings::sched_dl_entity, delta_exec: i64) -> i64 {
    if (*dl_se).flags & bindings::SCHED_FLAG_RECLAIM != 0 {
        grub_reclaim(delta_exec as u64, rq, dl_se) as i64
    } else {
        let cpu = sched::cpu_of(rq);
        let mut scaled = sched::cap_scale(delta_exec as u64, sched::arch_scale_freq_capacity(cpu));
        scaled = sched::cap_scale(scaled, sched::arch_scale_cpu_capacity(cpu));
        scaled as i64
    }
}

/// Account execution time against one deadline entity/server.
#[inline(never)]
#[export_name = "update_curr_dl_se"]
unsafe extern "C" fn update_curr_dl_se_impl(rq: sched::RqPtr, dl_se: *mut bindings::sched_dl_entity, delta_exec: i64) {
    let idle = sched::idle_rq(rq);

    if delta_exec <= 0 {
        if sched::dlse_get_yielded(dl_se) {
            // continue into throttle handling below
        } else {
            return;
        }
    } else {
        if dl_server(dl_se) && sched::dlse_get_throttled(dl_se) && !sched::dlse_get_defer(dl_se) {
            return;
        }
        if dl_entity_is_special(dl_se) {
            return;
        }

        let scaled = if dl_server(dl_se) {
            delta_exec
        } else {
            dl_scaled_delta_exec_impl(rq, dl_se, delta_exec)
        };
        (*dl_se).runtime = (*dl_se).runtime.wrapping_sub(scaled);

        if sched::dlse_get_defer_idle(dl_se) && !idle {
            sched::dlse_set_defer_idle(dl_se, false);
        }

        if sched::dlse_get_defer(dl_se) && sched::dlse_get_throttled(dl_se) && dl_runtime_exceeded(dl_se) {
            if sched::dlse_get_defer_idle(dl_se) && idle {
                (*dl_se).runtime = 0;
                return;
            }
            sched::dlse_set_defer_running(dl_se, false);
            sched::hrtimer_try_to_cancel(core::ptr::addr_of_mut!((*dl_se).dl_timer));
            replenish_dl_new_period_impl(dl_se, (*dl_se).rq.cast::<abi::RunqueueMirror>());
            if idle {
                sched::dlse_set_defer_idle(dl_se, true);
            }
            start_dl_timer_impl(dl_se);
            return;
        }
    }

    if dl_runtime_exceeded(dl_se) || sched::dlse_get_yielded(dl_se) {
        sched::dlse_set_throttled(dl_se, true);
        if dl_runtime_exceeded(dl_se) && (*dl_se).flags & bindings::SCHED_FLAG_DL_OVERRUN != 0 {
            sched::dlse_set_overrun(dl_se, true);
        }
        dequeue_dl_entity_impl(dl_se, 0);
        if !dl_server(dl_se) {
            dequeue_pushable_dl_task_impl(rq, dl_task_of(dl_se));
        }

        if is_dl_boosted(dl_se) || start_dl_timer_impl(dl_se) == 0 {
            if dl_server(dl_se) {
                if sched::dlse_get_defer(dl_se) {
                    replenish_dl_new_period_impl(dl_se, rq);
                    start_dl_timer_impl(dl_se);
                } else {
                    enqueue_dl_entity_impl(dl_se, ENQUEUE_REPLENISH);
                }
            } else {
                enqueue_task_dl_impl(rq, dl_task_of(dl_se), ENQUEUE_REPLENISH);
            }
        }

        if !is_leftmost(dl_se, core::ptr::addr_of_mut!((*rq).dl)) {
            sched::resched_curr(rq);
        }
    }

    if sched::dlse_get_server(dl_se) {
        return;
    }
}

/// Idle-time accounting hook for deferrable servers.
#[export_name = "dl_server_update_idle"]
pub(crate) unsafe extern "C" fn dl_server_update_idle_impl(dl_se: *mut bindings::sched_dl_entity, delta_exec: i64) {
    if dl_server_active(dl_se) && (*dl_se).dl_runtime != 0 && sched::dlse_get_defer(dl_se) {
        update_curr_dl_se_impl((*dl_se).rq.cast::<abi::RunqueueMirror>(), dl_se, delta_exec);
    }
}

/// Client-class execution accounting hook for a server.
#[export_name = "dl_server_update"]
pub(crate) unsafe extern "C" fn dl_server_update_impl(dl_se: *mut bindings::sched_dl_entity, delta_exec: i64) {
    if dl_server_active(dl_se) && (*dl_se).dl_runtime != 0 {
        update_curr_dl_se_impl((*dl_se).rq.cast::<abi::RunqueueMirror>(), dl_se, delta_exec);
    }
}

/// Activate a deadline server and enqueue it if it has work to protect.
#[export_name = "dl_server_start"]
pub(crate) unsafe extern "C" fn dl_server_start_impl(dl_se: *mut bindings::sched_dl_entity) {
    let rq = (*dl_se).rq.cast::<abi::RunqueueMirror>();
    sched::dlse_set_defer_idle(dl_se, false);
    if !dl_server(dl_se) || dl_server_active(dl_se) || (*dl_se).dl_runtime == 0 || !sched::dlse_get_bw_attached(dl_se) {
        return;
    }
    sched::sched_class_update_curr(rq);
    if !abi::cpu_online(sched::cpu_of(rq)) {
        return;
    }
    sched::dlse_set_server_active(dl_se, true);
    enqueue_dl_entity_impl(dl_se, ENQUEUE_WAKEUP);
    if !sched::dl_task((*rq).curr) || dl_entity_preempt(dl_se, core::ptr::addr_of_mut!((*(*rq).curr).dl)) {
        sched::resched_curr(rq);
    }
}

/// Force a deadline server back to the inactive state.
#[export_name = "dl_server_stop"]
pub(crate) unsafe extern "C" fn dl_server_stop_impl(dl_se: *mut bindings::sched_dl_entity) {
    if !dl_server(dl_se) || !dl_server_active(dl_se) {
        return;
    }
    dequeue_dl_entity_impl(dl_se, DEQUEUE_SLEEP);
    sched::hrtimer_try_to_cancel(core::ptr::addr_of_mut!((*dl_se).dl_timer));
    sched::dlse_set_defer_armed(dl_se, false);
    sched::dlse_set_throttled(dl_se, false);
    sched::dlse_set_defer_idle(dl_se, false);
    sched::dlse_set_server_active(dl_se, false);
}

/// Initialize server back-pointer and nested pick callback.
#[export_name = "dl_server_init"]
pub(crate) unsafe extern "C" fn dl_server_init_impl(
    dl_se: *mut bindings::sched_dl_entity,
    rq: sched::RqPtr,
    pick_task: bindings::dl_server_pick_f,
) {
    (*dl_se).rq = rq.cast::<bindings::rq>();
    (*dl_se).server_pick_task = pick_task;
}

/// Initialize per-online-CPU fair deadline servers.
#[link_section = ".init.text"]
#[export_name = "sched_init_dl_servers"]
pub(crate) unsafe extern "C" fn sched_init_dl_servers_impl() {
    let mut cpu = 0;
    loop {
        cpu = abi::find_next_bit_small(abi::cpumask_word(abi::cpu_online_mask_ptr()), cpu);
        if cpu >= abi::small_cpumask_bits() {
            break;
        }
        let runtime = 50 * NSEC_PER_MSEC;
        let period = 1000 * NSEC_PER_MSEC;
        let rq = abi::cpu_rq(cpu);
        let mut rf = abi::RqFlags { flags: 0, clock_update_flags: 0, _pad: 0 };
        abi::rq_lock_irq(rq, core::ptr::addr_of_mut!(rf));
        sched::update_rq_clock(rq);
        let dl_se = core::ptr::addr_of_mut!((*rq).fair_server);
        dl_server_apply_params_impl(dl_se, runtime, period, true);
        sched::dlse_set_server(dl_se, true);
        sched::dlse_set_defer(dl_se, true);
        setup_new_dl_entity_impl(dl_se);
        abi::rq_unlock_irq(rq, core::ptr::addr_of_mut!(rf));
        cpu = cpu.wrapping_add(1);
    }
}

/// Republish attached server bandwidth after a root-domain rebuild.
#[export_name = "__dl_server_attach_root"]
pub(crate) unsafe extern "C" fn __dl_server_attach_root_impl(dl_se: *mut bindings::sched_dl_entity, rq: sched::RqPtr) {
    if !sched::dlse_get_bw_attached(dl_se) {
        return;
    }
    let cpu = sched::cpu_of(rq);
    let dl_b = dl_bw_of(cpu);
    abi::raw_spin_lock(core::ptr::addr_of_mut!((*dl_b).lock).cast::<bindings::raw_spinlock_t>());
    if dl_bw_cpus(cpu) != 0 {
        __dl_add_impl(dl_b, (*dl_se).dl_bw, dl_bw_cpus(cpu));
    }
    abi::raw_spin_unlock(core::ptr::addr_of_mut!((*dl_b).lock).cast::<bindings::raw_spinlock_t>());
}

/// Apply runtime/period parameters to a server, updating bandwidth accounting.
#[export_name = "dl_server_apply_params"]
pub(crate) unsafe extern "C" fn dl_server_apply_params_impl(
    dl_se: *mut bindings::sched_dl_entity,
    runtime: u64,
    period: u64,
    init: bool,
) -> c_int {
    let old_bw = if init || !sched::dlse_get_bw_attached(dl_se) {
        0
    } else {
        sched::to_ratio((*dl_se).dl_period, (*dl_se).dl_runtime)
    };
    let new_bw = sched::to_ratio(period, runtime);
    let rq = (*dl_se).rq.cast::<abi::RunqueueMirror>();
    let cpu = sched::cpu_of(rq);
    let dl_b = dl_bw_of(cpu);
    let mut ret = 0;

    abi::raw_spin_lock(core::ptr::addr_of_mut!((*dl_b).lock).cast::<bindings::raw_spinlock_t>());
    let cpus = dl_bw_cpus(cpu);
    let cap = dl_bw_capacity(cpu);
    if __dl_overflow_impl(dl_b, cap, old_bw, new_bw) {
        ret = -(abi::EBUSY as c_int);
    } else {
        if init {
            __add_rq_bw_impl(new_bw, core::ptr::addr_of_mut!((*rq).dl));
            __dl_add_impl(dl_b, new_bw, cpus);
            sched::dlse_set_bw_attached(dl_se, true);
        } else if sched::dlse_get_bw_attached(dl_se) {
            __dl_sub_impl(dl_b, (*dl_se).dl_bw, cpus);
            __dl_add_impl(dl_b, new_bw, cpus);
            dl_rq_change_utilization_impl(rq, dl_se, new_bw);
        }
        (*dl_se).dl_runtime = runtime;
        (*dl_se).dl_deadline = period;
        (*dl_se).dl_period = period;
        (*dl_se).runtime = 0;
        (*dl_se).deadline = 0;
        (*dl_se).dl_bw = sched::to_ratio((*dl_se).dl_period, (*dl_se).dl_runtime);
        (*dl_se).dl_density = sched::to_ratio((*dl_se).dl_deadline, (*dl_se).dl_runtime);
    }
    abi::raw_spin_unlock(core::ptr::addr_of_mut!((*dl_b).lock).cast::<bindings::raw_spinlock_t>());
    ret
}

#[inline(never)]
#[export_name = "__dl_server_attach_bw_locked"]
unsafe extern "C" fn __dl_server_attach_bw_locked_impl(dl_se: *mut bindings::sched_dl_entity, dl_b: *mut abi::DlBwMirror, cpus: c_int) -> c_int {
    let rq = (*dl_se).rq.cast::<abi::RunqueueMirror>();
    if abi::cpu_active(sched::cpu_of(rq)) {
        let cap = dl_bw_capacity(sched::cpu_of(rq));
        if __dl_overflow_impl(dl_b, cap, 0, (*dl_se).dl_bw) {
            return -(abi::EBUSY as c_int);
        }
        __dl_add_impl(dl_b, (*dl_se).dl_bw, cpus);
    }
    __add_rq_bw_impl((*dl_se).dl_bw, core::ptr::addr_of_mut!((*rq).dl));
    sched::dlse_set_bw_attached(dl_se, true);
    0
}

#[inline(never)]
#[export_name = "__dl_server_detach_bw_locked"]
unsafe extern "C" fn __dl_server_detach_bw_locked_impl(dl_se: *mut bindings::sched_dl_entity, dl_b: *mut abi::DlBwMirror, cpus: c_int) {
    let rq = (*dl_se).rq.cast::<abi::RunqueueMirror>();
    if dl_server_active(dl_se) {
        dl_server_stop_impl(dl_se);
    }
    dl_rq_change_utilization_impl(rq, dl_se, 0);
    if abi::cpu_active(sched::cpu_of(rq)) {
        __dl_sub_impl(dl_b, (*dl_se).dl_bw, cpus);
    }
    sched::dlse_set_bw_attached(dl_se, false);
}

/// Attach server bandwidth to its root domain.
#[export_name = "dl_server_attach_bw"]
pub(crate) unsafe extern "C" fn dl_server_attach_bw_impl(dl_se: *mut bindings::sched_dl_entity) -> c_int {
    let rq = (*dl_se).rq.cast::<abi::RunqueueMirror>();
    let cpu = sched::cpu_of(rq);
    if sched::dlse_get_bw_attached(dl_se) {
        return 0;
    }
    let dl_b = dl_bw_of(cpu);
    abi::raw_spin_lock(core::ptr::addr_of_mut!((*dl_b).lock).cast::<bindings::raw_spinlock_t>());
    let cpus = dl_bw_cpus(cpu);
    let ret = __dl_server_attach_bw_locked_impl(dl_se, dl_b, cpus);
    abi::raw_spin_unlock(core::ptr::addr_of_mut!((*dl_b).lock).cast::<bindings::raw_spinlock_t>());
    if ret != 0 {
        return ret;
    }
    if abi::cpu_online(cpu) {
        dl_server_start_impl(dl_se);
    }
    0
}

/// Detach server bandwidth from its root domain.
#[export_name = "dl_server_detach_bw"]
pub(crate) unsafe extern "C" fn dl_server_detach_bw_impl(dl_se: *mut bindings::sched_dl_entity) {
    if !sched::dlse_get_bw_attached(dl_se) {
        return;
    }
    let rq = (*dl_se).rq.cast::<abi::RunqueueMirror>();
    let cpu = sched::cpu_of(rq);
    let dl_b = dl_bw_of(cpu);
    abi::raw_spin_lock(core::ptr::addr_of_mut!((*dl_b).lock).cast::<bindings::raw_spinlock_t>());
    let cpus = dl_bw_cpus(cpu);
    __dl_server_detach_bw_locked_impl(dl_se, dl_b, cpus);
    abi::raw_spin_unlock(core::ptr::addr_of_mut!((*dl_b).lock).cast::<bindings::raw_spinlock_t>());
}

/// Atomically move a reservation between two servers on one runqueue.
#[export_name = "dl_server_swap_bw"]
pub(crate) unsafe extern "C" fn dl_server_swap_bw_impl(
    detach_se: *mut bindings::sched_dl_entity,
    attach_se: *mut bindings::sched_dl_entity,
) -> c_int {
    let rq = (*detach_se).rq.cast::<abi::RunqueueMirror>();
    let cpu = sched::cpu_of(rq);
    let dl_b = dl_bw_of(cpu);
    abi::raw_spin_lock(core::ptr::addr_of_mut!((*dl_b).lock).cast::<bindings::raw_spinlock_t>());
    let cpus = dl_bw_cpus(cpu);
    if sched::dlse_get_bw_attached(detach_se) {
        __dl_server_detach_bw_locked_impl(detach_se, dl_b, cpus);
    }
    let ret = if sched::dlse_get_bw_attached(attach_se) {
        0
    } else {
        __dl_server_attach_bw_locked_impl(attach_se, dl_b, cpus)
    };
    abi::raw_spin_unlock(core::ptr::addr_of_mut!((*dl_b).lock).cast::<bindings::raw_spinlock_t>());
    if ret != 0 {
        return ret;
    }
    if abi::cpu_online(cpu) {
        dl_server_start_impl(attach_se);
    }
    0
}

/// Account the current donor task's runtime.
#[inline(never)]
#[export_name = "update_curr_dl"]
pub(crate) unsafe extern "C" fn update_curr_dl_impl(rq: sched::RqPtr) {
    let donor = (*rq).curr;
    let dl_se = core::ptr::addr_of_mut!((*donor).dl);
    if !sched::dl_task(donor) || !on_dl_rq(dl_se) {
        return;
    }
    let delta_exec = sched::update_curr_common(rq);
    update_curr_dl_se_impl(rq, dl_se, delta_exec);
}

/// Zero-lag inactive timer for tasks and servers.
#[export_name = "inactive_task_timer"]
unsafe extern "C" fn inactive_task_timer_impl(timer: *mut bindings::hrtimer) -> bindings::hrtimer_restart {
    let dl_se = sched::container_of::<bindings::sched_dl_entity>(
        timer.cast::<c_void>(),
        core::mem::offset_of!(bindings::sched_dl_entity, inactive_timer),
    );
    let server = dl_server(dl_se);
    let mut p = core::ptr::null_mut::<bindings::task_struct>();
    let mut rf = abi::RqFlags { flags: 0, clock_update_flags: 0, _pad: 0 };
    let rq = if !server {
        p = dl_task_of(dl_se);
        sched::task_rq_lock(p, core::ptr::addr_of_mut!(rf))
    } else {
        let rq = (*dl_se).rq.cast::<abi::RunqueueMirror>();
        abi::rq_lock(rq, core::ptr::addr_of_mut!(rf));
        rq
    };

    sched::sched_clock_tick();
    sched::update_rq_clock(rq);

    if !server && (!sched::dl_task(p) || core::ptr::read_volatile(core::ptr::addr_of!((*p).__state)) == bindings::TASK_DEAD) {
        let dl_b = dl_bw_of(sched::task_cpu(p));
        if core::ptr::read_volatile(core::ptr::addr_of!((*p).__state)) == bindings::TASK_DEAD
            && sched::dlse_get_non_contending(dl_se)
        {
            sub_running_bw_impl(core::ptr::addr_of_mut!((*p).dl), dl_rq_of_se(core::ptr::addr_of_mut!((*p).dl)));
            sub_rq_bw_impl(core::ptr::addr_of_mut!((*p).dl), dl_rq_of_se(core::ptr::addr_of_mut!((*p).dl)));
            sched::dlse_set_non_contending(dl_se, false);
        }
        abi::raw_spin_lock(core::ptr::addr_of_mut!((*dl_b).lock).cast::<bindings::raw_spinlock_t>());
        __dl_sub_impl(dl_b, (*p).dl.dl_bw, dl_bw_cpus(sched::task_cpu(p)));
        abi::raw_spin_unlock(core::ptr::addr_of_mut!((*dl_b).lock).cast::<bindings::raw_spinlock_t>());
        __dl_clear_params_impl(dl_se);
    } else if sched::dlse_get_non_contending(dl_se) {
        sub_running_bw_impl(dl_se, core::ptr::addr_of_mut!((*rq).dl));
        sched::dlse_set_non_contending(dl_se, false);
    }

    if !server {
        abi::task_rq_unlock(rq, p, core::ptr::addr_of_mut!(rf));
        sched::put_task_struct(p);
    } else {
        abi::rq_unlock(rq, core::ptr::addr_of_mut!(rf));
    }
    bindings::hrtimer_restart::HRTIMER_NORESTART
}

#[inline(never)]
unsafe fn init_dl_inactive_task_timer_impl(dl_se: *mut bindings::sched_dl_entity) {
    sched::hrtimer_setup(
        core::ptr::addr_of_mut!((*dl_se).inactive_timer),
        Some(inactive_task_timer_impl),
        bindings::CLOCK_MONOTONIC as bindings::clockid_t,
        bindings::hrtimer_mode_HRTIMER_MODE_REL_HARD,
    );
}

#[inline(always)]
unsafe extern "C" fn inc_dl_deadline_impl(dl_rq: *mut abi::DlRunqueue, deadline: u64) {
    let rq = rq_of_dl_rq(dl_rq);
    if (*dl_rq).earliest_dl_curr == 0 || sched::dl_time_before(deadline, (*dl_rq).earliest_dl_curr) {
        if (*dl_rq).earliest_dl_curr == 0 {
            sched::cpupri_set(core::ptr::addr_of_mut!((*(*rq).rd).cpupri), (*rq).cpu, abi::CPUPRI_HIGHER);
        }
        (*dl_rq).earliest_dl_curr = deadline;
        cpudl::cpudl_set_impl(core::ptr::addr_of_mut!((*(*rq).rd).cpudl), (*rq).cpu, deadline);
    }
}

#[inline(always)]
unsafe extern "C" fn dec_dl_deadline_impl(dl_rq: *mut abi::DlRunqueue, _deadline: u64) {
    let rq = rq_of_dl_rq(dl_rq);
    if (*dl_rq).dl_nr_running == 0 {
        (*dl_rq).earliest_dl_curr = 0;
        (*dl_rq).earliest_dl_next = 0;
        cpudl::cpudl_clear_impl(core::ptr::addr_of_mut!((*(*rq).rd).cpudl), (*rq).cpu, (*rq).online != 0);
        sched::cpupri_set(
            core::ptr::addr_of_mut!((*(*rq).rd).cpupri),
            (*rq).cpu,
            (*rq).rt.highest_prio_curr,
        );
    } else {
        let leftmost = sched::rb_first_cached(core::ptr::addr_of!((*dl_rq).root));
        let entry = node_2_dle(leftmost);
        (*dl_rq).earliest_dl_curr = (*entry).deadline;
        cpudl::cpudl_set_impl(core::ptr::addr_of_mut!((*(*rq).rd).cpudl), (*rq).cpu, (*entry).deadline);
    }
}

#[inline(always)]
unsafe extern "C" fn inc_dl_tasks_impl(dl_se: *mut bindings::sched_dl_entity, dl_rq: *mut abi::DlRunqueue) {
    let deadline = (*dl_se).deadline;
    (*dl_rq).dl_nr_running = (*dl_rq).dl_nr_running.wrapping_add(1);
    if !dl_server(dl_se) {
        sched::add_nr_running(rq_of_dl_rq(dl_rq), 1);
    }
    inc_dl_deadline_impl(dl_rq, deadline);
}

#[inline(always)]
unsafe extern "C" fn dec_dl_tasks_impl(dl_se: *mut bindings::sched_dl_entity, dl_rq: *mut abi::DlRunqueue) {
    (*dl_rq).dl_nr_running = (*dl_rq).dl_nr_running.wrapping_sub(1);
    if !dl_server(dl_se) {
        sched::sub_nr_running(rq_of_dl_rq(dl_rq), 1);
    }
    dec_dl_deadline_impl(dl_rq, (*dl_se).deadline);
}

unsafe fn dl_rb_less(a: *mut bindings::rb_node, b: *const bindings::rb_node) -> bool {
    sched::dl_time_before((*node_2_dle(a)).deadline, (*node_2_dle(b as *mut bindings::rb_node)).deadline)
}

#[inline(always)]
unsafe extern "C" fn __enqueue_dl_entity_impl(dl_se: *mut bindings::sched_dl_entity) {
    let dl_rq = dl_rq_of_se(dl_se);
    sched::rb_add_cached(
        core::ptr::addr_of_mut!((*dl_se).rb_node),
        core::ptr::addr_of_mut!((*dl_rq).root),
        dl_rb_less,
    );
    inc_dl_tasks_impl(dl_se, dl_rq);
}

#[inline(never)]
#[export_name = "__dequeue_dl_entity"]
unsafe extern "C" fn __dequeue_dl_entity_impl(dl_se: *mut bindings::sched_dl_entity) {
    let dl_rq = dl_rq_of_se(dl_se);
    if sched::rb_empty_node(core::ptr::addr_of!((*dl_se).rb_node)) {
        return;
    }
    sched::rb_erase_cached(
        core::ptr::addr_of_mut!((*dl_se).rb_node),
        core::ptr::addr_of_mut!((*dl_rq).root),
    );
    sched::rb_clear_node(core::ptr::addr_of_mut!((*dl_se).rb_node));
    dec_dl_tasks_impl(dl_se, dl_rq);
}

/// Enqueue a deadline entity after applying CBS wake/replenish rules.
#[inline(never)]
#[export_name = "enqueue_dl_entity"]
unsafe extern "C" fn enqueue_dl_entity_impl(dl_se: *mut bindings::sched_dl_entity, flags: c_int) {
    if !sched::dlse_get_throttled(dl_se) && !dl_is_implicit(dl_se) {
        dl_check_constrained_dl_impl(dl_se);
    }

    if flags & (ENQUEUE_RESTORE | ENQUEUE_MIGRATING) != 0 {
        let dl_rq = dl_rq_of_se(dl_se);
        add_rq_bw_impl(dl_se, dl_rq);
        add_running_bw_impl(dl_se, dl_rq);
    }

    if !sched::dlse_get_defer(dl_se)
        && sched::dlse_get_throttled(dl_se)
        && flags & ENQUEUE_REPLENISH == 0
    {
        if flags & ENQUEUE_WAKEUP != 0 {
            task_contending_impl(dl_se, flags);
        }
        return;
    }

    if flags & ENQUEUE_WAKEUP != 0 {
        task_contending_impl(dl_se, flags);
        update_dl_entity_impl(dl_se);
    } else if flags & ENQUEUE_REPLENISH != 0 {
        replenish_dl_entity_impl(dl_se);
    } else if flags & ENQUEUE_MOVE != 0
        && !is_dl_boosted(dl_se)
        && sched::dl_time_before((*dl_se).deadline, abi::rq_clock(rq_of_dl_se(dl_se)))
    {
        setup_new_dl_entity_impl(dl_se);
    }

    if sched::dlse_get_throttled(dl_se) && start_dl_timer_impl(dl_se) != 0 {
        return;
    }

    if sched::dlse_get_throttled(dl_se) {
        sched::hrtimer_try_to_cancel(core::ptr::addr_of_mut!((*dl_se).dl_timer));
        sched::dlse_set_defer_armed(dl_se, false);
        sched::dlse_set_throttled(dl_se, false);
    }

    __enqueue_dl_entity_impl(dl_se);
}

/// Dequeue one deadline entity and update bandwidth state.
#[inline(always)]
unsafe extern "C" fn dequeue_dl_entity_impl(dl_se: *mut bindings::sched_dl_entity, flags: c_int) {
    __dequeue_dl_entity_impl(dl_se);
    if flags & (DEQUEUE_SAVE | DEQUEUE_MIGRATING) != 0 {
        let dl_rq = dl_rq_of_se(dl_se);
        sub_running_bw_impl(dl_se, dl_rq);
        sub_rq_bw_impl(dl_se, dl_rq);
    }
    if flags & DEQUEUE_SLEEP != 0 {
        task_non_contending_impl(dl_se, true);
    }
}

/// Deadline class enqueue callback.
#[export_name = "enqueue_task_dl"]
pub(crate) unsafe extern "C" fn enqueue_task_dl_impl(rq: sched::RqPtr, p: sched::TaskPtr, flags: c_int) {
    let dl_se = core::ptr::addr_of_mut!((*p).dl);
    let mut flags = flags;

    if is_dl_boosted(dl_se) {
        if sched::dlse_get_throttled(dl_se) {
            cancel_replenish_timer(dl_se);
            sched::dlse_set_throttled(dl_se, false);
        }
    } else if !((*p).normal_prio < 0) {
        sched::dlse_set_throttled(dl_se, false);
        if flags & ENQUEUE_REPLENISH == 0 && DEBOOST_ONCE == 0 {
            DEBOOST_ONCE = 1;
            sched::_printk_deferred(DEBOOST_MSG.as_ptr().cast(), (*p).pid);
        }
        return;
    }

    if sched::task_on_rq_migrating(p) {
        flags |= ENQUEUE_MIGRATING;
    }
    enqueue_dl_entity_impl(dl_se, flags);

    if dl_server(dl_se) || sched::task_is_blocked(p) {
        return;
    }
    if (*rq).dl.curr == dl_se {
        return;
    }
    if !sched::task_current(rq, p)
        && !sched::dlse_get_throttled(dl_se)
        && (*p).nr_cpus_allowed > 1
    {
        enqueue_pushable_dl_task_impl(rq, p);
    }
}

/// Deadline class dequeue callback.
#[export_name = "dequeue_task_dl"]
pub(crate) unsafe extern "C" fn dequeue_task_dl_impl(rq: sched::RqPtr, p: sched::TaskPtr, flags: c_int) -> bool {
    let mut flags = flags;
    update_curr_dl_impl(rq);
    if sched::task_on_rq_migrating(p) {
        flags |= DEQUEUE_MIGRATING;
    }
    dequeue_dl_entity_impl(core::ptr::addr_of_mut!((*p).dl), flags);
    if !sched::dlse_get_throttled(core::ptr::addr_of_mut!((*p).dl)) && !dl_server(core::ptr::addr_of_mut!((*p).dl)) {
        dequeue_pushable_dl_task_impl(rq, p);
    }
    true
}

/// Deadline yield class callback.
#[export_name = "yield_task_dl"]
pub(crate) unsafe extern "C" fn yield_task_dl_impl(rq: sched::RqPtr) {
    sched::dlse_set_yielded(core::ptr::addr_of_mut!((*(*rq).curr).dl), true);
    sched::update_rq_clock(rq);
    update_curr_dl_impl(rq);
    sched::rq_clock_skip_update(rq);
}

#[inline(never)]
#[export_name = "dl_task_is_earliest_deadline"]
unsafe fn dl_task_is_earliest_deadline(p: sched::TaskPtr, rq: sched::RqPtr) -> bool {
    (*rq).dl.dl_nr_running == 0 || sched::dl_time_before((*p).dl.deadline, (*rq).dl.earliest_dl_curr)
}

/// Deadline CPU-selection class callback.
#[export_name = "select_task_rq_dl"]
pub(crate) unsafe extern "C" fn select_task_rq_dl_impl(p: sched::TaskPtr, cpu: c_int, flags: c_int) -> c_int {
    let mut cpu = cpu;
    if flags & WF_TTWU == 0 {
        return cpu;
    }
    let rq = abi::cpu_rq(cpu);
    abi::rcu_read_lock();
    // Upstream deliberately performs two READ_ONCE() loads even though the
    // !SCHED_PROXY_EXEC layout makes donor/curr one union word.  The unlocked
    // second load can observe a different task during a concurrent context
    // switch and must not be folded into the first one.
    let curr = core::ptr::read_volatile(core::ptr::addr_of!((*rq).curr));
    let donor = core::ptr::read_volatile(core::ptr::addr_of!((*rq).curr));
    let mut select_rq = sched::dl_task(donor)
        && ((*curr).nr_cpus_allowed < 2 || !dl_entity_preempt(core::ptr::addr_of_mut!((*p).dl), core::ptr::addr_of_mut!((*donor).dl)))
        && (*p).nr_cpus_allowed > 1;
    if sched::sched_asym_cpucap_active() {
        select_rq |= !sched::dl_task_fits_capacity(p, cpu);
    }
    if select_rq {
        let target = find_later_rq_impl(p);
        if target != -1 && dl_task_is_earliest_deadline(p, abi::cpu_rq(target)) {
            cpu = target;
        }
    }
    abi::rcu_read_unlock();
    cpu
}

/// Deadline migration notification class callback.
#[export_name = "migrate_task_rq_dl"]
pub(crate) unsafe extern "C" fn migrate_task_rq_dl_impl(p: sched::TaskPtr, _new_cpu: c_int) {
    if core::ptr::read_volatile(core::ptr::addr_of!((*p).__state)) != bindings::TASK_WAKING {
        return;
    }
    let rq = sched::task_rq(p);
    let mut rf = abi::RqFlags { flags: 0, clock_update_flags: 0, _pad: 0 };
    abi::rq_lock(rq, core::ptr::addr_of_mut!(rf));
    if sched::dlse_get_non_contending(core::ptr::addr_of_mut!((*p).dl)) {
        sched::update_rq_clock(rq);
        sub_running_bw_impl(core::ptr::addr_of_mut!((*p).dl), core::ptr::addr_of_mut!((*rq).dl));
        sched::dlse_set_non_contending(core::ptr::addr_of_mut!((*p).dl), false);
        cancel_inactive_timer(core::ptr::addr_of_mut!((*p).dl));
    }
    sub_rq_bw_impl(core::ptr::addr_of_mut!((*p).dl), core::ptr::addr_of_mut!((*rq).dl));
    abi::rq_unlock(rq, core::ptr::addr_of_mut!(rf));
}

#[inline(always)]
unsafe extern "C" fn check_preempt_equal_dl_impl(rq: sched::RqPtr, p: sched::TaskPtr) {
    if (*(*rq).curr).nr_cpus_allowed == 1
        || cpudl::cpudl_find_impl(core::ptr::addr_of_mut!((*(*rq).rd).cpudl), (*rq).curr, core::ptr::null_mut()) == 0
    {
        return;
    }
    if (*p).nr_cpus_allowed != 1
        && cpudl::cpudl_find_impl(core::ptr::addr_of_mut!((*(*rq).rd).cpudl), p, core::ptr::null_mut()) != 0
    {
        return;
    }
    sched::resched_curr(rq);
}

/// Deadline balance class callback.
#[export_name = "balance_dl"]
pub(crate) unsafe extern "C" fn balance_dl_impl(rq: sched::RqPtr, rf: *mut abi::RqFlags) -> c_int {
    let p = (*rq).curr;
    if !on_dl_rq(core::ptr::addr_of_mut!((*p).dl)) && need_pull_dl_task(rq, p) {
        abi::rq_unpin_lock(rq, rf);
        pull_dl_task_impl(rq);
        abi::rq_repin_lock(rq, rf);
    }
    (sched::sched_stop_runnable(rq) || sched::sched_dl_runnable(rq)) as c_int
}

/// Deadline wakeup-preemption class callback.
#[export_name = "wakeup_preempt_dl"]
pub(crate) unsafe extern "C" fn wakeup_preempt_dl_impl(rq: sched::RqPtr, p: sched::TaskPtr, _flags: c_int) {
    let donor = (*rq).curr;
    if (*p).sched_class != abi::dl_sched_class_ptr() || (*donor).sched_class != abi::dl_sched_class_ptr() {
        return;
    }
    if dl_entity_preempt(core::ptr::addr_of_mut!((*p).dl), core::ptr::addr_of_mut!((*donor).dl)) {
        sched::resched_curr(rq);
        return;
    }
    if (*p).dl.deadline == (*donor).dl.deadline && !sched::test_tsk_need_resched((*rq).curr) {
        check_preempt_equal_dl_impl(rq, p);
    }
}

/// Deadline set-next class callback.
#[export_name = "set_next_task_dl"]
pub(crate) unsafe extern "C" fn set_next_task_dl_impl(rq: sched::RqPtr, p: sched::TaskPtr, type_: c_int) {
    if type_ == abi::SNT_REPICK {
        return;
    }
    (*p).se.exec_start = abi::rq_clock_task(rq);
    dequeue_pushable_dl_task_impl(rq, p);
    (*rq).dl.curr = core::ptr::addr_of_mut!((*p).dl);
    if type_ != abi::SNT_PICK {
        return;
    }
    if (*(*rq).curr).sched_class != abi::dl_sched_class_ptr() {
        pelt::update_dl_rq_load_avg_impl(abi::rq_clock_pelt(rq), rq, 0);
    }
    deadline_queue_push_tasks(rq);
}

#[inline(always)]
unsafe fn pick_next_dl_entity(dl_rq: *mut abi::DlRunqueue) -> *mut bindings::sched_dl_entity {
    let left = sched::rb_first_cached(core::ptr::addr_of!((*dl_rq).root));
    if left.is_null() { core::ptr::null_mut() } else { node_2_dle(left) }
}

#[inline(always)]
unsafe fn __pick_task_dl_impl(rq: sched::RqPtr, rf: *mut abi::RqFlags) -> sched::TaskPtr {
    loop {
        if !sched::sched_dl_runnable(rq) {
            return core::ptr::null_mut();
        }
        let dl_se = pick_next_dl_entity(core::ptr::addr_of_mut!((*rq).dl));
        if dl_se.is_null() {
            return core::ptr::null_mut();
        }
        if dl_server(dl_se) {
            // Upstream invokes server_pick_task directly; deferrable-server
            // invariants guarantee the callback exists while the server is
            // queued.  unwrap_unchecked preserves that exact machine shape
            // rather than adding a Rust-only null branch.
            let pick = (*dl_se).server_pick_task.unwrap_unchecked();
            let p = pick(dl_se, rf.cast::<bindings::rq_flags>());
            if p.is_null() {
                dl_server_stop_impl(dl_se);
                continue;
            }
            (*rq).dl_server = dl_se;
            return p;
        }
        return dl_task_of(dl_se);
    }
}

/// Deadline pick class callback.
#[export_name = "pick_task_dl"]
pub(crate) unsafe extern "C" fn pick_task_dl_impl(rq: sched::RqPtr, rf: *mut abi::RqFlags) -> sched::TaskPtr {
    __pick_task_dl_impl(rq, rf)
}

/// Deadline put-prev class callback.
#[export_name = "put_prev_task_dl"]
pub(crate) unsafe extern "C" fn put_prev_task_dl_impl(rq: sched::RqPtr, p: sched::TaskPtr, _next: sched::TaskPtr) {
    let dl_se = core::ptr::addr_of_mut!((*p).dl);
    update_curr_dl_impl(rq);
    pelt::update_dl_rq_load_avg_impl(abi::rq_clock_pelt(rq), rq, 1);
    (*rq).dl.curr = core::ptr::null_mut();
    if sched::task_is_blocked(p) {
        return;
    }
    if on_dl_rq(dl_se) && (*p).nr_cpus_allowed > 1 {
        enqueue_pushable_dl_task_impl(rq, p);
    }
}

/// Deadline scheduler-tick class callback.
#[export_name = "task_tick_dl"]
pub(crate) unsafe extern "C" fn task_tick_dl_impl(rq: sched::RqPtr, _p: sched::TaskPtr, _queued: c_int) {
    update_curr_dl_impl(rq);
    pelt::update_dl_rq_load_avg_impl(abi::rq_clock_pelt(rq), rq, 1);
}

/// SCHED_DEADLINE tasks cannot fork; class hook is intentionally empty.
#[export_name = "task_fork_dl"]
pub(crate) unsafe extern "C" fn task_fork_dl_impl(_p: sched::TaskPtr) {}

/// Return the earliest pushable DL task that can execute on @cpu.
#[inline(always)]
unsafe extern "C" fn pick_earliest_pushable_dl_task_impl(rq: sched::RqPtr, cpu: c_int) -> sched::TaskPtr {
    if !has_pushable_dl_tasks(rq) {
        return core::ptr::null_mut();
    }
    let mut node = sched::rb_first_cached(core::ptr::addr_of!((*rq).dl.pushable_dl_tasks_root));
    while !node.is_null() {
        let p = node_2_pdl(node);
        if sched::task_is_pushable(rq, p, cpu) {
            return p;
        }
        node = sched::rb_next(node);
    }
    core::ptr::null_mut()
}

#[inline(always)]
unsafe fn this_cpu_dl_mask() -> *mut bindings::cpumask {
    sched::this_cpu_ptr(core::ptr::addr_of!(local_cpu_mask_dl)).cast::<bindings::cpumask>()
}

/// Find a runqueue whose current earliest deadline is later than @task's.
#[inline(never)]
#[export_name = "find_later_rq"]
unsafe extern "C" fn find_later_rq_impl(task: sched::TaskPtr) -> c_int {
    let later_mask = this_cpu_dl_mask();
    let mut this_cpu = sched::smp_processor_id();
    let cpu = sched::task_cpu(task);
    if later_mask.is_null() || (*task).nr_cpus_allowed == 1 {
        return -1;
    }
    if cpudl::cpudl_find_impl(
        core::ptr::addr_of_mut!((*(*sched::task_rq(task)).rd).cpudl),
        task,
        later_mask,
    ) == 0
    {
        return -1;
    }
    if sched::cpumask_test_cpu(cpu, later_mask) {
        return cpu;
    }
    if !sched::cpumask_test_cpu(this_cpu, later_mask) {
        this_cpu = -1;
    }

    abi::rcu_read_lock();
    let mut sd = core::ptr::read_volatile(core::ptr::addr_of!((*abi::cpu_rq(cpu)).sd));
    while !sd.is_null() {
        if (*sd).flags & bindings::SD_WAKE_AFFINE as c_int != 0 {
            let span = (sd as *mut u8).add(core::mem::size_of::<bindings::sched_domain>()).cast::<bindings::cpumask>();
            if this_cpu != -1 && sched::cpumask_test_cpu(this_cpu, span) {
                abi::rcu_read_unlock();
                return this_cpu;
            }
            let best_cpu = sched::cpumask_any_and_distribute(later_mask, span) as c_int;
            if best_cpu < abi::nr_cpu_ids_value() {
                abi::rcu_read_unlock();
                return best_cpu;
            }
        }
        sd = (*sd).parent;
    }
    abi::rcu_read_unlock();

    if this_cpu != -1 {
        return this_cpu;
    }
    let cpu = sched::cpumask_any_distribute(later_mask) as c_int;
    if cpu < abi::nr_cpu_ids_value() { cpu } else { -1 }
}

/// First migratable task in the pushable deadline rb-tree.
#[inline(never)]
#[export_name = "pick_next_pushable_dl_task"]
unsafe extern "C" fn pick_next_pushable_dl_task_impl(rq: sched::RqPtr) -> sched::TaskPtr {
    if !has_pushable_dl_tasks(rq) {
        return core::ptr::null_mut();
    }
    let mut node = sched::rb_first_cached(core::ptr::addr_of!((*rq).dl.pushable_dl_tasks_root));
    while !node.is_null() {
        let p = node_2_pdl(node);
        if !sched::task_on_cpu(rq, p) && !sched::is_migration_disabled(p) {
            return p;
        }
        node = sched::rb_next(node);
    }
    core::ptr::null_mut()
}

/// Lock the best later runqueue for a deadline push/offline migration.
#[export_name = "find_lock_later_rq"]
pub(crate) unsafe extern "C" fn find_lock_later_rq_impl(task: sched::TaskPtr, rq: sched::RqPtr) -> sched::RqPtr {
    let mut later_rq = core::ptr::null_mut::<abi::RunqueueMirror>();
    for _ in 0..DL_MAX_TRIES {
        let cpu = find_later_rq_impl(task);
        if cpu == -1 || cpu == (*rq).cpu {
            break;
        }
        later_rq = abi::cpu_rq(cpu);
        if !dl_task_is_earliest_deadline(task, later_rq) {
            later_rq = core::ptr::null_mut();
            break;
        }

        if sched::double_lock_balance(rq, later_rq) != 0 {
            let throttled = sched::dlse_get_throttled(core::ptr::addr_of_mut!((*task).dl));
            let bad = sched::is_migration_disabled(task)
                || !sched::cpumask_test_cpu((*later_rq).cpu, core::ptr::addr_of!((*task).cpus_mask))
                || (throttled
                    && (sched::task_rq(task) != rq
                        || sched::task_on_cpu(rq, task)
                        || !sched::dl_task(task)
                        || !sched::task_on_rq_queued(task)))
                || (!throttled && task != pick_next_pushable_dl_task_impl(rq));
            if bad {
                sched::double_unlock_balance(rq, later_rq);
                later_rq = core::ptr::null_mut();
                break;
            }
        }

        if dl_task_is_earliest_deadline(task, later_rq) {
            break;
        }
        sched::double_unlock_balance(rq, later_rq);
        later_rq = core::ptr::null_mut();
    }
    later_rq
}

/// Push one suitable queued deadline task to a later-deadline runqueue.
#[inline(never)]
#[export_name = "push_dl_task"]
unsafe extern "C" fn push_dl_task_impl(rq: sched::RqPtr) -> c_int {
    let mut next_task = pick_next_pushable_dl_task_impl(rq);
    if next_task.is_null() {
        return 0;
    }
    let mut ret = 0;

    loop {
        if sched::dl_task((*rq).curr)
            && sched::dl_time_before((*next_task).dl.deadline, (*(*rq).curr).dl.deadline)
            && (*(*rq).curr).nr_cpus_allowed > 1
        {
            sched::resched_curr(rq);
            return 0;
        }
        if sched::is_migration_disabled(next_task) {
            return 0;
        }
        if next_task == (*rq).curr {
            return 0;
        }

        sched::get_task_struct(next_task);
        let later_rq = find_lock_later_rq_impl(next_task, rq);
        if later_rq.is_null() {
            let task = pick_next_pushable_dl_task_impl(rq);
            if task == next_task || task.is_null() {
                sched::put_task_struct(next_task);
                return ret;
            }
            sched::put_task_struct(next_task);
            next_task = task;
            continue;
        }

        sched::move_queued_task_locked(rq, later_rq, next_task);
        ret = 1;
        sched::resched_curr(later_rq);
        sched::double_unlock_balance(rq, later_rq);
        sched::put_task_struct(next_task);
        return ret;
    }
}

/// Balance-callback form: push until no task moves.
#[export_name = "push_dl_tasks"]
unsafe extern "C" fn push_dl_tasks_impl(rq: sched::RqPtr) {
    while push_dl_task_impl(rq) != 0 {}
}

/// Pull earlier-deadline tasks from overloaded runqueues.
#[inline(never)]
#[export_name = "pull_dl_task"]
unsafe extern "C" fn pull_dl_task_impl(this_rq: sched::RqPtr) {
    let this_cpu = (*this_rq).cpu;
    let mut resched = false;
    let mut dmin = c_long::MAX as u64;
    if dl_overloaded(this_rq) == 0 {
        return;
    }
    abi::smp_rmb();

    let rd = (*this_rq).rd;
    let mut cpu = 0;
    loop {
        cpu = abi::find_next_bit_small(abi::cpumask_word(core::ptr::addr_of!((*rd).dlo_mask)), cpu);
        if cpu >= abi::small_cpumask_bits() {
            break;
        }
        if cpu != this_cpu {
            let src_rq = abi::cpu_rq(cpu);
            let dominated = (*this_rq).dl.dl_nr_running != 0
                && sched::dl_time_before((*this_rq).dl.earliest_dl_curr, (*src_rq).dl.earliest_dl_next);
            if !dominated {
                let mut push_task = core::ptr::null_mut::<bindings::task_struct>();
                sched::double_lock_balance(this_rq, src_rq);
                if (*src_rq).dl.dl_nr_running > 1 {
                    let p = pick_earliest_pushable_dl_task_impl(src_rq, this_cpu);
                    if !p.is_null()
                        && sched::dl_time_before((*p).dl.deadline, dmin)
                        && dl_task_is_earliest_deadline(p, this_rq)
                    {
                        if !sched::dl_time_before((*p).dl.deadline, (*(*src_rq).curr).dl.deadline) {
                            if sched::is_migration_disabled(p) {
                                push_task = sched::get_push_task(src_rq);
                            } else {
                                sched::move_queued_task_locked(src_rq, this_rq, p);
                                dmin = (*p).dl.deadline;
                                resched = true;
                            }
                        }
                    }
                }
                sched::double_unlock_balance(this_rq, src_rq);

                if !push_task.is_null() {
                    abi::preempt_disable();
                    abi::raw_spin_rq_unlock(this_rq);
                    sched::stop_one_cpu_nowait(
                        (*src_rq).cpu,
                        Some(sched::push_cpu_stop),
                        push_task.cast::<c_void>(),
                        core::ptr::addr_of_mut!((*src_rq).push_work).cast::<c_void>(),
                    );
                    abi::preempt_enable();
                    abi::raw_spin_rq_lock(this_rq);
                }
            }
        }
        cpu = cpu.wrapping_add(1);
    }
    if resched {
        sched::resched_curr(this_rq);
    }
}

/// Deadline task-woken class callback.
#[export_name = "task_woken_dl"]
pub(crate) unsafe extern "C" fn task_woken_dl_impl(rq: sched::RqPtr, p: sched::TaskPtr) {
    if !sched::task_on_cpu(rq, p)
        && !sched::test_tsk_need_resched((*rq).curr)
        && (*p).nr_cpus_allowed > 1
        && sched::dl_task((*rq).curr)
        && ((*(*rq).curr).nr_cpus_allowed < 2
            || !dl_entity_preempt(core::ptr::addr_of_mut!((*p).dl), core::ptr::addr_of_mut!((*(*rq).curr).dl)))
    {
        push_dl_tasks_impl(rq);
    }
}

/// Deadline affinity update class callback.
#[export_name = "set_cpus_allowed_dl"]
pub(crate) unsafe extern "C" fn set_cpus_allowed_dl_impl(p: sched::TaskPtr, ctx: *mut abi::AffinityContext) {
    let rq = sched::task_rq(p);
    if dl_task_needs_bw_move_impl(p, (*ctx).new_mask) {
        let src_dl_b = dl_bw_of(sched::cpu_of(rq));
        abi::raw_spin_lock(core::ptr::addr_of_mut!((*src_dl_b).lock).cast::<bindings::raw_spinlock_t>());
        __dl_sub_impl(src_dl_b, (*p).dl.dl_bw, dl_bw_cpus(sched::task_cpu(p)));
        abi::raw_spin_unlock(core::ptr::addr_of_mut!((*src_dl_b).lock).cast::<bindings::raw_spinlock_t>());
    }
    sched::set_cpus_allowed_common(p, ctx);
}

/// Whether moving to @new_mask crosses the task's root-domain span.
#[export_name = "dl_task_needs_bw_move"]
pub(crate) unsafe extern "C" fn dl_task_needs_bw_move_impl(p: sched::TaskPtr, new_mask: *const bindings::cpumask) -> bool {
    if !sched::dl_task(p) {
        return false;
    }
    !sched::cpumask_intersects(core::ptr::addr_of!((*(*sched::task_rq(p)).rd).span), new_mask)
}

/// Deadline rq-online class callback.
#[export_name = "rq_online_dl"]
pub(crate) unsafe extern "C" fn rq_online_dl_impl(rq: sched::RqPtr) {
    if (*rq).dl.overloaded {
        dl_set_overload(rq);
    }
    if (*rq).dl.dl_nr_running > 0 {
        cpudl::cpudl_set_impl(core::ptr::addr_of_mut!((*(*rq).rd).cpudl), (*rq).cpu, (*rq).dl.earliest_dl_curr);
    } else {
        cpudl::cpudl_clear_impl(core::ptr::addr_of_mut!((*(*rq).rd).cpudl), (*rq).cpu, true);
    }
}

/// Deadline rq-offline class callback.
#[export_name = "rq_offline_dl"]
pub(crate) unsafe extern "C" fn rq_offline_dl_impl(rq: sched::RqPtr) {
    if (*rq).dl.overloaded {
        dl_clear_overload(rq);
    }
    cpudl::cpudl_clear_impl(core::ptr::addr_of_mut!((*(*rq).rd).cpudl), (*rq).cpu, false);
}

/// Initialize per-possible-CPU local deadline masks.
#[link_section = ".init.text"]
#[export_name = "init_sched_dl_class"]
pub(crate) unsafe extern "C" fn init_sched_dl_class_impl() {
    let possible = abi::cpumask_possible_word() as u64;
    for cpu in 0..abi::NR_CPUS as c_int {
        if possible & (1u64 << cpu) != 0 {
            let mask = sched::per_cpu_ptr(core::ptr::addr_of!(local_cpu_mask_dl), cpu);
            *mask = 0;
        }
    }
}

/// Effective CPUs used for root-domain bandwidth placement.
#[inline(never)]
unsafe fn dl_get_task_effective_cpus(p: sched::TaskPtr, cpus: *mut bindings::cpumask) {
    let hk_msk = sched::housekeeping_cpumask(sched::HK_TYPE_DOMAIN);
    if sched::housekeeping_enabled(sched::HK_TYPE_DOMAIN) {
        if !sched::cpumask_intersects((*p).cpus_ptr.cast::<bindings::cpumask>(), hk_msk) {
            sched::cpumask_andnot(cpus, abi::cpu_active_mask_ptr(), hk_msk);
            return;
        }
    }
    sched::cpuset_cpus_allowed_locked(p, cpus);
}

/// Add a deadline task reservation to the root domain chosen by its cpuset.
#[export_name = "dl_add_task_root_domain"]
pub(crate) unsafe extern "C" fn dl_add_task_root_domain_impl(p: sched::TaskPtr) {
    let flags = abi::raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*p).pi_lock));
    if !sched::dl_task(p) || dl_entity_is_special(core::ptr::addr_of_mut!((*p).dl)) {
        abi::raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*p).pi_lock), flags);
        return;
    }

    let msk = this_cpu_dl_mask();
    dl_get_task_effective_cpus(p, msk);
    let cpu = sched::cpumask_first_and(abi::cpu_active_mask_ptr(), msk);
    if cpu >= abi::nr_cpu_ids_value() {
        sched::bug_ud2();
    }
    let rq = abi::cpu_rq(cpu);
    let dl_b = core::ptr::addr_of_mut!((*(*rq).rd).dl_bw);
    abi::raw_spin_lock(core::ptr::addr_of_mut!((*dl_b).lock).cast::<bindings::raw_spinlock_t>());
    __dl_add_impl(dl_b, (*p).dl.dl_bw, sched::cpumask_weight(core::ptr::addr_of!((*(*rq).rd).span)));
    abi::raw_spin_unlock(core::ptr::addr_of_mut!((*dl_b).lock).cast::<bindings::raw_spinlock_t>());
    abi::raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*p).pi_lock), flags);
}

#[inline(never)]
unsafe fn dl_server_add_bw(rd: *mut abi::RootDomain, cpu: c_int) {
    let dl_se = core::ptr::addr_of_mut!((*abi::cpu_rq(cpu)).fair_server);
    if dl_server(dl_se) && sched::dlse_get_bw_attached(dl_se) && abi::cpu_active(cpu) {
        __dl_add_impl(core::ptr::addr_of_mut!((*rd).dl_bw), (*dl_se).dl_bw, dl_bw_cpus(cpu));
    }
}

#[inline(never)]
unsafe fn dl_server_read_bw(cpu: c_int) -> u64 {
    let dl_se = core::ptr::addr_of_mut!((*abi::cpu_rq(cpu)).fair_server);
    if sched::dlse_get_server(dl_se) && sched::dlse_get_bw_attached(dl_se) {
        (*dl_se).dl_bw
    } else {
        0
    }
}

/// Clear and reconstruct root-domain deadline bandwidth accounting.
#[export_name = "dl_clear_root_domain"]
pub(crate) unsafe extern "C" fn dl_clear_root_domain_impl(rd: *mut abi::RootDomain) {
    let lock = core::ptr::addr_of_mut!((*rd).dl_bw.lock).cast::<bindings::raw_spinlock_t>();
    let flags = abi::raw_spin_lock_irqsave(lock);
    (*rd).dl_bw.total_bw = 0;
    let mut cpu = 0;
    loop {
        cpu = abi::find_next_bit_small(abi::cpumask_word(core::ptr::addr_of!((*rd).span)), cpu);
        if cpu >= abi::small_cpumask_bits() {
            break;
        }
        (*abi::cpu_rq(cpu)).dl.extra_bw = (*abi::cpu_rq(cpu)).dl.max_bw;
        cpu = cpu.wrapping_add(1);
    }
    let mut cpu = 0;
    loop {
        cpu = abi::find_next_bit_small(abi::cpumask_word(core::ptr::addr_of!((*rd).span)), cpu);
        if cpu >= abi::small_cpumask_bits() {
            break;
        }
        dl_server_add_bw(rd, cpu);
        cpu = cpu.wrapping_add(1);
    }
    abi::raw_spin_unlock_irqrestore(lock, flags);
}

/// Rebuild the root domain containing @cpu.
#[export_name = "dl_clear_root_domain_cpu"]
pub(crate) unsafe extern "C" fn dl_clear_root_domain_cpu_impl(cpu: c_int) {
    dl_clear_root_domain_impl((*abi::cpu_rq(cpu)).rd);
}

/// Deadline switched-from class callback.
#[export_name = "switched_from_dl"]
pub(crate) unsafe extern "C" fn switched_from_dl_impl(rq: sched::RqPtr, p: sched::TaskPtr) {
    if sched::task_on_rq_queued(p) && (*p).dl.dl_runtime != 0 {
        task_non_contending_impl(core::ptr::addr_of_mut!((*p).dl), false);
    }
    sched::dec_dl_tasks_cs(p);

    if !sched::task_on_rq_queued(p) {
        if sched::dlse_get_non_contending(core::ptr::addr_of_mut!((*p).dl)) {
            sub_running_bw_impl(core::ptr::addr_of_mut!((*p).dl), core::ptr::addr_of_mut!((*rq).dl));
        }
        sub_rq_bw_impl(core::ptr::addr_of_mut!((*p).dl), core::ptr::addr_of_mut!((*rq).dl));
    }
    if sched::dlse_get_non_contending(core::ptr::addr_of_mut!((*p).dl)) {
        sched::dlse_set_non_contending(core::ptr::addr_of_mut!((*p).dl), false);
    }

    if !sched::task_on_rq_queued(p) || (*rq).dl.dl_nr_running != 0 {
        return;
    }
    deadline_queue_pull_task(rq);
}

/// Deadline switched-to class callback.
#[export_name = "switched_to_dl"]
pub(crate) unsafe extern "C" fn switched_to_dl_impl(rq: sched::RqPtr, p: sched::TaskPtr) {
    cancel_inactive_timer(core::ptr::addr_of_mut!((*p).dl));
    sched::inc_dl_tasks_cs(p);

    if !sched::task_on_rq_queued(p) {
        add_rq_bw_impl(core::ptr::addr_of_mut!((*p).dl), core::ptr::addr_of_mut!((*rq).dl));
        return;
    }

    if (*rq).curr != p {
        if (*p).nr_cpus_allowed > 1 && (*rq).dl.overloaded {
            deadline_queue_push_tasks(rq);
        }
        if sched::dl_task((*rq).curr) {
            wakeup_preempt_dl_impl(rq, p, 0);
        } else {
            sched::resched_curr(rq);
        }
    } else {
        pelt::update_dl_rq_load_avg_impl(abi::rq_clock_pelt(rq), rq, 0);
    }
}

/// Deadline get-priority class callback.
#[export_name = "get_prio_dl"]
pub(crate) unsafe extern "C" fn get_prio_dl_impl(rq: sched::RqPtr, p: sched::TaskPtr) -> u64 {
    if sched::task_current_donor(rq, p) {
        update_curr_dl_impl(rq);
    }
    (*p).dl.deadline
}

/// Deadline priority-change class callback.
#[export_name = "prio_changed_dl"]
pub(crate) unsafe extern "C" fn prio_changed_dl_impl(rq: sched::RqPtr, p: sched::TaskPtr, old_deadline: u64) {
    if !sched::task_on_rq_queued(p) || (*p).dl.deadline == old_deadline {
        return;
    }
    if sched::dl_time_before(old_deadline, (*p).dl.deadline) {
        deadline_queue_pull_task(rq);
    }
    if sched::task_current_donor(rq, p) {
        if sched::dl_time_before((*rq).dl.earliest_dl_curr, (*p).dl.deadline) {
            sched::resched_curr(rq);
        }
    } else if !sched::dl_task((*rq).curr)
        || sched::dl_time_before((*p).dl.deadline, (*(*rq).curr).dl.deadline)
    {
        sched::resched_curr(rq);
    }
}

/// Validate a proposed global RT/DL bandwidth setting against all domains.
#[export_name = "sched_dl_global_validate"]
pub(crate) unsafe extern "C" fn sched_dl_global_validate_impl() -> c_int {
    let runtime = global_rt_runtime();
    let period = global_rt_period();
    let new_bw = sched::to_ratio(period, runtime);
    DL_COOKIE = DL_COOKIE.wrapping_add(1);
    let cookie = DL_COOKIE;
    let mut ret = 0;

    let mut cpu = 0;
    loop {
        cpu = abi::find_next_bit_small(abi::cpumask_word(abi::cpu_online_mask_ptr()), cpu);
        if cpu >= abi::small_cpumask_bits() {
            break;
        }
        abi::rcu_read_lock();
        if !dl_bw_visited_impl(cpu, cookie) {
            let dl_b = dl_bw_of(cpu);
            let cpus = dl_bw_cpus(cpu);
            let lock = core::ptr::addr_of_mut!((*dl_b).lock).cast::<bindings::raw_spinlock_t>();
            let flags = abi::raw_spin_lock_irqsave(lock);
            if new_bw.wrapping_mul(cpus as u64) < (*dl_b).total_bw {
                ret = -(abi::EBUSY as c_int);
            }
            abi::raw_spin_unlock_irqrestore(lock, flags);
        }
        abi::rcu_read_unlock();
        if ret != 0 {
            break;
        }
        cpu = cpu.wrapping_add(1);
    }
    ret
}

/// Apply global RT/DL bandwidth settings to all root domains.
#[export_name = "sched_dl_do_global"]
pub(crate) unsafe extern "C" fn sched_dl_do_global_impl() {
    let mut new_bw = u64::MAX;
    DL_COOKIE = DL_COOKIE.wrapping_add(1);
    let cookie = DL_COOKIE;
    if global_rt_runtime() != sched::RUNTIME_INF_VAL {
        new_bw = sched::to_ratio(global_rt_period(), global_rt_runtime());
    }

    let possible = abi::cpumask_possible_word() as u64;
    for cpu in 0..abi::NR_CPUS as c_int {
        if possible & (1u64 << cpu) != 0 {
            init_dl_rq_bw_ratio_impl(core::ptr::addr_of_mut!((*abi::cpu_rq(cpu)).dl));
        }
    }
    for cpu in 0..abi::NR_CPUS as c_int {
        if possible & (1u64 << cpu) != 0 {
            abi::rcu_read_lock();
            if !dl_bw_visited_impl(cpu, cookie) {
                let dl_b = dl_bw_of(cpu);
                let lock = core::ptr::addr_of_mut!((*dl_b).lock).cast::<bindings::raw_spinlock_t>();
                let flags = abi::raw_spin_lock_irqsave(lock);
                (*dl_b).bw = new_bw;
                abi::raw_spin_unlock_irqrestore(lock, flags);
            }
            abi::rcu_read_unlock();
        }
    }
}

/// Admission-control and accounting update for a task-policy/parameter change.
#[export_name = "sched_dl_overflow"]
pub(crate) unsafe extern "C" fn sched_dl_overflow_impl(p: sched::TaskPtr, policy: c_int, attr: *const abi::SchedAttr) -> c_int {
    let period = if (*attr).sched_period != 0 { (*attr).sched_period } else { (*attr).sched_deadline };
    let runtime = (*attr).sched_runtime;
    let new_bw = if sched::dl_policy(policy as c_uint) { sched::to_ratio(period, runtime) } else { 0 };
    let cpu = sched::task_cpu(p);
    let dl_b = dl_bw_of(cpu);
    let mut err = -1;

    if (*attr).sched_flags & sched::SCHED_FLAG_SUGOV_VAL as u64 != 0 {
        return 0;
    }
    if new_bw == (*p).dl.dl_bw && sched::task_has_dl_policy(p) {
        return 0;
    }

    abi::raw_spin_lock(core::ptr::addr_of_mut!((*dl_b).lock).cast::<bindings::raw_spinlock_t>());
    let cpus = dl_bw_cpus(cpu);
    let cap = dl_bw_capacity(cpu);
    if sched::dl_policy(policy as c_uint)
        && !sched::task_has_dl_policy(p)
        && !__dl_overflow_impl(dl_b, cap, 0, new_bw)
    {
        if sched::hrtimer_active(core::ptr::addr_of_mut!((*p).dl.inactive_timer)) != 0 {
            __dl_sub_impl(dl_b, (*p).dl.dl_bw, cpus);
        }
        __dl_add_impl(dl_b, new_bw, cpus);
        err = 0;
    } else if sched::dl_policy(policy as c_uint)
        && sched::task_has_dl_policy(p)
        && !__dl_overflow_impl(dl_b, cap, (*p).dl.dl_bw, new_bw)
    {
        __dl_sub_impl(dl_b, (*p).dl.dl_bw, cpus);
        __dl_add_impl(dl_b, new_bw, cpus);
        dl_change_utilization(p, new_bw);
        err = 0;
    } else if !sched::dl_policy(policy as c_uint) && sched::task_has_dl_policy(p) {
        err = 0;
    }
    abi::raw_spin_unlock(core::ptr::addr_of_mut!((*dl_b).lock).cast::<bindings::raw_spinlock_t>());
    err
}

/// Install static deadline scheduling parameters.
#[export_name = "__setparam_dl"]
pub(crate) unsafe extern "C" fn __setparam_dl_impl(p: sched::TaskPtr, attr: *const abi::SchedAttr) {
    let dl_se = core::ptr::addr_of_mut!((*p).dl);
    (*dl_se).dl_runtime = (*attr).sched_runtime;
    (*dl_se).dl_deadline = (*attr).sched_deadline;
    (*dl_se).dl_period = if (*attr).sched_period != 0 { (*attr).sched_period } else { (*dl_se).dl_deadline };
    (*dl_se).flags = ((*attr).sched_flags as c_uint) & sched::SCHED_DL_FLAGS_VAL;
    (*dl_se).dl_bw = sched::to_ratio((*dl_se).dl_period, (*dl_se).dl_runtime);
    (*dl_se).dl_density = sched::to_ratio((*dl_se).dl_deadline, (*dl_se).dl_runtime);
}

/// Read static or dynamic deadline scheduling parameters.
#[export_name = "__getparam_dl"]
pub(crate) unsafe extern "C" fn __getparam_dl_impl(p: sched::TaskPtr, attr: *mut abi::SchedAttr, flags: c_uint) {
    let dl_se = core::ptr::addr_of_mut!((*p).dl);
    let rq = sched::task_rq(p);
    (*attr).sched_priority = (*p).rt_priority;
    if flags & bindings::SCHED_GETATTR_FLAG_DL_DYNAMIC != 0 {
        let lock = core::ptr::addr_of_mut!((*rq).__lock).cast::<bindings::raw_spinlock_t>();
        // Upstream uses guard(raw_spinlock_irq) here: the dynamic runtime /
        // adjusted-deadline pair is sampled with local interrupts disabled,
        // not merely under the raw rq spinlock.
        abi::raw_spin_lock_irq(lock);
        sched::update_rq_clock(rq);
        if sched::task_current(rq, p) {
            update_curr_dl_impl(rq);
        }
        (*attr).sched_runtime = (*dl_se).runtime as u64;
        (*attr).sched_deadline = (*dl_se).deadline.wrapping_sub(abi::rq_clock(rq)).wrapping_add(sched::ktime_get_ns());
        abi::raw_spin_unlock_irq(lock);
    } else {
        (*attr).sched_runtime = (*dl_se).dl_runtime;
        (*attr).sched_deadline = (*dl_se).dl_deadline;
    }
    (*attr).sched_period = (*dl_se).dl_period;
    (*attr).sched_flags &= !(sched::SCHED_DL_FLAGS_VAL as u64);
    (*attr).sched_flags |= (*dl_se).flags as u64;
}

/// Validate deadline scheduling parameters.
#[export_name = "__checkparam_dl"]
pub(crate) unsafe extern "C" fn __checkparam_dl_impl(attr: *const abi::SchedAttr) -> bool {
    if (*attr).sched_flags & sched::SCHED_FLAG_SUGOV_VAL as u64 != 0 {
        return true;
    }
    if (*attr).sched_deadline == 0 {
        return false;
    }
    if (*attr).sched_runtime < (1u64 << DL_SCALE) {
        return false;
    }
    if (*attr).sched_deadline & (1u64 << 63) != 0 || (*attr).sched_period & (1u64 << 63) != 0 {
        return false;
    }
    let period = if (*attr).sched_period != 0 { (*attr).sched_period } else { (*attr).sched_deadline };
    if period < (*attr).sched_deadline || (*attr).sched_deadline < (*attr).sched_runtime {
        return false;
    }
    let max = (core::ptr::read_volatile(core::ptr::addr_of!(sysctl_sched_dl_period_max)) as u64).wrapping_mul(NSEC_PER_USEC);
    let min = (core::ptr::read_volatile(core::ptr::addr_of!(sysctl_sched_dl_period_min)) as u64).wrapping_mul(NSEC_PER_USEC);
    !(period < min || period > max)
}

/// Initialize a deadline scheduling entity.
#[export_name = "init_dl_entity"]
pub(crate) unsafe extern "C" fn init_dl_entity_impl(dl_se: *mut bindings::sched_dl_entity) {
    sched::rb_clear_node(core::ptr::addr_of_mut!((*dl_se).rb_node));
    init_dl_task_timer_impl(dl_se);
    init_dl_inactive_task_timer_impl(dl_se);
    __dl_clear_params_impl(dl_se);
}

/// Whether a task's stored parameters differ from @attr.
#[export_name = "dl_param_changed"]
pub(crate) unsafe extern "C" fn dl_param_changed_impl(p: sched::TaskPtr, attr: *const abi::SchedAttr) -> bool {
    let dl_se = core::ptr::addr_of_mut!((*p).dl);
    (*dl_se).dl_runtime != (*attr).sched_runtime
        || (*dl_se).dl_deadline != (*attr).sched_deadline
        || (*dl_se).dl_period != (*attr).sched_period
        || (*dl_se).flags != (((*attr).sched_flags as c_uint) & sched::SCHED_DL_FLAGS_VAL)
}

/// Validate that shrinking a cpuset preserves deadline bandwidth capacity.
#[export_name = "dl_cpuset_cpumask_can_shrink"]
pub(crate) unsafe extern "C" fn dl_cpuset_cpumask_can_shrink_impl(
    cur: *const bindings::cpumask,
    trial: *const bindings::cpumask,
) -> c_int {
    let mut ret = 1;
    abi::rcu_read_lock();
    let cur_dl_b = dl_bw_of(abi::cpumask_any(cur) as c_int);
    let cap = __dl_bw_capacity(trial);
    let lock = core::ptr::addr_of_mut!((*cur_dl_b).lock).cast::<bindings::raw_spinlock_t>();
    let flags = abi::raw_spin_lock_irqsave(lock);
    if __dl_overflow_impl(cur_dl_b, cap, 0, 0) {
        ret = 0;
    }
    abi::raw_spin_unlock_irqrestore(lock, flags);
    abi::rcu_read_unlock();
    ret
}

const DL_BW_REQ_DEACTIVATE: c_int = 0;
const DL_BW_REQ_ALLOC: c_int = 1;
const DL_BW_REQ_FREE: c_int = 2;

#[inline(never)]
#[export_name = "dl_bw_manage"]
unsafe extern "C" fn dl_bw_manage_impl(req: c_int, cpu: c_int, dl_bw: u64) -> c_int {
    abi::rcu_read_lock();
    let dl_b = dl_bw_of(cpu);
    let lock = core::ptr::addr_of_mut!((*dl_b).lock).cast::<bindings::raw_spinlock_t>();
    let flags = abi::raw_spin_lock_irqsave(lock);
    let mut cap = dl_bw_capacity(cpu);
    let mut overflow = false;

    match req {
        DL_BW_REQ_FREE => {
            __dl_sub_impl(dl_b, dl_bw, dl_bw_cpus(cpu));
        }
        DL_BW_REQ_ALLOC => {
            overflow = __dl_overflow_impl(dl_b, cap, 0, dl_bw);
            if !overflow {
                __dl_add_impl(dl_b, dl_bw, dl_bw_cpus(cpu));
            }
        }
        _ => {
            cap = cap.wrapping_sub(sched::arch_scale_cpu_capacity(cpu));
            let dl_server_bw = dl_server_read_bw(cpu);
            if (*dl_b).total_bw.wrapping_sub(dl_server_bw) > 0 {
                if dl_bw_cpus(cpu).wrapping_sub(1) != 0 {
                    overflow = __dl_overflow_impl(dl_b, cap, dl_server_bw, 0);
                } else {
                    overflow = true;
                }
            }
        }
    }

    abi::raw_spin_unlock_irqrestore(lock, flags);
    abi::rcu_read_unlock();
    if overflow { -(abi::EBUSY as c_int) } else { 0 }
}

/// Validate CPU-hotplug deactivation of deadline bandwidth.
#[export_name = "dl_bw_deactivate"]
pub(crate) unsafe extern "C" fn dl_bw_deactivate_impl(cpu: c_int) -> c_int {
    dl_bw_manage_impl(DL_BW_REQ_DEACTIVATE, cpu, 0)
}

/// Reserve deadline bandwidth in a destination root domain.
#[export_name = "dl_bw_alloc"]
pub(crate) unsafe extern "C" fn dl_bw_alloc_impl(cpu: c_int, dl_bw: u64) -> c_int {
    dl_bw_manage_impl(DL_BW_REQ_ALLOC, cpu, dl_bw)
}

/// Release deadline bandwidth from a root domain.
#[export_name = "dl_bw_free"]
pub(crate) unsafe extern "C" fn dl_bw_free_impl(cpu: c_int, dl_bw: u64) {
    dl_bw_manage_impl(DL_BW_REQ_FREE, cpu, dl_bw);
}

/// Debugfs/proc deadline-rq printer.
#[export_name = "print_dl_stats"]
pub(crate) unsafe extern "C" fn print_dl_stats_impl(m: *mut c_void, cpu: c_int) {
    sched::print_dl_rq(m, cpu, core::ptr::addr_of_mut!((*abi::cpu_rq(cpu)).dl));
}

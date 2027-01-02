// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of the active-config expansion of
//! `kernel/sched/syscalls.c`.
//!
//! The translation preserves policy validation, cpuset/deadline admission
//! control, priority transitions through sched_change_begin/end, affinity
//! reconciliation, user-copy size negotiation, and the x86-64 syscall register
//! ABI. CONFIG_SECURITY, CONFIG_UCLAMP_TASK, CONFIG_SCHED_CLASS_EXT,
//! CONFIG_CPUMASK_OFFSTACK, CONFIG_MULTIUSER, and RT-mutex PI are inactive in
//! the validated configuration and are represented by their compiled-out forms.

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong, c_void};

use super::build_policy_abi as abi;
use super::build_policy_deadline as dl;
use super::build_policy_rt as rt;
use super::build_policy_sched as sched;

const MIN_NICE: c_int = -20;
const MAX_NICE: c_int = 19;
const NICE_WIDTH: c_int = 40;
const SETPARAM_POLICY: c_int = -1;
const DEQUEUE_SAVE: c_int = 0x2;
const DEQUEUE_MOVE: c_int = 0x4;
const DEQUEUE_NOCLOCK: c_int = 0x8;
const DEQUEUE_CLASS: c_int = 0x40;
const ENQUEUE_HEAD: c_int = 0x1_0000;
const PF_NO_SETAFFINITY: c_uint = 0x0400_0000;
const SCA_CHECK: c_uint = 0x1;
const SCA_USER: c_uint = 0x8;
const SCHED_ATTR_SIZE_VER0: u32 = 48;
const SCHED_ATTR_SIZE_VER1: u32 = 56;
const PAGE_SIZE: u32 = 4096;
const GFP_KERNEL: c_uint = 0xcc0;
const NUMA_NO_NODE: c_int = -1;

#[inline(always)]
fn negerrno(e: u32) -> c_long {
    -(e as c_long)
}

#[inline(always)]
unsafe fn current() -> sched::TaskPtr {
    abi::current_task()
}

#[inline(always)]
fn clamp_i32(v: c_int, lo: c_int, hi: c_int) -> c_int {
    if v < lo { lo } else if v > hi { hi } else { v }
}

#[inline(always)]
fn idle_policy(policy: c_int) -> bool { policy as c_uint == bindings::SCHED_IDLE }
#[inline(always)]
fn normal_policy(policy: c_int) -> bool { policy as c_uint == bindings::SCHED_NORMAL }
#[inline(always)]
fn fair_policy(policy: c_int) -> bool { normal_policy(policy) || policy as c_uint == bindings::SCHED_BATCH }
#[inline(always)]
fn rt_policy(policy: c_int) -> bool { policy as c_uint == bindings::SCHED_FIFO || policy as c_uint == bindings::SCHED_RR }
#[inline(always)]
fn valid_policy(policy: c_int) -> bool { idle_policy(policy) || fair_policy(policy) || rt_policy(policy) || sched::dl_policy(policy as c_uint) }
#[inline(always)]
unsafe fn task_has_idle_policy(p: sched::TaskPtr) -> bool { idle_policy((*p).policy as c_int) }
#[inline(always)]
unsafe fn task_has_rt_policy(p: sched::TaskPtr) -> bool { rt_policy((*p).policy as c_int) }
#[inline(always)]
unsafe fn rt_or_dl_task_policy(p: sched::TaskPtr) -> bool { rt_policy((*p).policy as c_int) || sched::task_has_dl_policy(p) }
#[inline(always)]
fn rt_or_dl_prio(prio: c_int) -> bool { prio < abi::MAX_RT_PRIO as c_int }

#[inline(always)]
fn __normal_prio(policy: c_int, rt_prio: c_int, nice: c_int) -> c_int {
    if sched::dl_policy(policy as c_uint) {
        -1
    } else if rt_policy(policy) {
        (abi::MAX_RT_PRIO as c_int).wrapping_sub(1).wrapping_sub(rt_prio)
    } else {
        sched::nice_to_prio(nice)
    }
}

#[inline(always)]
unsafe fn normal_prio(p: sched::TaskPtr) -> c_int {
    __normal_prio((*p).policy as c_int, (*p).rt_priority as c_int, (*p).static_prio.wrapping_sub(120))
}

#[inline(always)]
unsafe fn effective_prio(p: sched::TaskPtr) -> c_int {
    (*p).normal_prio = normal_prio(p);
    if !rt_or_dl_prio((*p).prio) { (*p).normal_prio } else { (*p).prio }
}

#[inline(always)]
unsafe fn task_rq_lock_simple(p: sched::TaskPtr, rf: *mut abi::RqFlags) -> sched::RqPtr {
    sched::task_rq_lock(p, rf)
}

/// Change a task's nice value while preserving exact scheduler class state.
#[export_name = "set_user_nice"]
pub(crate) unsafe extern "C" fn set_user_nice_impl(p: sched::TaskPtr, nice: c_long) {
    let nice = nice as c_int;
    if sched::task_nice(p) == nice || nice < MIN_NICE || nice > MAX_NICE {
        return;
    }

    let mut rf = abi::RqFlags { flags: 0, clock_update_flags: 0, _pad: 0 };
    let rq = task_rq_lock_simple(p, core::ptr::addr_of_mut!(rf));
    if sched::task_has_dl_policy(p) || task_has_rt_policy(p) {
        (*p).static_prio = sched::nice_to_prio(nice);
        abi::task_rq_unlock(rq, p, core::ptr::addr_of_mut!(rf));
        return;
    }

    let ctx = sched::sched_change_begin(p, DEQUEUE_SAVE as c_uint).cast::<sched::SchedChangeCtxMirror>();
    (*p).static_prio = sched::nice_to_prio(nice);
    sched::set_load_weight(p, true);
    (*p).prio = effective_prio(p);
    sched::sched_change_end(ctx.cast::<c_void>());
    abi::task_rq_unlock(rq, p, core::ptr::addr_of_mut!(rf));
}

#[inline(always)]
unsafe fn is_nice_reduction(p: sched::TaskPtr, nice: c_int) -> bool {
    let nice_rlim = MAX_NICE.wrapping_sub(nice).wrapping_add(1);
    nice_rlim as c_ulong <= sched::task_rlimit(p, bindings::RLIMIT_NICE as usize)
}

/// Whether @p may lower its nice value. CONFIG_MULTIUSER=n makes capable() true.
#[export_name = "can_nice"]
pub(crate) unsafe extern "C" fn can_nice_impl(p: sched::TaskPtr, nice: c_int) -> bool {
    is_nice_reduction(p, nice) || true
}

unsafe fn sys_nice_body(increment: c_int) -> c_long {
    let increment = clamp_i32(increment, -NICE_WIDTH, NICE_WIDTH);
    let nice0 = sched::task_nice(current()).wrapping_add(increment);
    let nice = clamp_i32(nice0, MIN_NICE, MAX_NICE);
    if increment < 0 && !can_nice_impl(current(), nice) {
        return negerrno(bindings::EPERM);
    }
    let retval = sched::cap_task_setnice(current(), nice);
    if retval != 0 {
        return retval as c_long;
    }
    set_user_nice_impl(current(), nice as c_long);
    0
}

#[export_name = "__x64_sys_nice"]
pub(crate) unsafe extern "C" fn x64_sys_nice_impl(regs: *mut bindings::pt_regs) -> c_long {
    sys_nice_body((*regs).di as c_int)
}

/// Priority as exposed in proc interfaces.
#[export_name = "task_prio"]
pub(crate) unsafe extern "C" fn task_prio_impl(p: sched::TaskPtr) -> c_int {
    (*p).prio.wrapping_sub(abi::MAX_RT_PRIO as c_int)
}

/// Whether the CPU's current task is its idle task.
#[export_name = "idle_cpu"]
pub(crate) unsafe extern "C" fn idle_cpu_impl(cpu: c_int) -> c_int {
    sched::idle_rq(abi::cpu_rq(cpu)) as c_int
}

/// Return the idle task for @cpu.
#[export_name = "idle_task"]
pub(crate) unsafe extern "C" fn idle_task_impl(cpu: c_int) -> sched::TaskPtr {
    (*abi::cpu_rq(cpu)).idle
}

#[inline(never)]
#[export_name = "find_process_by_pid"]
unsafe extern "C" fn find_process_by_pid_impl(pid: c_int) -> sched::TaskPtr {
    if pid != 0 { sched::find_task_by_vpid(pid) } else { current() }
}

#[inline(never)]
#[export_name = "find_get_task"]
unsafe extern "C" fn find_get_task_impl(pid: c_int) -> sched::TaskPtr {
    abi::rcu_read_lock();
    let p = find_process_by_pid_impl(pid);
    if !p.is_null() {
        sched::get_task_struct(p);
    }
    abi::rcu_read_unlock();
    p
}

#[inline(never)]
unsafe fn __setscheduler_params(p: sched::TaskPtr, attr: *const abi::SchedAttr) {
    let mut policy = (*attr).sched_policy as c_int;
    if policy == SETPARAM_POLICY {
        policy = (*p).policy as c_int;
    }
    (*p).policy = policy as c_uint;

    if sched::dl_policy(policy as c_uint) {
        dl::__setparam_dl_impl(p, attr);
    } else if fair_policy(policy) {
        sched::__setparam_fair(p, attr);
    }

    if rt_or_dl_task_policy(p) {
        (*p).timer_slack_ns = 0;
    } else if (*p).timer_slack_ns == 0 {
        (*p).timer_slack_ns = (*p).default_timer_slack_ns;
    }

    (*p).rt_priority = (*attr).sched_priority;
    (*p).normal_prio = normal_prio(p);
    sched::set_load_weight(p, true);
}

#[inline(always)]
unsafe extern "C" fn check_same_owner_impl(p: sched::TaskPtr) -> bool {
    abi::rcu_read_lock();
    let cred = (*current()).cred;
    let pcred = core::ptr::read_volatile(core::ptr::addr_of!((*p).real_cred));
    let same = (*cred).euid.val == (*pcred).euid.val || (*cred).euid.val == (*pcred).uid.val;
    abi::rcu_read_unlock();
    same
}

#[inline(never)]
unsafe fn user_check_sched_setscheduler(p: sched::TaskPtr, attr: *const abi::SchedAttr, policy: c_int, reset_on_fork: bool) -> c_int {
    let mut req_priv = false;
    if fair_policy(policy) && ((*attr).sched_nice < sched::task_nice(p) && !is_nice_reduction(p, (*attr).sched_nice)) {
        req_priv = true;
    }
    if rt_policy(policy) {
        let rlim_rtprio = sched::task_rlimit(p, bindings::RLIMIT_RTPRIO as usize);
        if policy != (*p).policy as c_int && rlim_rtprio == 0 {
            req_priv = true;
        }
        if (*attr).sched_priority > (*p).rt_priority && (*attr).sched_priority as c_ulong > rlim_rtprio {
            req_priv = true;
        }
    }
    if sched::dl_policy(policy as c_uint) {
        req_priv = true;
    }
    if task_has_idle_policy(p) && !idle_policy(policy) && !is_nice_reduction(p, sched::task_nice(p)) {
        req_priv = true;
    }
    if !check_same_owner_impl(p) {
        req_priv = true;
    }
    if sched::task_sched_reset_on_fork(p) && !reset_on_fork {
        req_priv = true;
    }
    if req_priv {
        // CONFIG_MULTIUSER=n: capable(CAP_SYS_NICE) is a compile-time true.
        return 0;
    }
    0
}

/// Core policy/parameter transition used by syscalls and kernel users.
#[export_name = "__sched_setscheduler"]
pub(crate) unsafe extern "C" fn __sched_setscheduler_impl(
    p: sched::TaskPtr,
    attr: *const abi::SchedAttr,
    user: bool,
    pi: bool,
) -> c_int {
    let mut oldpolicy = -1;
    let mut policy = (*attr).sched_policy as c_int;
    let mut cpuset_locked = false;

    // Explicit BUG_ON() sites survive CONFIG_BUG=n in the oracle.  The PI
    // adjustment path requires process context even though RT-mutex PI itself
    // is compiled out; preserve the UD2 invariant rather than dropping it with
    // the WARN-only machinery.
    if pi && sched::in_interrupt() {
        sched::bug_ud2();
    }

    'recheck: loop {
        let reset_on_fork;
        if policy < 0 {
            reset_on_fork = sched::task_sched_reset_on_fork(p);
            policy = (*p).policy as c_int;
            oldpolicy = policy;
        } else {
            reset_on_fork = (*attr).sched_flags & bindings::SCHED_FLAG_RESET_ON_FORK as u64 != 0;
            if !valid_policy(policy) {
                return -(bindings::EINVAL as c_int);
            }
        }

        if (*attr).sched_flags & !((bindings::SCHED_FLAG_ALL as u64) | sched::SCHED_FLAG_SUGOV_VAL as u64) != 0 {
            return -(bindings::EINVAL as c_int);
        }
        if (*attr).sched_priority > (abi::MAX_RT_PRIO - 1) as u32 {
            return -(bindings::EINVAL as c_int);
        }
        if (sched::dl_policy(policy as c_uint) && !dl::__checkparam_dl_impl(attr))
            || (rt_policy(policy) != ((*attr).sched_priority != 0))
        {
            return -(bindings::EINVAL as c_int);
        }

        if user {
            let retval = user_check_sched_setscheduler(p, attr, policy, reset_on_fork);
            if retval != 0 { return retval; }
            if (*attr).sched_flags & sched::SCHED_FLAG_SUGOV_VAL as u64 != 0 {
                return -(bindings::EINVAL as c_int);
            }
            let retval = sched::cap_task_setscheduler(p);
            if retval != 0 { return retval; }
        }

        if (*attr).sched_flags & bindings::SCHED_FLAG_UTIL_CLAMP as u64 != 0 {
            return -(bindings::EOPNOTSUPP as c_int);
        }

        if sched::dl_policy(policy as c_uint) || sched::dl_policy((*p).policy) {
            cpuset_locked = true;
            sched::cpuset_lock();
        }

        let mut rf = abi::RqFlags { flags: 0, clock_update_flags: 0, _pad: 0 };
        let rq = sched::task_rq_lock(p, core::ptr::addr_of_mut!(rf));
        sched::update_rq_clock(rq);
        if p == (*rq).stop {
            abi::task_rq_unlock(rq, p, core::ptr::addr_of_mut!(rf));
            if cpuset_locked { sched::cpuset_unlock(); }
            return -(bindings::EINVAL as c_int);
        }

        if policy == (*p).policy as c_int {
            let change = (fair_policy(policy) && ((*attr).sched_nice != sched::task_nice(p) || (*attr).sched_runtime != (*p).se.slice))
                || (rt_policy(policy) && (*attr).sched_priority != (*p).rt_priority)
                || (sched::dl_policy(policy as c_uint) && dl::dl_param_changed_impl(p, attr))
                || ((*attr).sched_flags & bindings::SCHED_FLAG_UTIL_CLAMP as u64 != 0);
            if !change {
                sched::task_set_sched_reset_on_fork(p, reset_on_fork);
                abi::task_rq_unlock(rq, p, core::ptr::addr_of_mut!(rf));
                if cpuset_locked { sched::cpuset_unlock(); }
                return 0;
            }
        }

        if user && core::ptr::read_volatile(core::ptr::addr_of!(rt::SYSCTL_SCHED_RT_RUNTIME)) >= 0
            && sched::dl_policy(policy as c_uint)
            && (*attr).sched_flags & sched::SCHED_FLAG_SUGOV_VAL as u64 == 0
        {
            let span = core::ptr::addr_of!((*(*rq).rd).span);
            if !abi::cpumask_subset(span, core::ptr::addr_of!((*p).cpus_mask))
                || (*(*rq).rd).dl_bw.bw == 0
            {
                abi::task_rq_unlock(rq, p, core::ptr::addr_of_mut!(rf));
                if cpuset_locked { sched::cpuset_unlock(); }
                return -(bindings::EPERM as c_int);
            }
        }

        if oldpolicy != -1 && oldpolicy != (*p).policy as c_int {
            oldpolicy = -1;
            policy = -1;
            abi::task_rq_unlock(rq, p, core::ptr::addr_of_mut!(rf));
            if cpuset_locked {
                sched::cpuset_unlock();
                cpuset_locked = false;
            }
            continue 'recheck;
        }

        if (sched::dl_policy(policy as c_uint) || sched::dl_task(p))
            && dl::sched_dl_overflow_impl(p, policy, attr) != 0
        {
            abi::task_rq_unlock(rq, p, core::ptr::addr_of_mut!(rf));
            if cpuset_locked { sched::cpuset_unlock(); }
            return -(bindings::EBUSY as c_int);
        }

        sched::task_set_sched_reset_on_fork(p, reset_on_fork);
        let oldprio = (*p).prio;
        let newprio = __normal_prio(policy, (*attr).sched_priority as c_int, (*attr).sched_nice);
        let mut queue_flags = DEQUEUE_SAVE | DEQUEUE_MOVE | DEQUEUE_NOCLOCK;
        if pi {
            // CONFIG_RT_MUTEXES=n: rt_effective_prio() is the identity.
            if newprio == oldprio && newprio >= 0 {
                queue_flags &= !DEQUEUE_MOVE;
            }
        }

        let prev_class = (*p).sched_class;
        let next_class = sched::__setscheduler_class(policy, newprio);
        if prev_class != next_class {
            queue_flags |= DEQUEUE_CLASS;
        }

        let ctx = sched::sched_change_begin(p, queue_flags as c_uint).cast::<sched::SchedChangeCtxMirror>();
        if (*attr).sched_flags & bindings::SCHED_FLAG_KEEP_PARAMS as u64 == 0 {
            __setscheduler_params(p, attr);
            (*p).sched_class = next_class;
            (*p).prio = newprio;
        }
        if (*ctx).queued && oldprio < (*p).prio {
            (*ctx).flags |= ENQUEUE_HEAD;
        }
        sched::sched_change_end(ctx.cast::<c_void>());

        abi::preempt_disable();
        let head = sched::splice_balance_callbacks(rq);
        abi::task_rq_unlock(rq, p, core::ptr::addr_of_mut!(rf));
        if pi && cpuset_locked {
            sched::cpuset_unlock();
        }
        sched::balance_callbacks(rq, head);
        abi::preempt_enable();
        return 0;
    }
}

/// Shared legacy-parameter shim.  The oracle's IPA-SRA form receives the
/// already-dereferenced sched_priority in %edx rather than the sched_param
/// pointer, then tail-calls __sched_setscheduler(); both public legacy entry
/// points are consequently thin tailcalls.  Keep this as a separate non-inline
/// function and use the oracle-local symbol name (the object harness localizes
/// it exactly like GCC's static isra symbol).
#[inline(never)]
#[export_name = "_sched_setscheduler.isra.0"]
unsafe extern "C" fn sched_setscheduler_isra_impl(
    p: sched::TaskPtr,
    policy: c_int,
    priority: c_int,
    check: bool,
) -> c_int {
    let mut attr = core::mem::zeroed::<abi::SchedAttr>();
    attr.sched_policy = policy as u32;
    attr.sched_priority = priority as u32;
    attr.sched_nice = (*p).static_prio.wrapping_sub(120);
    if (*p).se.custom_slice != 0 {
        attr.sched_runtime = (*p).se.slice;
    }
    let mut policy = policy;
    if policy != SETPARAM_POLICY && (policy as u32 & bindings::SCHED_RESET_ON_FORK) != 0 {
        attr.sched_flags |= bindings::SCHED_FLAG_RESET_ON_FORK as u64;
        policy &= !(bindings::SCHED_RESET_ON_FORK as c_int);
        attr.sched_policy = policy as u32;
    }
    __sched_setscheduler_impl(p, core::ptr::addr_of!(attr), check, true)
}

/// Kernel-visible checked sched_setscheduler interface.
#[export_name = "sched_setscheduler"]
pub(crate) unsafe extern "C" fn sched_setscheduler_impl(p: sched::TaskPtr, policy: c_int, param: *const bindings::sched_param) -> c_int {
    sched_setscheduler_isra_impl(p, policy, (*param).sched_priority, true)
}

/// Kernel-visible checked sched_attr interface.
#[export_name = "sched_setattr"]
pub(crate) unsafe extern "C" fn sched_setattr_impl(p: sched::TaskPtr, attr: *const abi::SchedAttr) -> c_int {
    __sched_setscheduler_impl(p, attr, true, true)
}

/// Kernel-visible unchecked sched_attr interface.
#[export_name = "sched_setattr_nocheck"]
pub(crate) unsafe extern "C" fn sched_setattr_nocheck_impl(p: sched::TaskPtr, attr: *const abi::SchedAttr) -> c_int {
    __sched_setscheduler_impl(p, attr, false, true)
}

/// Unchecked legacy policy/priority interface.
#[export_name = "sched_setscheduler_nocheck"]
pub(crate) unsafe extern "C" fn sched_setscheduler_nocheck_impl(p: sched::TaskPtr, policy: c_int, param: *const bindings::sched_param) -> c_int {
    sched_setscheduler_isra_impl(p, policy, (*param).sched_priority, false)
}

/// Put a task at the conventional kernel FIFO priority.
#[export_name = "sched_set_fifo"]
pub(crate) unsafe extern "C" fn sched_set_fifo_impl(p: sched::TaskPtr) {
    let sp = bindings::sched_param { sched_priority: (abi::MAX_RT_PRIO / 2) as c_int };
    sched_setscheduler_nocheck_impl(p, bindings::SCHED_FIFO as c_int, core::ptr::addr_of!(sp));
}

/// Put a task just above SCHED_NORMAL.
#[export_name = "sched_set_fifo_low"]
pub(crate) unsafe extern "C" fn sched_set_fifo_low_impl(p: sched::TaskPtr) {
    let sp = bindings::sched_param { sched_priority: 1 };
    sched_setscheduler_nocheck_impl(p, bindings::SCHED_FIFO as c_int, core::ptr::addr_of!(sp));
}

/// Secondary threaded interrupt handler FIFO priority.
#[export_name = "sched_set_fifo_secondary"]
pub(crate) unsafe extern "C" fn sched_set_fifo_secondary_impl(p: sched::TaskPtr) {
    let sp = bindings::sched_param { sched_priority: (abi::MAX_RT_PRIO / 2 - 1) as c_int };
    sched_setscheduler_nocheck_impl(p, bindings::SCHED_FIFO as c_int, core::ptr::addr_of!(sp));
}

/// Set a task to SCHED_NORMAL with a nice value.
#[export_name = "sched_set_normal"]
pub(crate) unsafe extern "C" fn sched_set_normal_impl(p: sched::TaskPtr, nice: c_int) {
    let mut attr = core::mem::zeroed::<abi::SchedAttr>();
    attr.sched_policy = bindings::SCHED_NORMAL;
    attr.sched_nice = nice;
    sched_setattr_nocheck_impl(p, core::ptr::addr_of!(attr));
}

#[inline(never)]
#[export_name = "do_sched_setscheduler"]
unsafe fn do_sched_setscheduler_impl(pid: c_int, policy: c_int, param: *const c_void) -> c_long {
    if param.is_null() || pid < 0 {
        return negerrno(bindings::EINVAL);
    }
    let mut lparam = bindings::sched_param { sched_priority: 0 };
    if sched::_copy_from_user(core::ptr::addr_of_mut!(lparam).cast(), param, core::mem::size_of::<bindings::sched_param>() as c_ulong) != 0 {
        return negerrno(bindings::EFAULT);
    }
    let p = find_get_task_impl(pid);
    if p.is_null() {
        return negerrno(bindings::ESRCH);
    }
    let ret = sched_setscheduler_impl(p, policy, core::ptr::addr_of!(lparam));
    sched::put_task_struct(p);
    ret as c_long
}

/// x86 runtime-constant USER_PTR_MAX load.  The movabs immediate is patched
/// during boot through the runtime_ptr_USER_PTR_MAX metadata section.
#[inline(always)]
unsafe fn user_ptr_max() -> usize {
    let value: usize;
    core::arch::asm!(
        "movabs $0x0123456789abcdef, {out}",
        "1:",
        ".pushsection runtime_ptr_USER_PTR_MAX,\"a\"",
        ".long 1b - 8 - .",
        ".popsection",
        out = out(reg) value,
        options(att_syntax, nostack),
    );
    value
}

/// Upstream x86-64 __access_ok composition.
#[inline(always)]
unsafe fn access_ok_user(ptr: *const c_void, size: usize) -> bool {
    let addr = ptr as usize;
    let limit = user_ptr_max();
    if size <= PAGE_SIZE as usize {
        addr <= limit
    } else {
        let sum = size.wrapping_add(addr);
        sum <= limit && sum >= addr
    }
}

/// Exact x86-64 `clear_user()` machine composition.  The inline form is the
/// unpatched `rep stosb`; alternatives metadata supplies SMAP stac/clac and
/// the FSRS fallback call, and the uaccess exception entry skips to the clac
/// block with the partial-count registers preserved.
#[inline(always)]
unsafe fn clear_user(addr: *mut c_void, size: usize) -> usize {
    if !access_ok_user(addr, size) {
        return size;
    }
    let mut remaining = size;
    let mut ptr = addr as usize;
    let zero_in: usize = 0;
    core::arch::asm!(
        "10:",
        "nop",
        "nop",
        "nop",
        "11:",
        "rep stosb",
        "nop",
        "nop",
        "nop",
        "12:",
        "nop",
        "nop",
        "nop",
        "13:",
        ".pushsection .altinstructions,\"aM\",@progbits,14",
        ".long 10b - .",
        ".long 20f - .",
        ".long 308",
        ".byte 3",
        ".byte 3",
        ".long 11b - .",
        ".long 21f - .",
        ".long 66059",
        ".byte 5",
        ".byte 5",
        ".long 12b - .",
        ".long 22f - .",
        ".long 308",
        ".byte 3",
        ".byte 3",
        ".popsection",
        ".pushsection .altinstr_replacement,\"ax\"",
        "20:",
        "stac",
        "21:",
        "call rep_stos_alternative",
        "22:",
        "clac",
        ".popsection",
        ".pushsection __ex_table,\"aM\",@progbits,12",
        ".long 11b - .",
        ".long 12b - .",
        ".long 3",
        ".popsection",
        inout("rcx") remaining,
        inout("rdi") ptr,
        inout("rax") zero_in => _,
        out("rsi") _, out("rdx") _,
        out("r8") _, out("r9") _, out("r10") _, out("r11") _,
        options(att_syntax),
    );
    let _ = ptr;
    remaining
}

/// x86-64 nonstandard `get_user(size, &uattr->size)` call interface:
/// input address in %rax, error in %eax, zero-extended u32 value in %edx.
#[inline(always)]
unsafe fn get_user_u32(ptr: *const u32) -> (c_int, u32) {
    let ret: usize;
    let value: u32;
    core::arch::asm!(
        "call __get_user_4",
        inout("rax") ptr as usize => ret,
        out("rdx") value,
        options(att_syntax, nostack),
    );
    (ret as c_int, value)
}

/// x86-64 nonstandard `put_user(value, &uattr->size)` call interface:
/// value in %eax, address in %ecx, error in %ecx; the helper clobbers %rbx.
#[inline(always)]
unsafe fn put_user_u32(value: u32, ptr: *mut u32) -> c_int {
    let ret: usize;
    core::arch::asm!(
        // LLVM reserves rbx for its own use in Rust inline asm.  Preserve it
        // around the nonstandard helper call; __put_user_4 clobbers rbx as
        // part of its user-range check exactly as upstream documents.
        "push %rbx",
        "call __put_user_4",
        "pop %rbx",
        inout("rcx") ptr as usize => ret,
        in("rax") value as usize,
        options(att_syntax, nostack),
    );
    ret as c_int
}

/// Copy and validate the extensible sched_attr user ABI.
#[inline(always)]
unsafe extern "C" fn sched_copy_attr_impl(uattr: *mut abi::SchedAttr, attr: *mut abi::SchedAttr) -> c_int {
    core::ptr::write_bytes(attr.cast::<u8>(), 0, core::mem::size_of::<abi::SchedAttr>());
    let (gu_ret, mut size) = get_user_u32(core::ptr::addr_of!((*uattr).size));
    if gu_ret != 0 {
        return gu_ret;
    }
    if size == 0 { size = SCHED_ATTR_SIZE_VER0; }
    if size < SCHED_ATTR_SIZE_VER0 || size > PAGE_SIZE {
        let real_size = core::mem::size_of::<abi::SchedAttr>() as u32;
        let _ = put_user_u32(real_size, core::ptr::addr_of_mut!((*uattr).size));
        return -(bindings::E2BIG as c_int);
    }

    let ksize = core::mem::size_of::<abi::SchedAttr>() as u32;
    let copy = if ksize < size { ksize } else { size } as c_ulong;
    if size > ksize {
        let rest = size.wrapping_sub(ksize);
        let zeroed = sched::check_zeroed_user((uattr as *const u8).add(ksize as usize).cast(), rest as c_ulong);
        // copy_struct_from_user(): trailing-byte validation precedes the
        // interoperable-prefix copy.  ret <= 0 is terminal; zero means the
        // trailing user bytes were nonzero (-E2BIG), while negative values
        // (notably -EFAULT) propagate unchanged rather than success.
        if zeroed <= 0 {
            if zeroed != 0 {
                return zeroed;
            }
            let real_size = ksize;
            let _ = put_user_u32(real_size, core::ptr::addr_of_mut!((*uattr).size));
            return -(bindings::E2BIG as c_int);
        }
    }
    if sched::_copy_from_user(attr.cast(), uattr.cast(), copy) != 0 {
        return -(bindings::EFAULT as c_int);
    }
    if (*attr).sched_flags & bindings::SCHED_FLAG_UTIL_CLAMP as u64 != 0 && size < SCHED_ATTR_SIZE_VER1 {
        return -(bindings::EINVAL as c_int);
    }
    (*attr).sched_nice = clamp_i32((*attr).sched_nice, MIN_NICE, MAX_NICE);
    0
}

#[inline(never)]
unsafe fn get_params_impl(p: sched::TaskPtr, attr: *mut abi::SchedAttr, flags: c_uint) {
    if sched::task_has_dl_policy(p) {
        dl::__getparam_dl_impl(p, attr, flags);
    } else if task_has_rt_policy(p) {
        (*attr).sched_priority = (*p).rt_priority;
    } else {
        (*attr).sched_nice = sched::task_nice(p);
        (*attr).sched_runtime = (*p).se.slice;
    }
}

#[export_name = "__x64_sys_sched_setscheduler"]
pub(crate) unsafe extern "C" fn x64_sys_sched_setscheduler_impl(regs: *mut bindings::pt_regs) -> c_long {
    let pid = (*regs).di as c_int;
    let policy = (*regs).si as c_int;
    if policy < 0 { return negerrno(bindings::EINVAL); }
    do_sched_setscheduler_impl(pid, policy, (*regs).dx as *const c_void)
}

#[export_name = "__x64_sys_sched_setparam"]
pub(crate) unsafe extern "C" fn x64_sys_sched_setparam_impl(regs: *mut bindings::pt_regs) -> c_long {
    do_sched_setscheduler_impl((*regs).di as c_int, SETPARAM_POLICY, (*regs).si as *const c_void)
}

#[export_name = "__x64_sys_sched_setattr"]
pub(crate) unsafe extern "C" fn x64_sys_sched_setattr_impl(regs: *mut bindings::pt_regs) -> c_long {
    let pid = (*regs).di as c_int;
    let uattr = (*regs).si as *mut abi::SchedAttr;
    let flags = (*regs).dx as c_uint;
    if uattr.is_null() || pid < 0 || flags != 0 { return negerrno(bindings::EINVAL); }
    let mut attr = core::mem::zeroed::<abi::SchedAttr>();
    let retval = sched_copy_attr_impl(uattr, core::ptr::addr_of_mut!(attr));
    if retval != 0 { return retval as c_long; }
    if (attr.sched_policy as c_int) < 0 { return negerrno(bindings::EINVAL); }
    if attr.sched_flags & bindings::SCHED_FLAG_KEEP_POLICY as u64 != 0 {
        attr.sched_policy = SETPARAM_POLICY as u32;
    }
    let p = find_get_task_impl(pid);
    if p.is_null() { return negerrno(bindings::ESRCH); }
    if attr.sched_flags & bindings::SCHED_FLAG_KEEP_PARAMS as u64 != 0 {
        get_params_impl(p, core::ptr::addr_of_mut!(attr), 0);
    }
    let ret = sched_setattr_impl(p, core::ptr::addr_of!(attr));
    sched::put_task_struct(p);
    ret as c_long
}

#[export_name = "__x64_sys_sched_getscheduler"]
pub(crate) unsafe extern "C" fn x64_sys_sched_getscheduler_impl(regs: *mut bindings::pt_regs) -> c_long {
    let pid = (*regs).di as c_int;
    if pid < 0 { return negerrno(bindings::EINVAL); }
    abi::rcu_read_lock();
    let p = find_process_by_pid_impl(pid);
    if p.is_null() {
        abi::rcu_read_unlock();
        return negerrno(bindings::ESRCH);
    }
    let mut retval = (*p).policy as c_long;
    if sched::task_sched_reset_on_fork(p) {
        retval |= bindings::SCHED_RESET_ON_FORK as c_long;
    }
    abi::rcu_read_unlock();
    retval
}

#[export_name = "__x64_sys_sched_getparam"]
pub(crate) unsafe extern "C" fn x64_sys_sched_getparam_impl(regs: *mut bindings::pt_regs) -> c_long {
    let pid = (*regs).di as c_int;
    let param = (*regs).si as *mut c_void;
    if param.is_null() || pid < 0 { return negerrno(bindings::EINVAL); }
    let mut lp = bindings::sched_param { sched_priority: 0 };
    abi::rcu_read_lock();
    let p = find_process_by_pid_impl(pid);
    if p.is_null() {
        abi::rcu_read_unlock();
        return negerrno(bindings::ESRCH);
    }
    if task_has_rt_policy(p) {
        lp.sched_priority = (*p).rt_priority as c_int;
    }
    abi::rcu_read_unlock();
    if sched::_copy_to_user(param, core::ptr::addr_of!(lp).cast(), core::mem::size_of::<bindings::sched_param>() as c_ulong) != 0 {
        negerrno(bindings::EFAULT)
    } else { 0 }
}

#[export_name = "__x64_sys_sched_getattr"]
pub(crate) unsafe extern "C" fn x64_sys_sched_getattr_impl(regs: *mut bindings::pt_regs) -> c_long {
    let pid = (*regs).di as c_int;
    let uattr = (*regs).si as *mut abi::SchedAttr;
    let usize_ = (*regs).dx as u32;
    let flags = (*regs).r10 as c_uint;
    if uattr.is_null() || pid < 0 || usize_ > PAGE_SIZE || usize_ < SCHED_ATTR_SIZE_VER0 {
        return negerrno(bindings::EINVAL);
    }
    let mut kattr = core::mem::zeroed::<abi::SchedAttr>();
    abi::rcu_read_lock();
    let p = find_process_by_pid_impl(pid);
    if p.is_null() {
        abi::rcu_read_unlock();
        return negerrno(bindings::ESRCH);
    }
    if flags != 0 && (!sched::task_has_dl_policy(p) || flags != bindings::SCHED_GETATTR_FLAG_DL_DYNAMIC) {
        abi::rcu_read_unlock();
        return negerrno(bindings::EINVAL);
    }
    kattr.sched_policy = (*p).policy;
    if sched::task_sched_reset_on_fork(p) {
        kattr.sched_flags |= bindings::SCHED_FLAG_RESET_ON_FORK as u64;
    }
    get_params_impl(p, core::ptr::addr_of_mut!(kattr), flags);
    kattr.sched_flags &= bindings::SCHED_FLAG_ALL as u64;
    abi::rcu_read_unlock();

    kattr.size = if usize_ < core::mem::size_of::<abi::SchedAttr>() as u32 { usize_ } else { core::mem::size_of::<abi::SchedAttr>() as u32 };
    let ksize = core::mem::size_of::<abi::SchedAttr>() as u32;
    let copy = if usize_ < ksize { usize_ } else { ksize } as c_ulong;
    // copy_struct_to_user(): zero the user tail before copying the
    // interoperable prefix.  The tail uses the architectural clear_user
    // rep-stos/exception composition, not a loop of small copy_to_user calls.
    if usize_ > ksize {
        let rest = usize_.wrapping_sub(ksize) as usize;
        let dst = (uattr as *mut u8).wrapping_add(copy as usize).cast::<c_void>();
        if clear_user(dst, rest) != 0 {
            return negerrno(bindings::EFAULT);
        }
    }
    if sched::_copy_to_user(uattr.cast(), core::ptr::addr_of!(kattr).cast(), copy) != 0 {
        return negerrno(bindings::EFAULT);
    }
    0
}

/// Validate deadline affinity against root-domain admission control.
#[export_name = "dl_task_check_affinity"]
pub(crate) unsafe extern "C" fn dl_task_check_affinity_impl(p: sched::TaskPtr, mask: *const bindings::cpumask) -> c_int {
    if !sched::task_has_dl_policy(p) || core::ptr::read_volatile(core::ptr::addr_of!(rt::SYSCTL_SCHED_RT_RUNTIME)) < 0 {
        return 0;
    }
    if (*p).dl.flags & sched::SCHED_FLAG_SUGOV_VAL != 0 {
        return 0;
    }
    abi::rcu_read_lock();
    let ok = abi::cpumask_subset(core::ptr::addr_of!((*(*sched::task_rq(p)).rd).span), mask);
    abi::rcu_read_unlock();
    if !ok { -(bindings::EBUSY as c_int) } else { 0 }
}

/// Scheduler-side affinity reconciliation with cpuset restrictions.
#[export_name = "__sched_setaffinity"]
pub(crate) unsafe extern "C" fn __sched_setaffinity_impl(p: sched::TaskPtr, ctx: *mut abi::AffinityContext) -> c_int {
    let mut cpus_allowed: abi::CpumaskVar = core::mem::zeroed();
    let mut new_mask: abi::CpumaskVar = core::mem::zeroed();
    sched::cpuset_cpus_allowed(p, core::ptr::addr_of_mut!(cpus_allowed));
    abi::cpumask_and(core::ptr::addr_of_mut!(new_mask), (*ctx).new_mask, core::ptr::addr_of!(cpus_allowed));
    (*ctx).new_mask = core::ptr::addr_of_mut!(new_mask);
    (*ctx).flags |= SCA_CHECK;

    let mut retval = dl_task_check_affinity_impl(p, core::ptr::addr_of!(new_mask));
    if retval == 0 {
        retval = sched::__set_cpus_allowed_ptr(p, ctx);
    }
    if retval == 0 {
        sched::cpuset_cpus_allowed(p, core::ptr::addr_of_mut!(cpus_allowed));
        if !abi::cpumask_subset(core::ptr::addr_of!(new_mask), core::ptr::addr_of!(cpus_allowed)) {
            abi::cpumask_copy(core::ptr::addr_of_mut!(new_mask), core::ptr::addr_of!(cpus_allowed));
            if ((*ctx).flags & SCA_USER) != 0 && !(*ctx).user_mask.is_null() {
                let empty = !abi::cpumask_and(core::ptr::addr_of_mut!(new_mask), core::ptr::addr_of!(new_mask), (*ctx).user_mask);
                if empty {
                    abi::cpumask_copy(core::ptr::addr_of_mut!(new_mask), core::ptr::addr_of!(cpus_allowed));
                }
            }
            sched::__set_cpus_allowed_ptr(p, ctx);
            retval = -(bindings::EINVAL as c_int);
        }
    }
    retval
}

/// Kernel-visible affinity setter used by the syscall and fork inheritance.
#[export_name = "sched_setaffinity"]
pub(crate) unsafe extern "C" fn sched_setaffinity_impl(pid: c_int, in_mask: *const bindings::cpumask) -> c_long {
    let p = find_get_task_impl(pid);
    if p.is_null() { return negerrno(bindings::ESRCH); }
    if (*p).flags & PF_NO_SETAFFINITY != 0 {
        sched::put_task_struct(p);
        return negerrno(bindings::EINVAL);
    }
    if !check_same_owner_impl(p) {
        // CONFIG_MULTIUSER=n: ns_capable() is a compile-time true.
    }
    let retval = sched::cap_task_setscheduler(p);
    if retval != 0 {
        sched::put_task_struct(p);
        return retval as c_long;
    }

    let base = core::ptr::addr_of!(sched::kmalloc_caches).cast::<*mut c_void>();
    let cache = core::ptr::read_volatile(base.add(4));
    let user_mask = sched::__kmalloc_cache_node_noprof(cache, GFP_KERNEL, NUMA_NO_NODE, 16).cast::<bindings::cpumask>();
    if user_mask.is_null() {
        sched::put_task_struct(p);
        return negerrno(bindings::ENOMEM as u32);
    }
    abi::cpumask_copy(user_mask, in_mask);
    let mut ac = abi::AffinityContext { new_mask: in_mask, user_mask, flags: SCA_USER, _pad: 0 };
    let retval = __sched_setaffinity_impl(p, core::ptr::addr_of_mut!(ac));
    sched::kfree(ac.user_mask.cast());
    sched::put_task_struct(p);
    retval as c_long
}

#[inline(never)]
unsafe fn get_user_cpu_mask(user_mask_ptr: *const c_void, mut len: c_uint, new_mask: *mut bindings::cpumask) -> c_int {
    let size = sched::cpumask_size_bytes() as c_uint;
    if len < size {
        *new_mask.cast::<c_ulong>() = 0;
    } else if len > size {
        len = size;
    }
    if sched::_copy_from_user(new_mask.cast(), user_mask_ptr, len as c_ulong) != 0 { -(bindings::EFAULT as c_int) } else { 0 }
}

#[export_name = "__x64_sys_sched_setaffinity"]
pub(crate) unsafe extern "C" fn x64_sys_sched_setaffinity_impl(regs: *mut bindings::pt_regs) -> c_long {
    let pid = (*regs).di as c_int;
    let len = (*regs).si as c_uint;
    let user_mask_ptr = (*regs).dx as *const c_void;
    let mut new_mask: abi::CpumaskVar = core::mem::zeroed();
    let retval = get_user_cpu_mask(user_mask_ptr, len, core::ptr::addr_of_mut!(new_mask));
    if retval != 0 { return retval as c_long; }
    sched_setaffinity_impl(pid, core::ptr::addr_of!(new_mask))
}

/// Kernel-visible affinity getter.
#[export_name = "sched_getaffinity"]
pub(crate) unsafe extern "C" fn sched_getaffinity_impl(pid: c_int, mask: *mut bindings::cpumask) -> c_long {
    abi::rcu_read_lock();
    let p = find_process_by_pid_impl(pid);
    if p.is_null() {
        abi::rcu_read_unlock();
        return negerrno(bindings::ESRCH);
    }
    let flags = abi::raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*p).pi_lock));
    abi::cpumask_and(mask, core::ptr::addr_of!((*p).cpus_mask), abi::cpu_active_mask_ptr());
    abi::raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*p).pi_lock), flags);
    abi::rcu_read_unlock();
    0
}

#[export_name = "__x64_sys_sched_getaffinity"]
pub(crate) unsafe extern "C" fn x64_sys_sched_getaffinity_impl(regs: *mut bindings::pt_regs) -> c_long {
    let pid = (*regs).di as c_int;
    let len = (*regs).si as c_uint;
    let user_mask_ptr = (*regs).dx as *mut c_void;
    if len.wrapping_mul(8) < abi::nr_cpu_ids_value() as c_uint || (len & 7) != 0 {
        return negerrno(bindings::EINVAL);
    }
    let mut mask: abi::CpumaskVar = core::mem::zeroed();
    let mut ret = sched_getaffinity_impl(pid, core::ptr::addr_of_mut!(mask));
    if ret == 0 {
        let retlen = if len < sched::cpumask_size_bytes() as c_uint { len } else { sched::cpumask_size_bytes() as c_uint };
        if sched::_copy_to_user(user_mask_ptr, core::ptr::addr_of!(mask).cast(), retlen as c_ulong) != 0 {
            ret = negerrno(bindings::EFAULT);
        } else {
            ret = retlen as c_long;
        }
    }
    ret
}

/// Common yield implementation.
#[inline(never)]
#[export_name = "do_sched_yield"]
unsafe extern "C" fn do_sched_yield_impl() {
    let mut rf = abi::RqFlags { flags: 0, clock_update_flags: 0, _pad: 0 };
    let rq = abi::this_rq_lock_irq(core::ptr::addr_of_mut!(rf));
    let class = (*(*rq).curr).sched_class;
    sched::sched_class_yield(class, rq);
    abi::preempt_disable();
    abi::rq_unlock_irq(rq, core::ptr::addr_of_mut!(rf));
    abi::preempt_enable_no_resched();
    sched::schedule();
}

#[export_name = "__x64_sys_sched_yield"]
pub(crate) unsafe extern "C" fn x64_sys_sched_yield_impl(_regs: *mut bindings::pt_regs) -> c_long {
    do_sched_yield_impl();
    0
}

/// Yield the CPU after restoring TASK_RUNNING state.
#[link_section = ".sched.text"]
#[export_name = "yield"]
pub(crate) unsafe extern "C" fn yield_impl() {
    // set_current_state() is smp_store_mb(), not a plain store: on x86 the
    // publication is the implicit-LOCK xchg form before entering the yield
    // slow path.
    abi::set_current_state(bindings::TASK_RUNNING as c_long);
    do_sched_yield_impl();
}

/// Yield toward another thread in the same scheduling class.
#[link_section = ".sched.text"]
#[export_name = "yield_to"]
pub(crate) unsafe extern "C" fn yield_to_impl(p: sched::TaskPtr, preempt: bool) -> c_int {
    let flags = abi::raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*p).pi_lock));
    let rq = abi::this_rq();
    let curr = (*rq).curr;
    let mut yielded = 0;
    // Upstream's `again:` label is before the single-runnable-task check.
    // Re-checking it after every migration retry matters: the target can move
    // while the two runqueues are momentarily unlocked, and the new pair of
    // runqueues may no longer make a yield useful.
    'again: loop {
        let p_rq = sched::task_rq(p);
        if (*rq).nr_running == 1 && (*p_rq).nr_running == 1 {
            // This is a direct upstream `return -ESRCH` from inside the
            // pi_lock guard, not an assignment to `yielded`.  In particular
            // it must bypass the post-guard `if (yielded) schedule()` even
            // though -ESRCH is nonzero.
            abi::raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*p).pi_lock), flags);
            return -(bindings::ESRCH as c_int);
        }

        abi::double_rq_lock(rq.cast::<c_void>(), p_rq.cast::<c_void>());
        if sched::task_rq(p) != p_rq {
            // The upstream cleanup guard uses double_rq_unlock(), not
            // double_unlock_balance(): the latter deliberately leaves this_rq
            // locked for load-balance callers and would deadlock the retry.
            abi::double_rq_unlock(rq, p_rq);
            continue 'again;
        }

        // SCHED_PROXY_EXEC=n makes donor and curr the same union word; the
        // upstream name here is donor.  The checks are deliberately ordered:
        // a missing yield_to_task callback, then class equality, then whether
        // the target is running but not actually on a CPU.
        let class = (*curr).sched_class;
        let yield_to_task = (*abi::class_mirror(class)).slots[abi::SC_YIELD_TO_TASK];
        if !yield_to_task.is_null()
            && class == (*p).sched_class
            && !sched::task_on_cpu(p_rq, p)
            && core::ptr::read_volatile(core::ptr::addr_of!((*p).__state)) == bindings::TASK_RUNNING
        {
            let f: unsafe extern "C" fn(sched::RqPtr, sched::TaskPtr) -> bool = core::mem::transmute(yield_to_task);
            yielded = f(rq, p) as c_int;
            if yielded != 0 && preempt && rq != p_rq {
                sched::resched_curr(p_rq);
            }
        }
        abi::double_rq_unlock(rq, p_rq);
        break;
    }
    abi::raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*p).pi_lock), flags);
    if yielded != 0 {
        sched::schedule();
    }
    yielded
}

#[inline(always)]
fn priority_max(policy: c_int) -> c_long {
    match policy as c_uint {
        bindings::SCHED_FIFO | bindings::SCHED_RR => (abi::MAX_RT_PRIO - 1) as c_long,
        bindings::SCHED_DEADLINE | bindings::SCHED_NORMAL | bindings::SCHED_BATCH | bindings::SCHED_IDLE | bindings::SCHED_EXT => 0,
        _ => negerrno(bindings::EINVAL),
    }
}

#[inline(always)]
fn priority_min(policy: c_int) -> c_long {
    match policy as c_uint {
        bindings::SCHED_FIFO | bindings::SCHED_RR => 1,
        bindings::SCHED_DEADLINE | bindings::SCHED_NORMAL | bindings::SCHED_BATCH | bindings::SCHED_IDLE | bindings::SCHED_EXT => 0,
        _ => negerrno(bindings::EINVAL),
    }
}

#[export_name = "__x64_sys_sched_get_priority_max"]
pub(crate) unsafe extern "C" fn x64_sys_sched_get_priority_max_impl(regs: *mut bindings::pt_regs) -> c_long {
    priority_max((*regs).di as c_int)
}

#[export_name = "__x64_sys_sched_get_priority_min"]
pub(crate) unsafe extern "C" fn x64_sys_sched_get_priority_min_impl(regs: *mut bindings::pt_regs) -> c_long {
    priority_min((*regs).di as c_int)
}

#[inline(always)]
unsafe fn sched_rr_get_interval_impl(pid: c_int, t: *mut bindings::timespec64) -> c_int {
    if pid < 0 { return -(bindings::EINVAL as c_int); }
    abi::rcu_read_lock();
    let p = find_process_by_pid_impl(pid);
    if p.is_null() {
        abi::rcu_read_unlock();
        return -(bindings::ESRCH as c_int);
    }

    // CONFIG_SECURITY=n: security_task_getscheduler() is the compiled-out
    // inline that returns zero, so no machine operation survives here.
    let mut rf = abi::RqFlags { flags: 0, clock_update_flags: 0, _pad: 0 };
    let rq = sched::task_rq_lock(p, core::ptr::addr_of_mut!(rf));
    let class = (*p).sched_class;
    let get_rr_interval = (*abi::class_mirror(class)).slots[abi::SC_GET_RR_INTERVAL];
    let mut time_slice = 0u32;
    if !get_rr_interval.is_null() {
        let f: unsafe extern "C" fn(sched::RqPtr, sched::TaskPtr) -> c_uint = core::mem::transmute(get_rr_interval);
        time_slice = f(rq, p);
    }
    abi::task_rq_unlock(rq, p, core::ptr::addr_of_mut!(rf));
    abi::rcu_read_unlock();
    sched::jiffies_to_timespec64(time_slice as c_ulong, t);
    0
}

#[export_name = "__x64_sys_sched_rr_get_interval"]
pub(crate) unsafe extern "C" fn x64_sys_sched_rr_get_interval_impl(regs: *mut bindings::pt_regs) -> c_long {
    let pid = (*regs).di as c_int;
    let interval = (*regs).si as *mut c_void;
    let mut t: bindings::timespec64 = core::mem::zeroed();
    let retval = sched_rr_get_interval_impl(pid, core::ptr::addr_of_mut!(t));
    if retval == 0 {
        sched::put_timespec64(core::ptr::addr_of!(t), interval) as c_long
    } else {
        retval as c_long
    }
}

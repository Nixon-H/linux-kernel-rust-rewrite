// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `kernel/sched/completion.c`
//! as textually included by `kernel/sched/build_utility.c`.
//!
//! Completions: one-shot synchronization built on simple wait queues.
//!
//! Memory-ordering and state-machine contract preservation:
//!
//! - `complete`/`complete_on_current_cpu` increment `done` (saturating at
//!   UINT_MAX) under the wait-queue raw lock before waking; the upstream
//!   full-barrier-before-task-state property of the wakeup path is inherited
//!   from the exact swait/ttwu composition — no fence is added or removed.
//! - `complete_all` publishes `done = UINT_MAX` under the same lock before the
//!   all-wake scan.
//! - `do_wait_for_common` preserves the exact loop shape: signal check first
//!   (with -ERESTARTSYS break), prepare-to-swait, plain state store, unlock,
//!   action round trip, relock, and the `!x->done && timeout` continuation
//!   condition; the finish/unlink happens after the loop and the early return
//!   applies when done is still zero.
//! - The decrement `x->done != UINT_MAX && x->done--` and the `timeout ?: 1`
//!   elvis result are preserved exactly.
//! - `try_wait_for_completion` preserves the lockless READ_ONCE fast reject,
//!   the locked recheck, and the conditional decrement.
//! - `completion_done` preserves the take-and-release dance after the
//!   lockless fast path (needed so a concurrent complete() finishes with the
//!   storage before it can be freed).
//!
//! CONFIG dependency edges: lockdep complete-acquire/release and the RT
//! threaded-context assertion compile away; might_sleep() is empty in this
//! non-debug configuration.  No scheduler-config wildcard affects this file.

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong};
use kernel::prelude::*;

use super::build_utility_abi as abi;
use super::build_utility_swait as swait;
use super::build_utility_wait as list;

unsafe extern "C" {
    fn _raw_spin_lock_irq(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_unlock_irq(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_lock_irqsave(lock: *mut bindings::raw_spinlock_t) -> c_ulong;
    fn _raw_spin_unlock_irqrestore(lock: *mut bindings::raw_spinlock_t, flags: c_ulong);
    fn schedule_timeout(timeout: c_long) -> c_long;
    fn io_schedule_timeout(timeout: c_long) -> c_long;
}

const _: () = assert!(core::mem::size_of::<bindings::completion>() == 32);
const _: () = assert!(core::mem::offset_of!(bindings::completion, done) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::completion, wait) == 8);
const _: () = assert!(core::mem::size_of::<bindings::swait_queue>() == 24);

/// raw irqsave lock of the completion wait-queue lock.
///
/// # Safety
///
/// Valid completion storage.
#[inline(always)]
unsafe fn xlock_irqsave(x: *mut bindings::completion) -> c_ulong {
    // SAFETY: caller contract.
    unsafe { _raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*x).wait.lock).cast()) }
}

/// raw irqrestore unlock of the completion wait-queue lock.
///
/// # Safety
///
/// Lock held.
#[inline(always)]
unsafe fn xunlock_irqrestore(x: *mut bindings::completion, flags: c_ulong) {
    // SAFETY: caller contract.
    unsafe { _raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*x).wait.lock).cast(), flags) }
}

/// READ_ONCE(x->done) — single-copy volatile dword load.
///
/// # Safety
///
/// Valid completion storage.
#[inline(always)]
unsafe fn done_read(x: *const bindings::completion) -> c_uint {
    // SAFETY: caller contract.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*x).done)) }
}

/// Upstream `complete_with_flags` — oracle-local exact-name helper.
///
/// # Safety
///
/// Valid completion storage.
#[inline(never)]
#[export_name = "complete_with_flags"]
unsafe extern "C" fn complete_with_flags_impl(x: *mut bindings::completion, wake_flags: c_int) {
    // SAFETY: upstream contract.
    unsafe {
        let flags = xlock_irqsave(x);
        if core::ptr::read_volatile(core::ptr::addr_of!((*x).done)) != c_uint::MAX {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*x).done),
                core::ptr::read_volatile(core::ptr::addr_of!((*x).done)).wrapping_add(1),
            );
        }
        swait::swake_up_locked(core::ptr::addr_of_mut!((*x).wait), wake_flags);
        xunlock_irqrestore(x, flags);
    }
}

/// Upstream `complete_on_current_cpu` — not exported, but visible in the
/// oracle object as a non-static function.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn complete_on_current_cpu(x: *mut bindings::completion) {
    // SAFETY: upstream contract.
    unsafe { complete_with_flags_impl(x, abi::WF_CURRENT_CPU) }
}

/// Upstream `complete`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn complete(x: *mut bindings::completion) {
    // SAFETY: upstream contract.
    unsafe { complete_with_flags_impl(x, 0) }
}

/// Upstream `complete_all` — permanent done publication with the all-wake.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn complete_all(x: *mut bindings::completion) {
    // SAFETY: upstream contract.  lockdep_assert_RT_in_threaded_ctx() is
    // inactive in this configuration.
    unsafe {
        let flags = xlock_irqsave(x);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*x).done), c_uint::MAX);
        swait::swake_up_all_locked_impl(core::ptr::addr_of_mut!((*x).wait));
        xunlock_irqrestore(x, flags);
    }
}

/// Upstream `do_wait_for_common` — the generic sleep loop.  Entered with the
/// wait-queue lock held (irqs disabled); re-acquired before return.
///
/// # Safety
///
/// Upstream internal contract; lock held on entry.
#[inline(never)]
#[export_name = "do_wait_for_common"]
unsafe extern "C" fn do_wait_for_common_impl(
    x: *mut bindings::completion,
    action: Option<unsafe extern "C" fn(c_long) -> c_long>,
    timeout: c_long,
    state: c_int,
) -> c_long {
    // SAFETY: upstream internal contract.  DECLARE_SWAITQUEUE is zeroed
    // stack storage whose task_list starts empty (self-linked after init).
    unsafe {
        let mut timeout = timeout;
        if core::ptr::read_volatile(core::ptr::addr_of!((*x).done)) == 0 {
            let mut waitq: bindings::swait_queue = core::mem::zeroed();
            list::init_list_head(core::ptr::addr_of_mut!(waitq.task_list));

            loop {
                if abi::signal_pending_state(state as c_long, abi::current_task()) {
                    timeout = -abi::ERESTARTSYS;
                    break;
                }
                swait::prepare_to_swait_locked_impl(core::ptr::addr_of_mut!((*x).wait), &mut waitq);
                abi::__set_current_state(state as c_long);
                _raw_spin_unlock_irq(core::ptr::addr_of_mut!((*x).wait.lock).cast());
                timeout = match action {
                    Some(f) => f(timeout),
                    None => timeout,
                };
                _raw_spin_lock_irq(core::ptr::addr_of_mut!((*x).wait.lock).cast());
                if !(core::ptr::read_volatile(core::ptr::addr_of!((*x).done)) == 0 && timeout != 0)
                {
                    break;
                }
            }
            swait::__finish_swait(core::ptr::addr_of_mut!((*x).wait), &mut waitq);
            if core::ptr::read_volatile(core::ptr::addr_of!((*x).done)) == 0 {
                return timeout;
            }
        }
        if core::ptr::read_volatile(core::ptr::addr_of!((*x).done)) != c_uint::MAX {
            let d = core::ptr::read_volatile(core::ptr::addr_of!((*x).done));
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*x).done), d - 1);
        }
        if timeout != 0 {
            timeout
        } else {
            1
        }
    }
}

/// Upstream `__wait_for_common` — the locking wrapper.  might_sleep() and the
/// lockdep complete acquire/release pair compile away in this configuration.
///
/// # Safety
///
/// Upstream internal contract.
#[inline(never)]
#[export_name = "__wait_for_common"]
unsafe extern "C" fn wait_for_common_locking_impl(
    x: *mut bindings::completion,
    action: Option<unsafe extern "C" fn(c_long) -> c_long>,
    timeout: c_long,
    state: c_int,
) -> c_long {
    // SAFETY: upstream internal contract.
    unsafe {
        _raw_spin_lock_irq(core::ptr::addr_of_mut!((*x).wait.lock).cast());
        let timeout = do_wait_for_common_impl(x, action, timeout, state);
        _raw_spin_unlock_irq(core::ptr::addr_of_mut!((*x).wait.lock).cast());
        timeout
    }
}

/// Upstream `wait_for_common` — oracle-local exact-name helper.
///
/// # Safety
///
/// Upstream internal contract.
#[inline(never)]
#[export_name = "wait_for_common"]
unsafe extern "C" fn wait_for_common_impl(
    x: *mut bindings::completion,
    timeout: c_long,
    state: c_int,
) -> c_long {
    // SAFETY: upstream internal contract.
    unsafe { wait_for_common_locking_impl(x, Some(schedule_timeout), timeout, state) }
}

/// Upstream `wait_for_common_io` — oracle-local exact-name helper.
///
/// # Safety
///
/// Upstream internal contract.
#[inline(never)]
#[export_name = "wait_for_common_io"]
unsafe extern "C" fn wait_for_common_io_impl(
    x: *mut bindings::completion,
    timeout: c_long,
    state: c_int,
) -> c_long {
    // SAFETY: upstream internal contract.
    unsafe { wait_for_common_locking_impl(x, Some(io_schedule_timeout), timeout, state) }
}

/// Upstream `wait_for_completion`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn wait_for_completion(x: *mut bindings::completion) {
    // SAFETY: upstream contract.
    unsafe {
        wait_for_common_impl(x, abi::MAX_SCHEDULE_TIMEOUT, abi::TASK_UNINTERRUPTIBLE as c_int);
    }
}

/// Upstream `wait_for_completion_timeout`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn wait_for_completion_timeout(
    x: *mut bindings::completion,
    timeout: c_ulong,
) -> c_ulong {
    // SAFETY: upstream contract.
    unsafe {
        wait_for_common_impl(x, timeout as c_long, abi::TASK_UNINTERRUPTIBLE as c_int) as c_ulong
    }
}

/// Upstream `wait_for_completion_io`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn wait_for_completion_io(x: *mut bindings::completion) {
    // SAFETY: upstream contract.
    unsafe {
        wait_for_common_io_impl(x, abi::MAX_SCHEDULE_TIMEOUT, abi::TASK_UNINTERRUPTIBLE as c_int);
    }
}

/// Upstream `wait_for_completion_io_timeout`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn wait_for_completion_io_timeout(
    x: *mut bindings::completion,
    timeout: c_ulong,
) -> c_ulong {
    // SAFETY: upstream contract.
    unsafe {
        wait_for_common_io_impl(x, timeout as c_long, abi::TASK_UNINTERRUPTIBLE as c_int)
            as c_ulong
    }
}

/// Upstream `wait_for_completion_interruptible`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn wait_for_completion_interruptible(
    x: *mut bindings::completion,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        let t = wait_for_common_impl(x, abi::MAX_SCHEDULE_TIMEOUT, abi::TASK_INTERRUPTIBLE as c_int);
        if t == -abi::ERESTARTSYS {
            return t as c_int;
        }
        0
    }
}

/// Upstream `wait_for_completion_interruptible_timeout`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn wait_for_completion_interruptible_timeout(
    x: *mut bindings::completion,
    timeout: c_ulong,
) -> c_long {
    // SAFETY: upstream contract.
    unsafe { wait_for_common_impl(x, timeout as c_long, abi::TASK_INTERRUPTIBLE as c_int) }
}

/// Upstream `wait_for_completion_killable`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn wait_for_completion_killable(x: *mut bindings::completion) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        let t = wait_for_common_impl(x, abi::MAX_SCHEDULE_TIMEOUT, abi::TASK_KILLABLE as c_int);
        if t == -abi::ERESTARTSYS {
            return t as c_int;
        }
        0
    }
}

/// Upstream `wait_for_completion_state`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn wait_for_completion_state(
    x: *mut bindings::completion,
    state: c_uint,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        let t = wait_for_common_impl(x, abi::MAX_SCHEDULE_TIMEOUT, state as c_int);
        if t == -abi::ERESTARTSYS {
            return t as c_int;
        }
        0
    }
}

/// Upstream `wait_for_completion_killable_timeout`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn wait_for_completion_killable_timeout(
    x: *mut bindings::completion,
    timeout: c_ulong,
) -> c_long {
    // SAFETY: upstream contract.
    unsafe { wait_for_common_impl(x, timeout as c_long, abi::TASK_KILLABLE as c_int) }
}

/// Upstream `try_wait_for_completion`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn try_wait_for_completion(x: *mut bindings::completion) -> bool {
    // SAFETY: upstream contract.
    unsafe {
        if done_read(x) == 0 {
            return false;
        }
        let mut ret = true;
        let flags = xlock_irqsave(x);
        if core::ptr::read_volatile(core::ptr::addr_of!((*x).done)) == 0 {
            ret = false;
        } else if core::ptr::read_volatile(core::ptr::addr_of!((*x).done)) != c_uint::MAX {
            let d = core::ptr::read_volatile(core::ptr::addr_of!((*x).done));
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*x).done), d - 1);
        }
        xunlock_irqrestore(x, flags);
        ret
    }
}

/// Upstream `completion_done`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn completion_done(x: *mut bindings::completion) -> bool {
    // SAFETY: upstream contract.
    unsafe {
        if done_read(x) == 0 {
            return false;
        }
        // Take-and-release: ensure a concurrent complete() is done touching
        // the storage before it may be freed.
        let flags = xlock_irqsave(x);
        xunlock_irqrestore(x, flags);
        true
    }
}

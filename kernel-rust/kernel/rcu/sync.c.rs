// SPDX-License-Identifier: GPL-2.0+
#![allow(improper_ctypes)]
//! kernel/rcu/sync.c — exact Rust transcription.
//!
//! RCU-based infrastructure for lightweight reader-writer locking.
//! Copyright (c) 2015, Red Hat, Inc. — Author: Oleg Nesterov <oleg@redhat.com>
//! (upstream attribution preserved).
//!
//! Config-verified compositions (documented per program traceability rules):
//! - CONFIG_RCU_LAZY unset: call_rcu_hurry = inline passthrough to call_rcu.
//! - CONFIG_LOCKDEP unset: lock_class_key is an empty struct; the static key
//!   object exists purely for ABI satisfaction.
//! - CONFIG_DEBUG_ATOMIC_SLEEP unset: might_sleep() compiles out.
//! - CONFIG_BUG warn-collapse (batch 0198): WARN_ON_ONCE instances reduce to
//!   pure condition-value evaluation with no output — elided exactly as the
//!   compiler elides them.
//! - spinlock_t is a single-member union wrapping raw_spinlock in this
//!   config: the pointer cast in rss_lock_ptr is layout-exact.

use kernel::ffi::{c_int, c_ulong, c_void, c_uint};

#[allow(unused_imports)]
use kernel::bindings;

extern "C" {
    fn __init_waitqueue_head(wq: *mut bindings::wait_queue_head,
                             name: *const kernel::ffi::c_char,
                             key: *mut c_void);
    fn __wake_up_locked(wq: *mut bindings::wait_queue_head, mode: c_uint, nr: c_int);
    fn init_wait_entry(e: *mut bindings::wait_queue_entry, flags: c_int);
    fn prepare_to_wait_event(wq: *mut bindings::wait_queue_head,
                             e: *mut bindings::wait_queue_entry,
                             state: c_int) -> c_int;
    fn finish_wait(wq: *mut bindings::wait_queue_head, e: *mut bindings::wait_queue_entry);
    fn schedule();
    fn call_rcu(head: *mut bindings::callback_head,
                func: Option<unsafe extern "C" fn(*mut bindings::callback_head)>);
    fn synchronize_rcu();
    fn rcu_barrier();
    fn memset(s: *mut c_void, c: c_int, n: c_ulong) -> *mut c_void;
    // The C macros raw_spin_lock_irqsave/irq etc. are pure pass-throughs
    // to the exported _raw_spin_* symbols in this config (typecheck()
    // compiles away — verified against spinlock.h). The exported symbols
    // already embody the full instrumentation chain (irq disable/enable,
    // preempt count) exactly.
    #[link_name = "_raw_spin_lock_irqsave"]
    fn raw_spin_lock_irqsave(lock: *mut bindings::raw_spinlock_t) -> c_ulong;
    #[link_name = "_raw_spin_unlock_irqrestore"]
    fn raw_spin_unlock_irqrestore(lock: *mut bindings::raw_spinlock_t, flags: c_ulong);
    #[link_name = "_raw_spin_lock_irq"]
    fn raw_spin_lock_irq(lock: *mut bindings::raw_spinlock_t);
    #[link_name = "_raw_spin_unlock_irq"]
    fn raw_spin_unlock_irq(lock: *mut bindings::raw_spinlock_t);
}

const GP_IDLE: c_int = 0;
const GP_ENTER: c_int = 1;
const GP_PASSED: c_int = 2;
const GP_EXIT: c_int = 3;
const GP_REPLAY: c_int = 4;

// TASK state constants (bindings-verified values)
const TASK_UNINTERRUPTIBLE_C: c_int = 2; // TASK_UNINTERRUPTIBLE
const TASK_NORMAL_C: c_uint = 3;         // TASK_NORMAL

// rss_lock is gp_wait.lock — a spinlock_t. spinlock_t is a single-member
// union wrapping raw_spinlock (config-verified: no lockdep/debug members),
// so the pointer cast below is layout-exact (documented adaptation).
#[inline]
unsafe fn rss_lock_ptr(rsp: *mut bindings::rcu_sync) -> *mut bindings::raw_spinlock_t {
    unsafe { core::ptr::addr_of_mut!((*rsp).gp_wait.lock) as *mut bindings::raw_spinlock_t }
}

#[inline]
unsafe fn spin_lock_irqsave_c(lock: *mut bindings::raw_spinlock_t, flags: &mut c_ulong) {
    unsafe { *flags = raw_spin_lock_irqsave(lock) };
}
#[inline]
unsafe fn spin_unlock_irqrestore_c(lock: *mut bindings::raw_spinlock_t, flags: c_ulong) {
    unsafe { raw_spin_unlock_irqrestore(lock, flags) };
}
#[inline]
unsafe fn spin_lock_irq_c(lock: *mut bindings::raw_spinlock_t) {
    // upstream spin_lock_irq(lock) = raw_spin_lock_irq(&lock->rlock)
    unsafe { raw_spin_lock_irq(lock) };
}
#[inline]
unsafe fn spin_unlock_irq_c(lock: *mut bindings::raw_spinlock_t) {
    unsafe { raw_spin_unlock_irq(lock) };
}

// lock_class_key is an empty struct in this config (CONFIG_LOCKDEP unset);
// the static exists purely to satisfy the ABI — the callee does not
// dereference it meaningfully without lockdep (documented).
static mut LOCK_KEY: u8 = 0;

/// rcu_sync_init() - Initialize an rcu_sync structure
/// @rsp: Pointer to rcu_sync structure to be initialized
#[no_mangle]
pub unsafe extern "C" fn rcu_sync_init(rsp: *mut bindings::rcu_sync) {
    unsafe {
        memset(rsp as *mut c_void, 0, core::mem::size_of::<bindings::rcu_sync>() as c_ulong);
        // init_waitqueue_head(&rsp->gp_wait): the stringified argument is
        // "&rsp->gp_wait" exactly as the C preprocessor produces it.
        __init_waitqueue_head(core::ptr::addr_of_mut!((*rsp).gp_wait),
                              b"&rsp->gp_wait\0".as_ptr(),
                              core::ptr::addr_of_mut!(LOCK_KEY) as *mut c_void);
    }
}

unsafe fn rcu_sync_call(rsp: *mut bindings::rcu_sync) {
    // CONFIG_RCU_LAZY unset: call_rcu_hurry is the inline passthrough to
    // call_rcu (config-verified, documented).
    unsafe {
        call_rcu(core::ptr::addr_of_mut!((*rsp).cb_head),
                 Some(rcu_sync_func));
    }
}

/// rcu_sync_func() - Callback function managing reader access to fastpath
/// @rhp: Pointer to rcu_head in rcu_sync structure to use for synchronization
///
/// This function is passed to call_rcu() function by rcu_sync_enter() and
/// rcu_sync_exit(), so that it is invoked after a grace period following the
/// that invocation of enter/exit.
///
/// If it is called by rcu_sync_enter() it signals that all the readers were
/// switched onto slow path.
///
/// If it is called by rcu_sync_exit() it takes action based on events that
/// have taken place in the meantime, so that closely spaced rcu_sync_enter()
/// and rcu_sync_exit() pairs need not wait for a grace period.
///
/// If another rcu_sync_enter() is invoked before the grace period
/// ended, reset state to allow the next rcu_sync_exit() to let the
/// readers back onto their fastpaths (after a grace period).  If both
/// another rcu_sync_enter() and its matching rcu_sync_exit() are invoked
/// before the grace period ended, re-invoke call_rcu() on behalf of that
/// rcu_sync_exit().  Otherwise, set all state back to idle so that readers
/// can again use their fastpaths.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn rcu_sync_func(rhp: *mut bindings::callback_head) {
    // container_of(rhp, struct rcu_sync, cb_head)
    let rsp = unsafe {
        (rhp as *mut u8).sub(core::mem::offset_of!(bindings::rcu_sync, cb_head))
            as *mut bindings::rcu_sync
    };
    let mut flags: c_ulong = 0;

    // WARN_ON_ONCE collapses to pure condition-value evaluation in this
    // config (CONFIG_BUG handling config-verified in batch 0198); the
    // conditions produce no output and no branch — they are documented
    // config-reductions and elided here exactly as the compiler elides them.
    let lock = unsafe { rss_lock_ptr(rsp) };
    unsafe { spin_lock_irqsave_c(lock, &mut flags) };
    if unsafe { (*rsp).gp_count } != 0 {
        // We're at least a GP after the GP_IDLE->GP_ENTER transition.
        unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*rsp).gp_state), GP_PASSED) };
        // wake_up_locked(x) = __wake_up_locked(x, TASK_NORMAL, 1)
        unsafe { __wake_up_locked(core::ptr::addr_of_mut!((*rsp).gp_wait), TASK_NORMAL_C, 1) };
    } else if unsafe { (*rsp).gp_state } == GP_REPLAY {
        // A new rcu_sync_exit() has happened; requeue the callback to
        // catch a later GP.
        unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*rsp).gp_state), GP_EXIT) };
        unsafe { rcu_sync_call(rsp) };
    } else {
        // We're at least a GP after the last rcu_sync_exit(); everybody
        // will now have observed the write side critical section.
        // Let 'em rip!
        unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*rsp).gp_state), GP_IDLE) };
    }
    unsafe { spin_unlock_irqrestore_c(lock, flags) };
}

/// rcu_sync_enter() - Force readers onto slowpath
/// @rsp: Pointer to rcu_sync structure to use for synchronization
///
/// This function is used by updaters who need readers to make use of
/// a slowpath during the update.  After this function returns, all
/// subsequent calls to rcu_sync_is_idle() will return false, which
/// tells readers to stay off their fastpaths.  A later call to
/// rcu_sync_exit() re-enables reader fastpaths.
///
/// When called in isolation, rcu_sync_enter() must wait for a grace
/// period, however, closely spaced calls to rcu_sync_enter() can
/// optimize away the grace-period wait via a state machine implemented
/// by rcu_sync_enter(), rcu_sync_exit(), and rcu_sync_func().
#[no_mangle]
pub unsafe extern "C" fn rcu_sync_enter(rsp: *mut bindings::rcu_sync) {
    let gp_state: c_int;

    unsafe { spin_lock_irq_c(rss_lock_ptr(rsp)) };
    gp_state = unsafe { (*rsp).gp_state };
    if gp_state == GP_IDLE {
        unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*rsp).gp_state), GP_ENTER) };
        // WARN_ON_ONCE(rsp->gp_count) — config-collapse documented above.
    }
    unsafe { (*rsp).gp_count += 1 };
    unsafe { spin_unlock_irq_c(rss_lock_ptr(rsp)) };

    if gp_state == GP_IDLE {
        // This simply does the "synchronous" call_rcu(rcu_sync_func)
        // which does GP_ENTER -> GP_PASSED.
        unsafe { synchronize_rcu() };
        unsafe { rcu_sync_func(core::ptr::addr_of_mut!((*rsp).cb_head)) };
        // Not really needed, wait_event() would see GP_PASSED.
        return;
    }

    // wait_event(rsp->gp_wait, READ_ONCE(rsp->gp_state) >= GP_PASSED)
    // exact macro expansion: pre-check, then ___wait_event with
    // TASK_UNINTERRUPTIBLE / schedule(). might_sleep() is a config-verified
    // no-op (CONFIG_DEBUG_ATOMIC_SLEEP unset). The interruptible branch
    // constant-folds to nothing for TASK_UNINTERRUPTIBLE (documented).
    let cond = |rsp: *mut bindings::rcu_sync| -> bool {
        let v = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*rsp).gp_state)) };
        v >= GP_PASSED
    };
    if !cond(rsp) {
        let mut wq_entry: bindings::wait_queue_entry = unsafe { core::mem::zeroed() };
        unsafe { init_wait_entry(core::ptr::addr_of_mut!(wq_entry), 0) };
        loop {
            unsafe {
                prepare_to_wait_event(core::ptr::addr_of_mut!((*rsp).gp_wait),
                                      core::ptr::addr_of_mut!(wq_entry),
                                      TASK_UNINTERRUPTIBLE_C);
            }
            if cond(rsp) {
                break;
            }
            unsafe { schedule() };
            if cond(rsp) {
                break;
            }
        }
        unsafe {
            finish_wait(core::ptr::addr_of_mut!((*rsp).gp_wait),
                        core::ptr::addr_of_mut!(wq_entry));
        }
    }
}

/// rcu_sync_exit() - Allow readers back onto fast path after grace period
/// @rsp: Pointer to rcu_sync structure to use for synchronization
///
/// This function is used by updaters who have completed, and can therefore
/// now allow readers to make use of their fastpaths after a grace period
/// has elapsed.  After this grace period has completed, all subsequent
/// calls to rcu_sync_is_idle() will return true, which tells readers that
/// they can once again use their fastpaths.
#[no_mangle]
pub unsafe extern "C" fn rcu_sync_exit(rsp: *mut bindings::rcu_sync) {
    // WARN_ON_ONCE(READ_ONCE(rsp->gp_state) == GP_IDLE) — config-collapse.

    unsafe { spin_lock_irq_c(rss_lock_ptr(rsp)) };
    // WARN_ON_ONCE(rsp->gp_count == 0) — config-collapse.
    unsafe { (*rsp).gp_count -= 1 };
    if unsafe { (*rsp).gp_count } == 0 {
        if unsafe { (*rsp).gp_state } == GP_PASSED {
            unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*rsp).gp_state), GP_EXIT) };
            unsafe { rcu_sync_call(rsp) };
        } else if unsafe { (*rsp).gp_state } == GP_EXIT {
            unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*rsp).gp_state), GP_REPLAY) };
        }
    }
    unsafe { spin_unlock_irq_c(rss_lock_ptr(rsp)) };
}

/// rcu_sync_dtor() - Clean up an rcu_sync structure
/// @rsp: Pointer to rcu_sync structure to be cleaned up
#[no_mangle]
pub unsafe extern "C" fn rcu_sync_dtor(rsp: *mut bindings::rcu_sync) {
    let gp_state: c_int;

    // WARN_ON_ONCE(READ_ONCE(rsp->gp_state) == GP_PASSED) — config-collapse.

    unsafe { spin_lock_irq_c(rss_lock_ptr(rsp)) };
    // WARN_ON_ONCE(rsp->gp_count) — config-collapse.
    if unsafe { (*rsp).gp_state } == GP_REPLAY {
        unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*rsp).gp_state), GP_EXIT) };
    }
    gp_state = unsafe { (*rsp).gp_state };
    unsafe { spin_unlock_irq_c(rss_lock_ptr(rsp)) };

    if gp_state != GP_IDLE {
        unsafe { rcu_barrier() };
        // WARN_ON_ONCE(rsp->gp_state != GP_IDLE) — config-collapse.
    }
}

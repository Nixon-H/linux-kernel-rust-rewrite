// SPDX-License-Identifier: GPL-2.0-or-later
#![allow(improper_ctypes)]
//! kernel/locking/qrwlock.c — exact Rust transcription.
//!
//! Queued read/write locks.
//! (C) Copyright 2013-2014 Hewlett-Packard Development Company, L.P.
//! Authors: Waiman Long <waiman.long@hp.com> (upstream attribution preserved).
//!
//! Config-verified compositions (documented per program traceability rules):
//! - atomic_cond_read_acquire(v,c) = smp_cond_load_acquire(&v->counter, c)
//!   = the READ_ONCE/cpu_relax spin loop followed by smp_rmb(); on x86
//!   smp_rmb is a pure compiler barrier (TSO hardware ordering, KCSAN
//!   config-verified absent) — exact expansion transcribed in Rust.
//! - atomic_cond_read_relaxed: the same loop WITHOUT the trailing barrier.
//! - trace_contention_begin/end: tracepoint no-op eliminations in this
//!   config (CONFIG_TRACEPOINTS-class resolution per irq batches).
//! - in_interrupt(): whole-composition shim (preempt-count mask chain).
//! - arch_spin_lock/unlock: whole-composition shims over the exact
//!   qspinlock inline expansion.
//! - The cnts member is accessed through the anonymous union exactly as
//!   upstream's homonymous-member layout.

use kernel::ffi::c_int;

#[allow(unused_imports)]
use kernel::bindings;

extern "C" {
    fn rust_helper_in_interrupt() -> bool;
    fn rust_helper_arch_spin_lock(lock: *mut bindings::arch_spinlock_t);
    fn rust_helper_arch_spin_unlock(lock: *mut bindings::arch_spinlock_t);
    fn rust_helper_cpu_relax();
    fn rust_helper_atomic_sub(i: c_int, v: *mut bindings::atomic_t);
    fn rust_helper_atomic_add(i: c_int, v: *mut bindings::atomic_t);
    fn rust_helper_atomic_or(i: c_int, v: *mut bindings::atomic_t);
    fn rust_helper_atomic_read(v: *const bindings::atomic_t) -> c_int;
    fn rust_helper_atomic_try_cmpxchg_acquire(v: *mut bindings::atomic_t, old: *mut c_int, new: c_int) -> bool;
}

const QW_WAITING: c_int = 0x100;
const QW_LOCKED: c_int = 0x0ff;
const QR_BIAS: c_int = 1 << 9; // _QR_SHIFT = 9

#[inline]
unsafe fn cnts_ptr(lock: *mut bindings::qrwlock) -> *mut bindings::atomic_t {
    // anonymous-union member access: cnts at offset 0 of the union at
    // offset 0 of the struct — the cast is layout-exact.
    lock as *mut bindings::atomic_t
}

#[inline]
unsafe fn wait_lock_ptr(lock: *mut bindings::qrwlock) -> *mut bindings::arch_spinlock_t {
    unsafe { core::ptr::addr_of_mut!((*lock).wait_lock) }
}

/// atomic_cond_read_acquire(&lock->cnts, cond) — exact expansion:
/// the relaxed spin loop then the acquire barrier (compiler-only on x86).
/// The condition is evaluated inline at each call site exactly as the C
/// macro does — hence the generic closure form preserving per-site text.
#[inline]
unsafe fn cond_read_acquire(cntsp: *const bindings::atomic_t, cond: impl Fn(c_int) -> bool) -> c_int {
    let counterp = unsafe { core::ptr::addr_of!((*cntsp).counter) };
    let val;
    loop {
        let v = unsafe { core::ptr::read_volatile(counterp) };
        if cond(v) {
            val = v;
            break;
        }
        unsafe { rust_helper_cpu_relax() };
    }
    // smp_acquire__after_ctrl_dep() = smp_rmb() = compiler barrier on x86
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Acquire);
    val
}

#[inline]
unsafe fn cond_read_relaxed(cntsp: *const bindings::atomic_t, cond: impl Fn(c_int) -> bool) -> c_int {
    let counterp = unsafe { core::ptr::addr_of!((*cntsp).counter) };
    loop {
        let v = unsafe { core::ptr::read_volatile(counterp) };
        if cond(v) {
            return v;
        }
        unsafe { rust_helper_cpu_relax() };
    }
}

/// queued_read_lock_slowpath - acquire read lock of a queued rwlock
/// @lock: Pointer to queued rwlock structure
#[no_mangle]
pub unsafe extern "C" fn queued_read_lock_slowpath(lock: *mut bindings::qrwlock) {
    // Readers come here when they cannot get the lock without waiting
    if unsafe { rust_helper_in_interrupt() } {
        // Readers in interrupt context will get the lock immediately
        // if the writer is just waiting (not holding the lock yet),
        // so spin with ACQUIRE semantics until the lock is available
        // without waiting in the queue.
        unsafe { cond_read_acquire(cnts_ptr(lock), |val| (val & QW_LOCKED) == 0) };
        return;
    }
    unsafe { rust_helper_atomic_sub(QR_BIAS, cnts_ptr(lock)) };

    // trace_contention_begin — no-op elimination documented above.

    // Put the reader into the wait queue
    unsafe { rust_helper_arch_spin_lock(wait_lock_ptr(lock)) };
    unsafe { rust_helper_atomic_add(QR_BIAS, cnts_ptr(lock)) };

    // The ACQUIRE semantics of the following spinning code ensure
    // that accesses can't leak upwards out of our subsequent critical
    // section in the case that the lock is currently held for write.
    unsafe { cond_read_acquire(cnts_ptr(lock), |val| (val & QW_LOCKED) == 0) };

    // Signal the next one in queue to become queue head
    unsafe { rust_helper_arch_spin_unlock(wait_lock_ptr(lock)) };

    // trace_contention_end — no-op elimination documented above.
}

/// queued_write_lock_slowpath - acquire write lock of a queued rwlock
/// @lock : Pointer to queued rwlock structure
#[no_mangle]
pub unsafe extern "C" fn queued_write_lock_slowpath(lock: *mut bindings::qrwlock) {
    let mut cnts: c_int;

    // trace_contention_begin — no-op elimination documented above.

    // Put the writer into the wait queue
    unsafe { rust_helper_arch_spin_lock(wait_lock_ptr(lock)) };

    // Try to acquire the lock directly if no reader is present
    cnts = unsafe { rust_helper_atomic_read(cnts_ptr(lock)) };
    if cnts == 0 && unsafe { rust_helper_atomic_try_cmpxchg_acquire(cnts_ptr(lock), core::ptr::addr_of_mut!(cnts), QW_LOCKED) } {
        // goto unlock — restructured as if/else exactly preserving the
        // bypass of the waiting-flag path.
        unsafe { rust_helper_arch_spin_unlock(wait_lock_ptr(lock)) };
        return;
    }

    // Set the waiting flag to notify readers that a writer is pending
    unsafe { rust_helper_atomic_or(QW_WAITING, cnts_ptr(lock)) };

    // When no more readers or writers, set the locked flag
    loop {
        cnts = unsafe { cond_read_relaxed(cnts_ptr(lock), |val| val == QW_WAITING) };
        if unsafe { rust_helper_atomic_try_cmpxchg_acquire(cnts_ptr(lock), core::ptr::addr_of_mut!(cnts), QW_LOCKED) } {
            break;
        }
    }
    unsafe { rust_helper_arch_spin_unlock(wait_lock_ptr(lock)) };

    // trace_contention_end — no-op elimination documented above.
}

kernel::export_c_symbol!(queued_read_lock_slowpath);
kernel::export_c_symbol!(queued_write_lock_slowpath);

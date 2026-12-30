// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `lib/lockref.c`.
//!
//! A lockref is a spinlock/reference-count pair atomically updated as one
//! naturally aligned 64-bit word when the active architecture configuration
//! supports that composition.  The validated configuration has
//! `CONFIG_ARCH_USE_CMPXCHG_LOCKREF=y`, `CONFIG_SMP=y`, little-endian x86-64,
//! and `SPINLOCK_SIZE=4`, so `USE_CMPXCHG_LOCKREF` is true.  This port
//! preserves the upstream 100-retry compare-exchange state machines, the
//! locked fallback slow paths, the exact dead-marker value, and the fact that
//! `lockref_put_or_lock` deliberately returns with the lock held when the
//! count cannot be decremented.
//!
//! Memory-ordering composition is intentionally explicit at the small x86-64
//! execution-environment edge.  `READ_ONCE(lockref->lock_count)` is a volatile
//! single-copy qword load, and `try_cmpxchg64_relaxed()` is the architectural
//! LOCK-prefixed qword cmpxchg used by the oracle.  Although the LKMM primitive
//! is relaxed, x86 implements it with that locked instruction rather than with
//! a helper or separate fence; the inline assembly's memory effects provide the
//! required compiler ordering.  No `rust_helper_*` interface is introduced.
//! Compiler-generated `.discard.addressable` records in the C oracle are dead
//! link-discarded export metadata and are intentionally not reproduced.

use kernel::bindings;
use kernel::ffi::c_int;
use kernel::prelude::*;

const LOCKREF_DEAD_VAL: c_int = -128;
const CMPXCHG_RETRY_LIMIT: c_int = 100;

const _: () = assert!(core::mem::size_of::<bindings::lockref>() == 8);
const _: () = assert!(core::mem::align_of::<bindings::lockref>() == 8);
const _: () = assert!(core::mem::size_of::<bindings::spinlock_t>() == 4);
const _: () = assert!(core::mem::size_of::<bindings::raw_spinlock_t>() == 4);
const _: () = assert!(core::mem::align_of::<bindings::spinlock_t>() == 4);
const _: () = assert!(core::mem::align_of::<bindings::raw_spinlock_t>() == 4);
const _: () = assert!(
    core::mem::offset_of!(bindings::lockref__bindgen_ty_1__bindgen_ty_1, lock) == 0
);
const _: () = assert!(
    core::mem::offset_of!(bindings::lockref__bindgen_ty_1__bindgen_ty_1, count) == 4
);
const _: () = assert!(core::mem::size_of::<c_int>() == 4);

/// Upstream `READ_ONCE(lockref->lock_count)`.
///
/// # Safety
///
/// `lockref` must point at valid naturally aligned lockref storage whose
/// concurrent readers/writers use the upstream lockref atomic protocol.
#[inline(always)]
unsafe fn read_once_lock_count(lockref: *const bindings::lockref) -> u64 {
    // SAFETY: the caller guarantees valid aligned lockref storage.  This is a
    // single-copy volatile read exactly matching upstream READ_ONCE; on the
    // active x86-64 target it lowers to one plain aligned qword mov.
    unsafe { core::ptr::read_volatile(lockref.cast::<u64>()) }
}

/// Active little-endian projection of `old.lock.rlock.raw_lock.val.counter`.
///
/// Any nonzero queued-spinlock word means locked-or-waiting for lockref
/// purposes.  In the active layout the qspinlock word is the low 32 bits of
/// the combined lockref word; the reference count is the high signed 32 bits.
#[inline(always)]
fn arch_spin_value_unlocked(lock_count: u64) -> bool {
    lock_count as u32 == 0
}

/// Active little-endian projection of `lockref.count` from the combined word.
#[inline(always)]
fn lockref_count(lock_count: u64) -> c_int {
    (lock_count >> 32) as u32 as c_int
}

/// Replace the count half while preserving the lock half, exactly like
/// assigning `new.count` in the upstream union copy.
#[inline(always)]
fn lockref_with_count(lock_count: u64, count: c_int) -> u64 {
    (lock_count & 0xffff_ffff) | ((count as u32 as u64) << 32)
}

/// x86-64 `try_cmpxchg64_relaxed()` on the combined lockref word.
///
/// The architectural cmpxchg returns the preceding memory value.  Equality
/// with the expected value identifies success; on failure the observed value
/// is written back to `old`, matching the upstream in-out parameter contract.
///
/// # Safety
///
/// `lockref` must be valid naturally aligned lockref storage.  Concurrent
/// accesses to the combined word must obey the upstream lockref protocol.
/// `old` must be valid writable local storage.
#[inline(always)]
unsafe fn try_cmpxchg64_relaxed(
    lockref: *mut bindings::lockref,
    old: *mut u64,
    new: u64,
) -> bool {
    // SAFETY: the caller supplies valid local expected-value storage.
    let expected = unsafe { *old };
    let observed: u64;
    let success: u8;
    // SAFETY: the caller supplies valid aligned atomic lockref storage.  The
    // instruction shape is the exact x86-64 form selected for upstream
    // try_cmpxchg64_relaxed: expected in %rax, LOCKed qword cmpxchg with the
    // memory word, preceding value left in %rax, and success taken from ZF
    // immediately after the RMW.  The default memory effects of Rust inline
    // asm prevent compiler reordering; there is no helper call.
    unsafe {
        core::arch::asm!(
            "lock cmpxchgq {new}, ({ptr})",
            "sete {success}",
            inout("rax") expected => observed,
            ptr = in(reg) lockref,
            new = in(reg) new,
            success = out(reg_byte) success,
            options(att_syntax, nostack),
        );
    }

    if success != 0 {
        true
    } else {
        // SAFETY: `old` remains valid writable local storage.  Upstream writes
        // the in-out expected cell only on the failure edge.
        unsafe {
            *old = observed;
        }
        false
    }
}

/// Pointer to the upstream `count` member at byte offset four.
///
/// # Safety
///
/// `lockref` must be valid lockref storage.  The returned raw pointer is only
/// valid for the caller to access under the locking/protocol discipline of the
/// operation being implemented.
#[inline(always)]
unsafe fn count_ptr(lockref: *mut bindings::lockref) -> *mut c_int {
    // SAFETY: the layout assertions above establish that count is at offset 4
    // within the eight-byte lockref object supplied by the caller.
    unsafe { (lockref as *mut u8).add(4).cast::<c_int>() }
}

/// Acquire the embedded lock through the same out-of-line raw spinlock entry
/// used by non-RT upstream `spin_lock()` in this configuration.
///
/// # Safety
///
/// `lockref` must be valid and the caller must obey normal spinlock ownership
/// rules.
#[inline(always)]
unsafe fn lockref_spin_lock(lockref: *mut bindings::lockref) {
    // SAFETY: the spinlock is the first member at offset zero and has the
    // active raw-spinlock representation asserted above.  The extern is the
    // exact upstream composition, not a substitute implementation.
    unsafe {
        bindings::_raw_spin_lock(lockref.cast::<bindings::raw_spinlock_t>());
    }
}

/// Release the embedded lock through upstream's exact raw spinlock entry.
///
/// # Safety
///
/// The caller must hold the embedded lock.
#[inline(always)]
unsafe fn lockref_spin_unlock(lockref: *mut bindings::lockref) {
    // SAFETY: ownership is the caller's contract; the layout cast is validated
    // by the compile-time representation assertions.
    unsafe {
        bindings::_raw_spin_unlock(lockref.cast::<bindings::raw_spinlock_t>());
    }
}

/// Active `assert_spin_locked()` composition.
///
/// `BUG_ON(!raw_spin_is_locked())` is an architectural `ud2` even with
/// `CONFIG_BUG` unset because x86 supplies `HAVE_ARCH_BUG`.  The qspinlock
/// locked predicate is any nonzero low 32-bit lock word.
///
/// # Safety
///
/// `lockref` must be valid lockref storage.  The upstream caller contract is
/// that the embedded spinlock is held; violating it traps and does not return.
#[inline(always)]
unsafe fn assert_spin_locked(lockref: *const bindings::lockref) {
    // SAFETY: the low qspinlock word occupies the first four bytes of valid
    // lockref storage.  atomic_read() in upstream is a volatile single-copy
    // read; any nonzero queued-spinlock state is locked for this predicate.
    let locked = unsafe { core::ptr::read_volatile(lockref.cast::<u32>()) } != 0;
    if !locked {
        // SAFETY: this is the architectural BUG trap used by the oracle.  It
        // has no return edge and is not a Rust panic/runtime-helper path.
        unsafe {
            core::arch::asm!("ud2", options(noreturn, nostack));
        }
    }
}

/// Increment a lockref unconditionally.
///
/// # Safety
///
/// Upstream ABI contract: `lockref` points at valid initialized storage and
/// the caller already holds a reference, so the count cannot be zero.  The
/// object must remain live for the duration of the call.
#[export]
pub unsafe extern "C" fn lockref_get(lockref: *mut bindings::lockref) {
    // SAFETY: `lockref` is valid under the exported caller contract.
    let mut old = unsafe { read_once_lock_count(lockref) };
    let mut retry = CMPXCHG_RETRY_LIMIT;

    while arch_spin_value_unlocked(old) {
        let new = lockref_with_count(old, lockref_count(old).wrapping_add(1));
        // SAFETY: `lockref` remains valid atomic lockref storage and `old` is
        // local expected-value storage updated on failure exactly as upstream.
        if unsafe { try_cmpxchg64_relaxed(lockref, &mut old, new) } {
            return;
        }
        retry -= 1;
        if retry == 0 {
            break;
        }
    }

    // SAFETY: normal upstream spinlock ownership rules apply.
    unsafe {
        lockref_spin_lock(lockref);
        let count = count_ptr(lockref);
        count.write(count.read().wrapping_add(1));
        lockref_spin_unlock(lockref);
    }
}

/// Increment a lockref unless its count is zero or dead.
///
/// Return true when the increment succeeded.
///
/// # Safety
///
/// Upstream ABI contract: `lockref` points at valid initialized storage and
/// remains live for the duration of the call.
#[export]
pub unsafe extern "C" fn lockref_get_not_zero(lockref: *mut bindings::lockref) -> bool {
    // SAFETY: `lockref` is valid under the exported caller contract.
    let mut old = unsafe { read_once_lock_count(lockref) };
    let mut retry = CMPXCHG_RETRY_LIMIT;

    while arch_spin_value_unlocked(old) {
        let old_count = lockref_count(old);
        let new = lockref_with_count(old, old_count.wrapping_add(1));
        if old_count <= 0 {
            return false;
        }
        // SAFETY: as in lockref_get, the local old word is updated by failure.
        if unsafe { try_cmpxchg64_relaxed(lockref, &mut old, new) } {
            return true;
        }
        retry -= 1;
        if retry == 0 {
            break;
        }
    }

    let mut retval = false;
    // SAFETY: the fallback is upstream's locked count update.
    unsafe {
        lockref_spin_lock(lockref);
        let count = count_ptr(lockref);
        let value = count.read();
        if value > 0 {
            count.write(value.wrapping_add(1));
            retval = true;
        }
        lockref_spin_unlock(lockref);
    }
    retval
}

/// Decrement a lockref and return its new value when possible.
///
/// Return -1 when the lockref was dead/locked or the lockless retry budget was
/// exhausted.
///
/// # Safety
///
/// Upstream ABI contract: `lockref` points at valid initialized storage and
/// remains live for the duration of the call.
#[export]
pub unsafe extern "C" fn lockref_put_return(lockref: *mut bindings::lockref) -> c_int {
    // SAFETY: `lockref` is valid under the exported caller contract.
    let mut old = unsafe { read_once_lock_count(lockref) };
    let mut retry = CMPXCHG_RETRY_LIMIT;

    while arch_spin_value_unlocked(old) {
        let old_count = lockref_count(old);
        let new_count = old_count.wrapping_sub(1);
        let new = lockref_with_count(old, new_count);
        if old_count <= 0 {
            return -1;
        }
        // SAFETY: valid atomic lockref storage and local expected-value cell.
        if unsafe { try_cmpxchg64_relaxed(lockref, &mut old, new) } {
            return new_count;
        }
        retry -= 1;
        if retry == 0 {
            break;
        }
    }

    -1
}

/// Decrement a lockref unless the pre-decrement count is at most one.
///
/// Return true when the count was decremented.  Return false with the embedded
/// lock still held when the count was already <= 1.
///
/// # Safety
///
/// Upstream ABI contract: `lockref` points at valid initialized storage and
/// remains live for the duration of the call.  A false return transfers lock
/// ownership to the caller, which must inspect/update state and release it.
#[export]
pub unsafe extern "C" fn lockref_put_or_lock(lockref: *mut bindings::lockref) -> bool {
    // SAFETY: `lockref` is valid under the exported caller contract.
    let mut old = unsafe { read_once_lock_count(lockref) };
    let mut retry = CMPXCHG_RETRY_LIMIT;

    'cmpxchg_loop: while arch_spin_value_unlocked(old) {
        let old_count = lockref_count(old);
        let new = lockref_with_count(old, old_count.wrapping_sub(1));
        if old_count <= 1 {
            break 'cmpxchg_loop;
        }
        // SAFETY: valid atomic lockref storage and local expected-value cell.
        if unsafe { try_cmpxchg64_relaxed(lockref, &mut old, new) } {
            return true;
        }
        retry -= 1;
        if retry == 0 {
            break;
        }
    }

    // SAFETY: the fallback implements upstream's exact locked decision and
    // intentionally retains the lock on the false edge.
    unsafe {
        lockref_spin_lock(lockref);
        let count = count_ptr(lockref);
        let value = count.read();
        if value <= 1 {
            return false;
        }
        count.write(value.wrapping_sub(1));
        lockref_spin_unlock(lockref);
    }
    true
}

/// Mark a lockref dead.
///
/// # Safety
///
/// Upstream ABI contract: `lockref` points at valid storage and the caller
/// holds the embedded spinlock.  Violating that contract invokes the same
/// architectural BUG trap as upstream.
#[export]
pub unsafe extern "C" fn lockref_mark_dead(lockref: *mut bindings::lockref) {
    // SAFETY: validity and lock ownership are the exported caller contract.
    unsafe {
        assert_spin_locked(lockref);
        count_ptr(lockref).write(LOCKREF_DEAD_VAL);
    }
}

/// Increment a lockref unless it is dead.
///
/// Return true when the increment succeeded.
///
/// # Safety
///
/// Upstream ABI contract: `lockref` points at valid initialized storage and
/// remains live for the duration of the call.
#[export]
pub unsafe extern "C" fn lockref_get_not_dead(lockref: *mut bindings::lockref) -> bool {
    // SAFETY: `lockref` is valid under the exported caller contract.
    let mut old = unsafe { read_once_lock_count(lockref) };
    let mut retry = CMPXCHG_RETRY_LIMIT;

    while arch_spin_value_unlocked(old) {
        let old_count = lockref_count(old);
        let new = lockref_with_count(old, old_count.wrapping_add(1));
        if old_count < 0 {
            return false;
        }
        // SAFETY: valid atomic lockref storage and local expected-value cell.
        if unsafe { try_cmpxchg64_relaxed(lockref, &mut old, new) } {
            return true;
        }
        retry -= 1;
        if retry == 0 {
            break;
        }
    }

    let mut retval = false;
    // SAFETY: the fallback is upstream's locked count update.
    unsafe {
        lockref_spin_lock(lockref);
        let count = count_ptr(lockref);
        let value = count.read();
        if value >= 0 {
            count.write(value.wrapping_add(1));
            retval = true;
        }
        lockref_spin_unlock(lockref);
    }
    retval
}

// Upstream plain export order: lockref_get, lockref_get_not_zero,
// lockref_put_return, lockref_put_or_lock, lockref_mark_dead,
// lockref_get_not_dead.  One assembly item preserves record order exactly.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_lockref_get:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad lockref_get",
    "__export_symbol_lockref_get_not_zero:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad lockref_get_not_zero",
    "__export_symbol_lockref_put_return:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad lockref_put_return",
    "__export_symbol_lockref_put_or_lock:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad lockref_put_or_lock",
    "__export_symbol_lockref_mark_dead:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad lockref_mark_dead",
    "__export_symbol_lockref_get_not_dead:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad lockref_get_not_dead",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_lockref_get:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long lockref_get",
    "__export_symbol_lockref_get_not_zero:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long lockref_get_not_zero",
    "__export_symbol_lockref_put_return:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long lockref_put_return",
    "__export_symbol_lockref_put_or_lock:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long lockref_put_or_lock",
    "__export_symbol_lockref_mark_dead:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long lockref_mark_dead",
    "__export_symbol_lockref_get_not_dead:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long lockref_get_not_dead",
    ".previous",
);

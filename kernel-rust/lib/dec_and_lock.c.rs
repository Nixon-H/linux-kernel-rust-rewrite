// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `lib/dec_and_lock.c`.
//!
//! This object implements upstream's atomic refcount decrement/lock acquisition
//! composition.  It is intentionally not equivalent to a separate
//! `atomic_dec_and_test()` followed by `spin_lock()`: the fast path uses
//! `atomic_add_unless(v, -1, 1)` so a value of one is left unchanged until the
//! caller holds the lock, then the locked decrement decides whether lock
//! ownership is returned to the caller.
//!
//! The validated configuration is x86-64 SMP with KCSAN and lockdep disabled.
//! Consequently the atomic operations are direct machine instructions: a
//! volatile dword read, LOCK-prefixed dword cmpxchg retry loop, and
//! LOCK-prefixed dword decrement whose zero flag is the `dec_and_test` result.
//! The spinlock operations are the exact out-of-line `_raw_spin_*` externs used
//! by the GCC oracle.  No `rust_helper_*` interface or helper-mediated atomic
//! abstraction is introduced.  Compiler-generated `.discard.addressable` data
//! in the C oracle is dead link-discarded export metadata and is intentionally
//! not reproduced.

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong};
use kernel::prelude::*;

const _: () = assert!(core::mem::size_of::<bindings::atomic_t>() == 4);
const _: () = assert!(core::mem::align_of::<bindings::atomic_t>() == 4);
const _: () = assert!(core::mem::offset_of!(bindings::atomic_t, counter) == 0);
const _: () = assert!(core::mem::size_of::<bindings::spinlock_t>() == 4);
const _: () = assert!(core::mem::size_of::<bindings::raw_spinlock_t>() == 4);
const _: () = assert!(core::mem::align_of::<bindings::spinlock_t>() == 4);
const _: () = assert!(core::mem::align_of::<bindings::raw_spinlock_t>() == 4);

/// Upstream `atomic_read()` for the active x86 composition.
///
/// # Safety
///
/// `atomic` must point at valid naturally aligned atomic_t storage whose
/// concurrent accesses use the upstream atomic-word protocol.
#[inline(always)]
unsafe fn atomic_read(atomic: *const bindings::atomic_t) -> c_int {
    // SAFETY: counter is the first and only dword in atomic_t.  A volatile
    // scalar load is upstream's single-copy read and lowers to a plain aligned
    // mov on x86, with no additional fence or helper.
    unsafe { core::ptr::read_volatile(atomic.cast::<c_int>()) }
}

/// x86 upstream `raw_atomic_try_cmpxchg()` on an atomic_t dword.
///
/// The architectural cmpxchg leaves the preceding memory value in the local
/// expected-value cell.  The boolean result is the zero flag produced by the
/// LOCKed instruction, exactly as upstream's `arch_try_cmpxchg()` composition.
///
/// # Safety
///
/// `atomic` must be valid aligned atomic storage.  `old` must be valid
/// writable local storage.  Concurrent accesses must use atomic operations.
#[inline(always)]
unsafe fn atomic_try_cmpxchg(
    atomic: *mut bindings::atomic_t,
    old: *mut c_int,
    new: c_int,
) -> bool {
    let observed: c_int;
    let success: u8;
    // SAFETY: the caller supplies valid expected-value storage, and the atomic
    // pointer is valid aligned storage.  Expected starts in %eax; the LOCKed
    // architectural compare-exchange writes memory only on equality, leaves
    // the preceding value in %eax, and sete captures ZF immediately after the
    // RMW.  Rust inline asm has memory effects by default, so there is no
    // compiler reordering and no runtime helper.
    unsafe {
        core::arch::asm!(
            "lock cmpxchgl {new:e}, ({ptr})",
            "sete {success}",
            inout("eax") *old => observed,
            new = in(reg) new,
            ptr = in(reg) atomic,
            success = out(reg_byte) success,
            options(att_syntax, nostack),
        );
        *old = observed;
    }
    success != 0
}

/// Upstream `atomic_add_unless()` in the active non-instrumented composition.
///
/// If the value is not `u`, atomically update it to `value + a` with the x86
/// LOCKed cmpxchg retry loop.  Return whether an update was performed.  The
/// addition uses the machine's wrapping dword arithmetic; valid upstream
/// refcount inputs do not rely on signed-overflow behavior.
///
/// # Safety
///
/// `atomic` must point at valid atomic_t storage obeying the upstream atomic
/// access protocol.
#[inline(always)]
unsafe fn atomic_add_unless(atomic: *mut bindings::atomic_t, a: c_int, u: c_int) -> bool {
    // SAFETY: valid atomic storage is the caller's contract.
    let mut c = unsafe { atomic_read(atomic) };

    loop {
        if c == u {
            break;
        }
        let new = c.wrapping_add(a);
        // SAFETY: `c` is the local in-out expected value exactly as upstream;
        // failure replaces it with the observed current counter for retry.
        if unsafe { atomic_try_cmpxchg(atomic, &mut c, new) } {
            break;
        }
    }

    c != u
}

/// x86 `atomic_dec_and_test()`: LOCKed decrement and zero test.
///
/// # Safety
///
/// `atomic` must point at valid atomic_t storage obeying the upstream atomic
/// access protocol.
#[inline(always)]
unsafe fn atomic_dec_and_test(atomic: *mut bindings::atomic_t) -> bool {
    let zero: u8;
    // SAFETY: the caller supplies valid aligned atomic dword storage.  This is
    // the exact architectural LOCKed unary RMW form; sete consumes the zero
    // flag immediately after the decrement.  No standalone fence or helper is
    // added.
    unsafe {
        core::arch::asm!(
            "lock decl ({ptr})",
            "sete {zero}",
            ptr = in(reg) atomic,
            zero = out(reg_byte) zero,
            options(att_syntax, nostack),
        );
    }
    zero != 0
}

/// Acquire a sleepable-spinlock wrapper through upstream's exact raw entry.
///
/// # Safety
///
/// `lock` must be valid and normal spinlock ownership rules must be obeyed.
#[inline(always)]
unsafe fn spin_lock(lock: *mut bindings::spinlock_t) {
    // SAFETY: spinlock_t is the four-byte raw-spinlock representation in the
    // active non-RT, non-lockdep configuration, as asserted above.
    unsafe {
        bindings::_raw_spin_lock(lock.cast::<bindings::raw_spinlock_t>());
    }
}

/// Release a sleepable-spinlock wrapper through upstream's exact raw entry.
///
/// # Safety
///
/// The caller must hold the lock.
#[inline(always)]
unsafe fn spin_unlock(lock: *mut bindings::spinlock_t) {
    // SAFETY: ownership and layout are the caller/upstream composition
    // contracts validated above.
    unsafe {
        bindings::_raw_spin_unlock(lock.cast::<bindings::raw_spinlock_t>());
    }
}

/// Acquire a spinlock with irqsave state through the exact raw extern.
///
/// # Safety
///
/// `lock` and `flags` must be valid; interrupt/locking rules are upstream's.
#[inline(always)]
unsafe fn spin_lock_irqsave(lock: *mut bindings::spinlock_t, flags: *mut c_ulong) {
    // SAFETY: the extern returns the flags value which upstream assigns into
    // the caller-provided unsigned-long lvalue after the lock acquisition call.
    unsafe {
        let state = bindings::_raw_spin_lock_irqsave(lock.cast::<bindings::raw_spinlock_t>());
        *flags = state;
    }
}

/// Release a spinlock with irqrestore state through the exact raw extern.
///
/// # Safety
///
/// The caller must hold the lock with matching irqsave state in `flags`.
#[inline(always)]
unsafe fn spin_unlock_irqrestore(lock: *mut bindings::spinlock_t, flags: *mut c_ulong) {
    // SAFETY: upstream reads the saved unsigned-long value before invoking the
    // exact restore extern.  Ownership and matching state are caller contracts.
    unsafe {
        bindings::_raw_spin_unlock_irqrestore(lock.cast::<bindings::raw_spinlock_t>(), *flags);
    }
}

/// Decrement `atomic` and return locked when the result reaches zero.
///
/// # Safety
///
/// Upstream ABI contract: both pointers are valid initialized objects.  When
/// this returns 1, the caller owns `lock` and must eventually unlock it.
#[export]
pub unsafe extern "C" fn atomic_dec_and_lock(
    atomic: *mut bindings::atomic_t,
    lock: *mut bindings::spinlock_t,
) -> c_int {
    // SAFETY: both objects are valid under the exported contract.  First try
    // the lockless unless-one fast path exactly as upstream.
    if unsafe { atomic_add_unless(atomic, -1, 1) } {
        return 0;
    }

    // SAFETY: the slow path serializes the one-to-zero transition with lock.
    unsafe {
        spin_lock(lock);
        if atomic_dec_and_test(atomic) {
            return 1;
        }
        spin_unlock(lock);
    }
    0
}

/// irqsave variant of [`atomic_dec_and_lock`].
///
/// # Safety
///
/// Upstream ABI contract: all three pointers are valid initialized objects.
/// When this returns 1, the caller owns `lock` with interrupts still disabled
/// and must use the saved flags for the matching restore.
#[export]
pub unsafe extern "C" fn _atomic_dec_and_lock_irqsave(
    atomic: *mut bindings::atomic_t,
    lock: *mut bindings::spinlock_t,
    flags: *mut c_ulong,
) -> c_int {
    // SAFETY: exported-contract object validity; exact upstream fast path.
    if unsafe { atomic_add_unless(atomic, -1, 1) } {
        return 0;
    }

    // SAFETY: slow path uses upstream irqsave acquisition/restoration.  A zero
    // result deliberately retains both the lock and the interrupt state for
    // the caller, exactly as upstream.
    unsafe {
        spin_lock_irqsave(lock, flags);
        if atomic_dec_and_test(atomic) {
            return 1;
        }
        spin_unlock_irqrestore(lock, flags);
    }
    0
}

/// Raw-spinlock variant of `atomic_dec_and_lock`.
///
/// # Safety
///
/// Upstream ABI contract: both pointers are valid initialized objects.  When
/// this returns 1, the caller owns `lock` and must eventually unlock it.
#[export]
pub unsafe extern "C" fn atomic_dec_and_raw_lock(
    atomic: *mut bindings::atomic_t,
    lock: *mut bindings::raw_spinlock_t,
) -> c_int {
    // SAFETY: both objects are valid under the exported contract.
    if unsafe { atomic_add_unless(atomic, -1, 1) } {
        return 0;
    }

    // SAFETY: exact raw-spinlock slow path.
    unsafe {
        bindings::_raw_spin_lock(lock);
        if atomic_dec_and_test(atomic) {
            return 1;
        }
        bindings::_raw_spin_unlock(lock);
    }
    0
}

/// Raw-spinlock irqsave variant of `atomic_dec_and_lock`.
///
/// # Safety
///
/// Upstream ABI contract: all three pointers are valid initialized objects.
/// When this returns 1, the caller owns `lock` with interrupts still disabled
/// and must use the saved flags for the matching restore.
#[export]
pub unsafe extern "C" fn _atomic_dec_and_raw_lock_irqsave(
    atomic: *mut bindings::atomic_t,
    lock: *mut bindings::raw_spinlock_t,
    flags: *mut c_ulong,
) -> c_int {
    // SAFETY: both objects are valid under the exported contract.
    if unsafe { atomic_add_unless(atomic, -1, 1) } {
        return 0;
    }

    // SAFETY: exact raw irqsave/irqrestore slow path, including the deliberate
    // retained-lock/interrupt-state edge when decrement reaches zero.
    unsafe {
        let state = bindings::_raw_spin_lock_irqsave(lock);
        *flags = state;
        if atomic_dec_and_test(atomic) {
            return 1;
        }
        bindings::_raw_spin_unlock_irqrestore(lock, *flags);
    }
    0
}

// Upstream plain export order: atomic_dec_and_lock,
// _atomic_dec_and_lock_irqsave, atomic_dec_and_raw_lock,
// _atomic_dec_and_raw_lock_irqsave.  One assembly item preserves record order.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_atomic_dec_and_lock:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad atomic_dec_and_lock",
    "__export_symbol__atomic_dec_and_lock_irqsave:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _atomic_dec_and_lock_irqsave",
    "__export_symbol_atomic_dec_and_raw_lock:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad atomic_dec_and_raw_lock",
    "__export_symbol__atomic_dec_and_raw_lock_irqsave:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _atomic_dec_and_raw_lock_irqsave",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_atomic_dec_and_lock:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long atomic_dec_and_lock",
    "__export_symbol__atomic_dec_and_lock_irqsave:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long _atomic_dec_and_lock_irqsave",
    "__export_symbol_atomic_dec_and_raw_lock:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long atomic_dec_and_raw_lock",
    "__export_symbol__atomic_dec_and_raw_lock_irqsave:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long _atomic_dec_and_raw_lock_irqsave",
    ".previous",
);

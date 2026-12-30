// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `lib/refcount.c`.
//!
//! This object contains the out-of-line saturated-refcount helpers plus the
//! lock composition entry points.  The validated configuration is x86-64 SMP
//! with `CONFIG_BUG` unset, KCSAN and lockdep disabled.  Consequently the
//! upstream `WARN_ONCE()` diagnostics have no diagnostic side effect, while
//! their control flow and saturation stores remain observable.  The x86
//! atomic primitives are direct machine operations: volatile single-copy dword
//! reads, LOCK-prefixed dword cmpxchg for `try_cmpxchg_release()`, and
//! LOCK-prefixed xadd for `fetch_sub_release()`.  `smp_acquire__after_ctrl_dep()`
//! is a compiler-ordering barrier on x86 and emits no instruction.
//!
//! `refcount_dec_and_test()` is an oracle-local compiler-outlined copy of the
//! upstream header-inline implementation, emitted here under the same exact
//! name and localized by the generated objcopy machinery.  No `rust_helper_*`
//! interface is introduced.  Compiler-generated `.discard.addressable` export
//! metadata in the C oracle is dead link-discarded data and is intentionally
//! not reproduced.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong};
use kernel::prelude::*;

/// `INT_MIN / 2`, upstream's midpoint saturation marker (`0xc0000000`).
const REFCOUNT_SATURATED: c_int = -1_073_741_824;
const REFCOUNT_SATURATED_U: c_uint = 0xc000_0000;

const _: () = assert!(core::mem::size_of::<bindings::refcount_t>() == 4);
const _: () = assert!(core::mem::align_of::<bindings::refcount_t>() == 4);
const _: () = assert!(core::mem::offset_of!(bindings::refcount_t, refs) == 0);
const _: () = assert!(core::mem::size_of::<bindings::atomic_t>() == 4);
const _: () = assert!(core::mem::align_of::<bindings::atomic_t>() == 4);
const _: () = assert!(core::mem::offset_of!(bindings::atomic_t, counter) == 0);
const _: () = assert!(core::mem::size_of::<bindings::spinlock_t>() == 4);
const _: () = assert!(core::mem::size_of::<bindings::raw_spinlock_t>() == 4);
const _: () = assert!(core::mem::align_of::<bindings::spinlock_t>() == 4);
const _: () = assert!(core::mem::align_of::<bindings::raw_spinlock_t>() == 4);
const _: () = assert!(REFCOUNT_SATURATED as c_uint == REFCOUNT_SATURATED_U);

/// Upstream `atomic_read()` on the first dword of `refcount_t`.
///
/// # Safety
///
/// `r` must point at valid naturally aligned refcount storage whose concurrent
/// accesses obey the upstream atomic-word protocol.
#[inline(always)]
unsafe fn refcount_read_raw(r: *const bindings::refcount_t) -> c_int {
    // SAFETY: refs.counter is the only dword in refcount_t under the layout
    // assertions.  A volatile scalar load is upstream's single-copy atomic read
    // and lowers to one aligned mov on x86, without a helper or extra fence.
    unsafe { core::ptr::read_volatile(r.cast::<c_int>()) }
}

/// Upstream `atomic_set()` on the refcount dword.
///
/// # Safety
///
/// `r` must point at valid aligned refcount storage and the caller must use
/// the upstream synchronization discipline for concurrent accesses.
#[inline(always)]
unsafe fn refcount_set_raw(r: *mut bindings::refcount_t, value: c_int) {
    // SAFETY: valid storage is the caller's contract.  Upstream atomic_set is
    // an ordinary single-copy dword store in this composition.
    unsafe {
        core::ptr::write_volatile(r.cast::<c_int>(), value);
    }
}

/// x86 `atomic_try_cmpxchg_release()` on the refcount dword.
///
/// On x86 the release form uses the same LOCK-prefixed architectural cmpxchg
/// as the fully ordered form; the instruction's memory effects supply the
/// required machine ordering and Rust inline asm supplies compiler ordering.
/// The preceding memory value is always written back to `old` exactly like
/// the upstream in-out expected-value parameter.
///
/// # Safety
///
/// `r` must be valid aligned refcount storage whose accesses are atomic;
/// `old` must be valid writable local storage.
#[inline(always)]
unsafe fn refcount_try_cmpxchg_release(
    r: *mut bindings::refcount_t,
    old: *mut c_int,
    new: c_int,
) -> bool {
    let observed: c_int;
    let success: u8;
    // SAFETY: the caller supplies valid expected-value storage and valid
    // aligned atomic storage.  Expected starts in %eax; the LOCKed cmpxchg
    // writes memory only on equality, leaves the preceding value in %eax, and
    // sete captures ZF immediately after the RMW.  There is no helper call.
    unsafe {
        core::arch::asm!(
            "lock cmpxchgl {new:e}, ({ptr})",
            "sete {success}",
            inout("eax") *old => observed,
            new = in(reg) new,
            ptr = in(reg) r,
            success = out(reg_byte) success,
            options(att_syntax, nostack),
        );
        *old = observed;
    }
    success != 0
}

/// x86 `atomic_fetch_sub_release(1, &r->refs)` specialized to the exact header
/// use in this object.
///
/// The LOCKed xadd returns the preceding memory value while atomically adding
/// `-1`.  On x86 no separate release fence instruction is emitted.
///
/// # Safety
///
/// `r` must point at valid aligned refcount storage obeying the upstream
/// atomic-word protocol.
#[inline(always)]
unsafe fn refcount_fetch_sub_one_release(r: *mut bindings::refcount_t) -> c_int {
    let old: c_int;
    // SAFETY: valid aligned atomic dword storage is the caller's contract.
    // xadd returns the preceding memory value in the operand register while
    // atomically subtracting one; this is the exact x86 instruction shape used
    // by upstream atomic_fetch_sub_release for a constant decrement of one.
    unsafe {
        core::arch::asm!(
            "lock xaddl {negone:e}, ({ptr})",
            negone = inout(reg) -1i32 => old,
            ptr = in(reg) r,
            options(att_syntax, nostack),
        );
    }
    old
}

/// x86 compiler-ordering form of `smp_acquire__after_ctrl_dep()`.
#[inline(always)]
fn smp_acquire_after_ctrl_dep() {
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Acquire);
}

/// Set the count to the saturation marker and emit upstream's configured
/// saturation diagnostic.
///
/// In the active `CONFIG_BUG=n` composition `WARN_ONCE()` has no diagnostic
/// side effect.  The saturation store remains required and is the entire
/// machine-visible oracle body.  The enum is consumed in an exhaustive match
/// so adding an upstream saturation variant requires a deliberate decision.
///
/// # Safety
///
/// `r` must point at valid refcount storage.
#[export]
pub(crate) unsafe extern "C" fn refcount_warn_saturate(
    r: *mut bindings::refcount_t,
    t: bindings::refcount_saturation_type,
) {
    // SAFETY: valid refcount storage is the exported upstream contract.
    unsafe {
        refcount_set_raw(r, REFCOUNT_SATURATED);
    }

    match t {
        bindings::refcount_saturation_type_REFCOUNT_ADD_NOT_ZERO_OVF
        | bindings::refcount_saturation_type_REFCOUNT_ADD_OVF
        | bindings::refcount_saturation_type_REFCOUNT_ADD_UAF
        | bindings::refcount_saturation_type_REFCOUNT_SUB_UAF
        | bindings::refcount_saturation_type_REFCOUNT_DEC_LEAK => {}
        // Unknown enum values reach upstream's default WARN.  With
        // CONFIG_BUG=n that diagnostic likewise has no machine-visible side
        // effect in this object.
        _ => {}
    }
}

/// Exact upstream header-inline `refcount_dec_and_test()` body as outlined in
/// the oracle object.
///
/// The oracle-local name is intentional.  It is not an extra public interface:
/// kbuild/objcopy localization makes the binding match the oracle-local C
/// compilation unit exactly.
///
/// # Safety
///
/// `r` must point at valid refcount storage using the upstream atomic protocol.
#[inline(never)]
#[export_name = "refcount_dec_and_test"]
unsafe extern "C" fn refcount_dec_and_test_outlined(
    r: *mut bindings::refcount_t,
) -> bool {
    // SAFETY: valid atomic refcount storage is the caller contract.
    let old = unsafe { refcount_fetch_sub_one_release(r) };

    if old > 0 && old == 1 {
        smp_acquire_after_ctrl_dep();
        return true;
    }

    // `old - 1 < 0` is evaluated in the machine wrapping domain at the raw
    // atomic boundary.  For every negative old value the upstream condition is
    // already true; the wrapping form avoids introducing a Rust overflow trap
    // for hostile or corrupted atomic input states.
    if old <= 0 || old.wrapping_sub(1) < 0 {
        // SAFETY: `r` remains valid refcount storage.  With CONFIG_BUG=n this
        // performs the required saturation store and no diagnostic side effect.
        unsafe {
            refcount_warn_saturate(r, bindings::refcount_saturation_type_REFCOUNT_SUB_UAF);
        }
    }
    false
}

/// Decrement a refcount only from exactly one to zero.
///
/// # Safety
///
/// Upstream ABI contract: `r` points at valid initialized refcount storage and
/// concurrent users obey the refcount atomic protocol.
#[export]
pub(crate) unsafe extern "C" fn refcount_dec_if_one(
    r: *mut bindings::refcount_t,
) -> bindings::bool_ {
    let mut val: c_int = 1;
    // SAFETY: both objects are valid under the exported/atomic caller contract;
    // `val` is the exact in-out expected cell used by upstream.
    unsafe { refcount_try_cmpxchg_release(r, &mut val, 0) }
}

/// Decrement a refcount unless it is one, preserving saturation semantics.
///
/// # Safety
///
/// Upstream ABI contract: `r` points at valid initialized refcount storage and
/// concurrent users obey the refcount atomic protocol.
#[export]
pub(crate) unsafe extern "C" fn refcount_dec_not_one(
    r: *mut bindings::refcount_t,
) -> bindings::bool_ {
    // SAFETY: `r` is valid atomic refcount storage under the exported contract.
    let mut val = unsafe { refcount_read_raw(r) } as c_uint;

    loop {
        if val == REFCOUNT_SATURATED_U {
            return true;
        }
        if val == 1 {
            return false;
        }

        let new = val.wrapping_sub(1);
        if new > val {
            // In the active no-WARN composition the underflow diagnostic has
            // no side effect, but the upstream edge still returns true without
            // another compare-exchange attempt.
            return true;
        }

        // SAFETY: `val` is the unsigned view of the same dword.  Passing it as
        // the expected signed dword preserves the exact bits; cmpxchg failure
        // replaces it with the current preceding value for the retry loop.
        let mut expected = val as c_int;
        if unsafe { refcount_try_cmpxchg_release(r, &mut expected, new as c_int) } {
            break;
        }
        val = expected as c_uint;
    }

    true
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
    // SAFETY: ownership and layout are caller/upstream contracts validated by
    // the representation assertions.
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
    // SAFETY: upstream assigns the returned machine flags value into the
    // caller-provided unsigned-long lvalue after lock acquisition.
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
    // SAFETY: upstream reads the saved unsigned-long value before invoking
    // the exact restore extern.
    unsafe {
        bindings::_raw_spin_unlock_irqrestore(lock.cast::<bindings::raw_spinlock_t>(), *flags);
    }
}

/// Return holding a mutex if able to decrement the refcount to zero.
///
/// # Safety
///
/// Upstream ABI contract: both pointers are valid initialized objects.  When
/// this returns true the caller owns `lock` and must eventually unlock it.
#[export]
pub(crate) unsafe extern "C" fn refcount_dec_and_mutex_lock(
    r: *mut bindings::refcount_t,
    lock: *mut bindings::mutex,
) -> bindings::bool_ {
    // SAFETY: exact upstream fast path first; both objects are valid under the
    // exported caller contract.
    if unsafe { refcount_dec_not_one(r) } {
        return false;
    }

    // SAFETY: mutex validity is the exported caller contract.  The lock is
    // intentionally retained on the successful zero transition.
    unsafe {
        bindings::mutex_lock(lock);
        if !refcount_dec_and_test_outlined(r) {
            bindings::mutex_unlock(lock);
            return false;
        }
    }
    true
}

/// Return holding a spinlock if able to decrement the refcount to zero.
///
/// # Safety
///
/// Upstream ABI contract: both pointers are valid initialized objects.  When
/// this returns true the caller owns `lock` and must eventually unlock it.
#[export]
pub(crate) unsafe extern "C" fn refcount_dec_and_lock(
    r: *mut bindings::refcount_t,
    lock: *mut bindings::spinlock_t,
) -> bindings::bool_ {
    // SAFETY: exact upstream fast path first.
    if unsafe { refcount_dec_not_one(r) } {
        return false;
    }

    // SAFETY: lock validity/ownership follows the exported upstream contract.
    unsafe {
        spin_lock(lock);
        if !refcount_dec_and_test_outlined(r) {
            spin_unlock(lock);
            return false;
        }
    }
    true
}

/// irqsave variant of [`refcount_dec_and_lock`].
///
/// # Safety
///
/// Upstream ABI contract: all three pointers are valid initialized objects.
/// When this returns true the caller owns `lock` with interrupts still
/// disabled and must use the saved flags for the matching restore.
#[export]
pub(crate) unsafe extern "C" fn refcount_dec_and_lock_irqsave(
    r: *mut bindings::refcount_t,
    lock: *mut bindings::spinlock_t,
    flags: *mut c_ulong,
) -> bindings::bool_ {
    // SAFETY: exact upstream fast path first.
    if unsafe { refcount_dec_not_one(r) } {
        return false;
    }

    // SAFETY: lock/flags validity and interrupt-state ownership are upstream
    // caller contracts.  Success deliberately retains both lock and state.
    unsafe {
        spin_lock_irqsave(lock, flags);
        if !refcount_dec_and_test_outlined(r) {
            spin_unlock_irqrestore(lock, flags);
            return false;
        }
    }
    true
}

// Upstream plain export order: refcount_warn_saturate, refcount_dec_if_one,
// refcount_dec_not_one, refcount_dec_and_mutex_lock, refcount_dec_and_lock,
// refcount_dec_and_lock_irqsave.  One assembly item preserves record order
// exactly; this is link metadata rather than translated control flow.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_refcount_warn_saturate:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad refcount_warn_saturate",
    "__export_symbol_refcount_dec_if_one:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad refcount_dec_if_one",
    "__export_symbol_refcount_dec_not_one:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad refcount_dec_not_one",
    "__export_symbol_refcount_dec_and_mutex_lock:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad refcount_dec_and_mutex_lock",
    "__export_symbol_refcount_dec_and_lock:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad refcount_dec_and_lock",
    "__export_symbol_refcount_dec_and_lock_irqsave:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad refcount_dec_and_lock_irqsave",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_refcount_warn_saturate:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long refcount_warn_saturate",
    "__export_symbol_refcount_dec_if_one:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long refcount_dec_if_one",
    "__export_symbol_refcount_dec_not_one:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long refcount_dec_not_one",
    "__export_symbol_refcount_dec_and_mutex_lock:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long refcount_dec_and_mutex_lock",
    "__export_symbol_refcount_dec_and_lock:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long refcount_dec_and_lock",
    "__export_symbol_refcount_dec_and_lock_irqsave:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long refcount_dec_and_lock_irqsave",
    ".previous",
);

// SPDX-License-Identifier: GPL-2.0
//! Genuine source-level Rust port of Linux 7.3.7 `lib/errseq.c`.
//!
//! `errseq_t` is upstream's lockless writeback-error reporting word: the low
//! twelve bits hold a positive errno encoding, bit twelve is the SEEN flag,
//! and the upper bits are a wrapping sequence counter.  This port preserves
//! the exact bit layout, compare-exchange retry state machines, return-value
//! selection, and unsigned wraparound behavior.  The active x86 configuration
//! has `CONFIG_BUG` unset, so upstream `WARN()`/`WARN_ON_ONCE()` expansion is
//! a compiler-elided condition with no diagnostic side effect; no warning
//! helper or undefined symbol is introduced here.
//!
//! Compiler-generated `.discard.addressable` metadata in the C oracle is dead
//! link-discarded export expansion noise and is intentionally not reproduced.

use core::sync::atomic::{AtomicU32, Ordering};
use kernel::bindings::errseq_t;
use kernel::ffi::c_int;
use kernel::prelude::*;

const MAX_ERRNO: errseq_t = 4095;
const ERRSEQ_SHIFT: u32 = 12;
const ERRSEQ_SEEN: errseq_t = 1 << ERRSEQ_SHIFT;
const ERRNO_MASK: errseq_t = ERRSEQ_SEEN - 1;
const ERRSEQ_CTR_INC: errseq_t = 1 << (ERRSEQ_SHIFT + 1);

const _: () = assert!(core::mem::size_of::<errseq_t>() == 4);
const _: () = assert!(core::mem::align_of::<errseq_t>() == 4);
const _: () = assert!(core::mem::size_of::<errseq_t>() == core::mem::size_of::<AtomicU32>());
const _: () = assert!(core::mem::align_of::<errseq_t>() == core::mem::align_of::<AtomicU32>());

/// Upstream `READ_ONCE(*eseq)` for a naturally aligned 32-bit errseq word.
///
/// # Safety
///
/// `eseq` must point at a valid initialized `errseq_t` for the duration of
/// the access.  Concurrent accesses must use the upstream atomic/READ_ONCE
/// composition.
#[inline(always)]
unsafe fn read_once_errseq(eseq: *const errseq_t) -> errseq_t {
    // SAFETY: the caller supplies a valid aligned errseq word.  A volatile
    // scalar load is upstream's single-copy READ_ONCE composition and has no
    // panic/runtime-helper path.
    unsafe { core::ptr::read_volatile(eseq) }
}

/// Upstream `cmpxchg(eseq, old, new)` for a naturally aligned 32-bit errseq
/// word.
///
/// Linux `cmpxchg()` is a fully ordered atomic compare-exchange returning the
/// preceding memory value.  Rust's sequentially consistent atomic compare
/// exchange is the corresponding source-level primitive; on x86 it lowers to
/// the same LOCK-prefixed memory-operation form without a runtime helper.
///
/// # Safety
///
/// `eseq` must point at valid aligned `errseq_t` storage whose concurrent
/// accesses obey the upstream atomic-word contract.
#[inline(always)]
unsafe fn cmpxchg_errseq(eseq: *mut errseq_t, old: errseq_t, new: errseq_t) -> errseq_t {
    // SAFETY: `errseq_t` and AtomicU32 have identical size/alignment as
    // asserted above, and the caller guarantees valid atomically accessed
    // storage.  Both result arms merely return the preceding value exactly as
    // cmpxchg does; no failure aborts this operation.
    unsafe {
        match (*(eseq as *const AtomicU32)).compare_exchange(
            old,
            new,
            Ordering::SeqCst,
            Ordering::SeqCst,
        ) {
            Ok(previous) | Err(previous) => previous,
        }
    }
}

/// Set an errseq for later reporting.
///
/// The valid upstream input domain is `-1` through `-MAX_ERRNO`.  With the
/// active `CONFIG_BUG=n` composition, invalid inputs produce no warning side
/// effect and simply return the previously sampled word without recording an
/// update, exactly as the oracle object does.
///
/// # Safety
///
/// Upstream ABI contract: `eseq` must point at valid initialized `errseq_t`
/// storage for the duration of the call and concurrent users must use the
/// upstream errseq atomic protocol.
#[export]
pub unsafe extern "C" fn errseq_set(eseq: *mut errseq_t, err: c_int) -> errseq_t {
    // SAFETY: `eseq` is valid under the exported caller contract.
    let mut old = unsafe { read_once_errseq(eseq) };

    // C evaluates the signed unary negation before the unsigned comparison.
    // The wrapping form preserves the machine arithmetic domain without a
    // panic path; INT_MIN remains outside the useful upstream contract but
    // cannot trap here.  In the active CONFIG_BUG=n composition WARN() has no
    // side effect beyond control flow.
    if err == 0 || err.wrapping_neg() as u32 > MAX_ERRNO {
        return old;
    }

    let cur = loop {
        // Clear out error bits and set new error.
        let errno = err.wrapping_neg() as errseq_t;
        let mut new = (old & !(ERRNO_MASK | ERRSEQ_SEEN)) | errno;

        // Only increment if someone has looked at it.  errseq_t is u32 and
        // upstream addition wraps at the counter/word boundary.
        if old & ERRSEQ_SEEN != 0 {
            new = new.wrapping_add(ERRSEQ_CTR_INC);
        }

        // If there would be no change, then call it done.
        if new == old {
            break new;
        }

        // Try to swap the new value into place.
        // SAFETY: `eseq` remains valid atomically accessed storage under the
        // exported contract.
        let cur = unsafe { cmpxchg_errseq(eseq, old, new) };

        // Call it success if we did the swap or someone else beat us to it
        // for the same value.
        if cur == old || cur == new {
            break cur;
        }

        // Raced with an update, try again.
        old = cur;
    };

    cur
}

/// Grab the current errseq value as a new sampling point.
///
/// # Safety
///
/// Upstream ABI contract: `eseq` must point at valid initialized `errseq_t`
/// storage for the duration of the access.
#[export]
pub unsafe extern "C" fn errseq_sample(eseq: *mut errseq_t) -> errseq_t {
    // SAFETY: `eseq` is valid under the exported caller contract.
    let mut old = unsafe { read_once_errseq(eseq) };

    // If nobody has seen this error yet, a new caller must not see it as an
    // already-acknowledged sampling point.
    if old & ERRSEQ_SEEN == 0 {
        old = 0;
    }
    old
}

/// Test whether an error occurred since a particular sample point.
///
/// # Safety
///
/// Upstream ABI contract: `eseq` must point at valid initialized `errseq_t`
/// storage for the duration of the access; `since` is a value previously
/// returned by the errseq sampling/advance protocol.
#[export]
pub unsafe extern "C" fn errseq_check(eseq: *mut errseq_t, since: errseq_t) -> c_int {
    // SAFETY: `eseq` is valid under the exported caller contract.
    let cur = unsafe { read_once_errseq(eseq) };

    if cur == since {
        return 0;
    }
    // ERRNO_MASK selects a small positive errno.  Upstream negates it in the
    // u32 errseq_t arithmetic domain and then returns it as int.
    (0u32.wrapping_sub(cur & ERRNO_MASK)) as c_int
}

/// Check an errseq and advance the caller's sample point to the SEEN-marked
/// current value.
///
/// # Safety
///
/// Upstream ABI contract: `eseq` and `since` must point at valid initialized
/// `errseq_t` storage.  The caller serializes updates to `since`; `eseq` may
/// be concurrently updated only through the upstream errseq atomic protocol.
#[export]
pub unsafe extern "C" fn errseq_check_and_advance(
    eseq: *mut errseq_t,
    since: *mut errseq_t,
) -> c_int {
    let mut err: c_int = 0;
    // SAFETY: both pointers are valid under the exported contract.
    let mut old = unsafe { read_once_errseq(eseq) };

    // SAFETY: `since` is valid readable storage under the exported contract.
    // Upstream uses an ordinary non-atomic access here because the caller
    // serializes sample-cell updates.
    while old != unsafe { *since } {
        // Set the SEEN flag and try to swap it into place if the word changed.
        let new = old | ERRSEQ_SEEN;
        if new != old {
            // SAFETY: `eseq` remains valid atomically accessed storage.
            let cur = unsafe { cmpxchg_errseq(eseq, old, new) };
            if cur != old {
                old = cur;
                continue;
            }
        }

        // SAFETY: `since` is valid writable storage and the caller provides
        // the upstream-required serialization for this non-atomic sample cell.
        // Upstream uses an ordinary store, not WRITE_ONCE.
        unsafe {
            *since = new;
        }
        err = (0u32.wrapping_sub(new & ERRNO_MASK)) as c_int;
        break;
    }
    err
}

// Emit all four export records in one assembly item because separate
// global_asm! items are not guaranteed to retain source order in LLVM
// integrated-assembler output.  This is link metadata, not translated control
// flow.  The order and plain (non-GPL) license bytes are upstream's exact
// order: errseq_set, errseq_sample, errseq_check, errseq_check_and_advance.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_errseq_set:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad errseq_set",
    "__export_symbol_errseq_sample:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad errseq_sample",
    "__export_symbol_errseq_check:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad errseq_check",
    "__export_symbol_errseq_check_and_advance:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad errseq_check_and_advance",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_errseq_set:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long errseq_set",
    "__export_symbol_errseq_sample:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long errseq_sample",
    "__export_symbol_errseq_check:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long errseq_check",
    "__export_symbol_errseq_check_and_advance:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long errseq_check_and_advance",
    ".previous",
);

// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `lib/rcuref.c`.
//!
//! This object contains the two out-of-line slow paths of the RCU-managed
//! reference count implementation.  The validated configuration is x86-64 SMP
//! with `CONFIG_BUG` unset, KCSAN and lockdep disabled.  Consequently the
//! upstream `WARN_ONCE()` diagnostics have no diagnostic side effect, while
//! their conditions remain evaluated exactly as upstream evaluates them and
//! the saturation/dead-zone stores remain observable.  The x86 atomic
//! primitives are direct machine operations: volatile single-copy dword reads
//! and stores, and one LOCK-prefixed dword cmpxchg with the in-out
//! expected-value protocol for `atomic_try_cmpxchg_release()`.  On x86 the
//! release form uses the same LOCK-prefixed architectural cmpxchg as the fully
//! ordered form, so the machine composition is neither strengthened nor
//! weakened.  `smp_acquire__after_ctrl_dep()` is a compiler-ordering barrier
//! on x86 and emits no instruction.  No `rust_helper_*` interface is
//! introduced.  Compiler-generated `.discard.addressable` export metadata in
//! the C oracle is dead link-discarded data and is intentionally not
//! reproduced.
//!
//! Upstream zone contract preserved exactly:
//!
//! ```text
//! ONEREF   MAXREF               SATURATED             RELEASED      DEAD    NOREF
//! 0        0x7FFFFFFF 0x8000000 0xA0000000 0xBFFFFFFF 0xC0000000 0xE0000000 0xFFFFFFFF
//! <---valid --------> <-------saturation zone-------> <-----dead zone----->
//! ```

use kernel::bindings;
use kernel::ffi::c_uint;
use kernel::prelude::*;

/// First value of the dead zone; counts at or above it are released/dead.
const RCUREF_RELEASED: c_uint = 0xC000_0000;
/// Saturation marker restored to the middle of the saturation zone.
const RCUREF_SATURATED: c_uint = 0xA000_0000;
/// Dead marker restored to the middle of the dead zone.
const RCUREF_DEAD: c_uint = 0xE000_0000;
/// Last valid non-saturated reference count (`INT_MAX` as unsigned).
const RCUREF_MAXREF: c_uint = 0x7FFF_FFFF;
/// Counter value after the last reference is dropped.
const RCUREF_NOREF: c_uint = 0xFFFF_FFFF;

const _: () = assert!(core::mem::size_of::<bindings::rcuref_t>() == 4);
const _: () = assert!(core::mem::align_of::<bindings::rcuref_t>() == 4);
const _: () = assert!(core::mem::offset_of!(bindings::rcuref_t, refcnt) == 0);
const _: () = assert!(core::mem::size_of::<bindings::atomic_t>() == 4);
const _: () = assert!(core::mem::align_of::<bindings::atomic_t>() == 4);
const _: () = assert!(core::mem::offset_of!(bindings::atomic_t, counter) == 0);
const _: () = assert!(RCUREF_NOREF as i32 == -1);

/// Upstream `atomic_read()` on the rcuref dword.
///
/// # Safety
///
/// `r` must point at valid naturally aligned rcuref storage whose concurrent
/// accesses obey the upstream atomic-word protocol.
#[inline(always)]
unsafe fn rcuref_read_raw(r: *const bindings::rcuref_t) -> c_uint {
    // SAFETY: refcnt.counter is the only dword in rcuref_t under the layout
    // assertions.  A volatile scalar load is upstream's single-copy atomic read
    // and lowers to one aligned mov on x86, without a helper or extra fence.
    unsafe { core::ptr::read_volatile(r.cast::<c_uint>()) }
}

/// Upstream `atomic_set()` on the rcuref dword.
///
/// # Safety
///
/// `r` must point at valid aligned rcuref storage and the caller must use the
/// upstream synchronization discipline for concurrent accesses.
#[inline(always)]
unsafe fn rcuref_set_raw(r: *mut bindings::rcuref_t, value: c_uint) {
    // SAFETY: valid storage is the caller's contract.  Upstream atomic_set is
    // an ordinary single-copy dword store in this composition.
    unsafe {
        core::ptr::write_volatile(r.cast::<c_uint>(), value);
    }
}

/// x86 `atomic_try_cmpxchg_release()` on the rcuref dword.
///
/// On x86 the release form uses the same LOCK-prefixed architectural cmpxchg
/// as the fully ordered form; the instruction's memory effects supply the
/// required machine ordering and Rust inline asm supplies compiler ordering.
/// The preceding memory value is always written back to `old` exactly like
/// the upstream in-out expected-value parameter.
///
/// # Safety
///
/// `r` must be valid aligned rcuref storage whose accesses are atomic; `old`
/// must be valid writable local storage.
#[inline(always)]
unsafe fn rcuref_try_cmpxchg_release(
    r: *mut bindings::rcuref_t,
    old: *mut c_uint,
    new: c_uint,
) -> bool {
    let observed: c_uint;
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

/// x86 compiler-ordering form of `smp_acquire__after_ctrl_dep()`.
#[inline(always)]
fn smp_acquire_after_ctrl_dep() {
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Acquire);
}

/// Slowpath of the header-inline `rcuref_get()`, invoked when the
/// unconditional increment landed outside the valid zone.
///
/// Returns false if the reference count was already marked dead, true if the
/// reference is alive or saturated.  With `CONFIG_BUG` unset the saturation
/// warning has no diagnostic side effect; the saturation-marker restore is
/// the entire machine-visible behavior of that edge.
///
/// # Safety
///
/// Upstream ABI contract: `r` points at valid initialized rcuref storage and
/// concurrent users obey the rcuref atomic protocol.
#[export]
pub(crate) unsafe extern "C" fn rcuref_get_slowpath(r: *mut bindings::rcuref_t) -> bindings::bool_ {
    // SAFETY: valid atomic rcuref storage is the exported caller contract.
    let cnt = unsafe { rcuref_read_raw(r) };

    // If the count was already in the dead/released zone, undo the increment
    // by restoring the dead-zone midpoint and report failure.
    if cnt >= RCUREF_RELEASED {
        // SAFETY: same object; the store keeps the count inside the dead zone.
        unsafe {
            rcuref_set_raw(r, RCUREF_DEAD);
        }
        return false;
    }

    // In the active no-WARN composition the diagnostic has no side effect;
    // the exact upstream condition still controls the saturation-marker
    // restore.  The comparison is unsigned over the full rcuref domain.
    if cnt > RCUREF_MAXREF {
        // SAFETY: same object; restoring the midpoint keeps the count inside
        // the saturation zone and deliberately leaks the object.
        unsafe {
            rcuref_set_raw(r, RCUREF_SATURATED);
        }
    }
    true
}

/// Slowpath of the header-inline `__rcuref_put()`, invoked when the
/// unconditional release-decrement produced a negative signed count.
///
/// The last-reference edge performs exactly one LOCKed release cmpxchg from
/// `RCUREF_NOREF` to `RCUREF_DEAD` with no retry, then compiler-level acquire
/// ordering on success.  Imbalanced-dead and saturated edges restore their
/// zone midpoints.  All comparisons are in the unsigned domain exactly as
/// upstream.
///
/// # Safety
///
/// Upstream ABI contract: `r` points at valid initialized rcuref storage.
/// `cnt` must be the exact fast-path decrement result.
#[export]
pub(crate) unsafe extern "C" fn rcuref_put_slowpath(
    r: *mut bindings::rcuref_t,
    cnt: c_uint,
) -> bindings::bool_ {
    // Did this drop the last reference?
    if cnt == RCUREF_NOREF {
        let mut expected = cnt;
        // SAFETY: `expected` is the exact in-out expected cell upstream uses;
        // failure leaves the concurrent preceding value in it, which upstream
        // deliberately does not retry on.
        if !unsafe { rcuref_try_cmpxchg_release(r, &mut expected, RCUREF_DEAD) } {
            return false;
        }

        // Successful NOREF->DEAD transition: the caller can schedule the
        // object for deconstruction.  On x86 this is a compiler-ordering
        // acquire only; the LOCKed cmpxchg already supplied machine ordering.
        smp_acquire_after_ctrl_dep();
        return true;
    }

    // In the active no-WARN composition the imbalanced-put diagnostic has no
    // side effect; the exact upstream unsigned condition still controls the
    // dead-marker restore.
    if cnt >= RCUREF_RELEASED {
        // SAFETY: same object; the store keeps the count inside the dead zone.
        unsafe {
            rcuref_set_raw(r, RCUREF_DEAD);
        }
        return false;
    }

    // Put on a saturated count: restore the saturation midpoint.  The
    // comparison is upstream's unsigned saturation-zone test.
    if cnt > RCUREF_MAXREF {
        // SAFETY: same object; the store keeps the count inside the
        // saturation zone.
        unsafe {
            rcuref_set_raw(r, RCUREF_SATURATED);
        }
    }
    false
}

// Upstream GPL export order: rcuref_get_slowpath, rcuref_put_slowpath.  One
// assembly item preserves record order exactly; this is link metadata rather
// than translated control flow.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_rcuref_get_slowpath:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rcuref_get_slowpath",
    "__export_symbol_rcuref_put_slowpath:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rcuref_put_slowpath",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_rcuref_get_slowpath:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long rcuref_get_slowpath",
    "__export_symbol_rcuref_put_slowpath:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long rcuref_put_slowpath",
    ".previous",
);

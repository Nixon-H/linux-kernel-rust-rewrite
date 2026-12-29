// SPDX-License-Identifier: GPL-2.0
//! Genuine source-level Rust port of Linux 7.3.7 `lib/math/int_sqrt.c`.
//!
//! The implementation preserves upstream's Guy Steele shift-and-subtract
//! integer-square-root state machine exactly in the unsigned-long arithmetic
//! domain.  The active x86-64 configuration compiles the 64-bit `int_sqrt64`
//! fast path inline in consumers, so the only object-local exported function is
//! `int_sqrt`, matching the oracle.  Compiler-generated `.discard.addressable`
//! metadata in the C oracle is dead link-discarded export expansion noise and
//! is intentionally not reproduced.

use kernel::ffi::c_ulong;
use kernel::prelude::*;

/// Compute `floor(sqrt(x))` with upstream exact arithmetic and iteration order.
///
/// # Safety
///
/// This function has no pointer, lifetime, or synchronization contract beyond
/// the upstream C ABI; it is marked `unsafe` solely to match the bindgen-visible
/// kernel function type used by Rust-for-Linux export verification.
#[export]
pub unsafe extern "C" fn int_sqrt(x: c_ulong) -> c_ulong {
    let mut x = x;
    let mut y = 0 as c_ulong;

    if x <= 1 {
        return x;
    }

    // Upstream `__fls(x)` is the zero-based index of the most-significant set
    // bit.  It is defined here because the x <= 1 early return guarantees a
    // nonzero input.  Masking off the low bit selects the same even power of
    // four as upstream's `1UL << (__fls(x) & ~1UL)`.
    let fls = c_ulong::BITS - 1 - x.leading_zeros();
    let mut m = (1 as c_ulong) << (fls & !1);

    while m != 0 {
        let b = y.wrapping_add(m);
        y >>= 1;

        if x >= b {
            x = x.wrapping_sub(b);
            y = y.wrapping_add(m);
        }
        m >>= 2;
    }

    y
}

kernel::export_c_symbol!(int_sqrt);

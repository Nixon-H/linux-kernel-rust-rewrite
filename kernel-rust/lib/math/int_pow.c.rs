// SPDX-License-Identifier: GPL-2.0
//! Genuine source-level Rust port of Linux 7.3.7 `lib/math/int_pow.c`.
//!
//! The implementation preserves upstream's binary-exponentiation state machine
//! and unsigned `u64` wraparound arithmetic exactly.  Compiler-generated
//! `.discard.addressable` metadata in the C oracle is dead link-discarded
//! export expansion noise and is intentionally not reproduced.

use kernel::ffi::c_uint;
use kernel::prelude::*;

/// Compute `base` raised to the `exp` power with upstream integer semantics.
///
/// # Safety
///
/// This function has no pointer, lifetime, or synchronization contract beyond
/// the upstream C ABI; it is marked `unsafe` solely to match the bindgen-visible
/// kernel function type used by Rust-for-Linux export verification.
#[export]
pub unsafe extern "C" fn int_pow(base: u64, exp: c_uint) -> u64 {
    let mut result = 1u64;
    let mut base = base;
    let mut exp = exp;

    while exp != 0 {
        if exp & 1 != 0 {
            result = result.wrapping_mul(base);
        }
        exp >>= 1;
        base = base.wrapping_mul(base);
    }

    result
}

kernel::export_c_symbol_gpl!(int_pow);

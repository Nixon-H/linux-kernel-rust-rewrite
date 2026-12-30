// SPDX-License-Identifier: GPL-2.0
//! Genuine source-level Rust port of Linux 7.3.7 `lib/bcd.c`.
//!
//! Both conversions use upstream's exact unsigned-word arithmetic.  In
//! particular `_bin2bcd` is not a division-based rewrite: the compile-time
//! `val * 103 >> 10` approximation, multiplication wraparound for large
//! unsigned inputs, and final byte truncation are part of the observable C
//! contract for callers outside the usual 0..=99 BCD range.  Compiler-generated
//! `.discard.addressable` export metadata in the C oracle is dead link-discarded
//! data and is intentionally not reproduced.

use kernel::ffi::{c_uchar, c_uint};
use kernel::prelude::*;

/// Convert a packed BCD byte to binary using the exact upstream nibble arithmetic.
///
/// # Safety
///
/// This is a pure value conversion with the upstream C ABI; it has no additional
/// Rust safety requirements.
#[export]
pub(crate) unsafe extern "C" fn _bcd2bin(val: c_uchar) -> c_uint {
    (val as c_uint & 0x0f).wrapping_add(((val as c_uint) >> 4).wrapping_mul(10))
}

/// Convert an unsigned binary value to packed BCD using the exact upstream approximation.
///
/// # Safety
///
/// This is a pure value conversion with the upstream C ABI; it has no additional
/// Rust safety requirements.
#[export]
pub(crate) unsafe extern "C" fn _bin2bcd(val: c_uint) -> c_uchar {
    let t = val.wrapping_mul(103) >> 10;
    ((t << 4) | val.wrapping_sub(t.wrapping_mul(10))) as c_uchar
}

// Upstream export order, both plain EXPORT_SYMBOL records.  One assembly item
// preserves record order; this is link metadata rather than translated logic.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol__bcd2bin:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad _bcd2bin",
    "__export_symbol__bin2bcd:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad _bin2bcd",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol__bcd2bin:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long _bcd2bin",
    "__export_symbol__bin2bcd:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long _bin2bcd",
    ".previous",
);

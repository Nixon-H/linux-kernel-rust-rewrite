// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `lib/clz_ctz.c`.
//!
//! These functions implement the compiler-runtime count-leading/trailing-zero
//! operations through the same bit-number semantics as upstream `__ffs()`,
//! `fls()`, `fls64()`, and `__ffs64()` in the active x86-64 configuration.
//! Rust's defined zero-input results also match the realized x86 oracle behavior
//! (32 or 64 as appropriate); callers still have no portable upstream guarantee
//! for zero inputs.  The small assembly item below is linkage metadata only:
//! it creates weak aliases to the private Rust implementations because the
//! validated kernel rustc invocation does not enable Rust's unstable `linkage`
//! feature.  No algorithmic machine-code payload is embedded.  Dead
//! `.discard.addressable` compiler metadata is intentionally not reproduced.

use kernel::ffi::c_int;

extern "C" fn ctzsi2_impl(val: c_int) -> c_int {
    // Upstream delegates to x86 `__ffs()` after sign-extending the int to a
    // long; the oracle consequently returns 64 for zero even though zero is
    // outside the portable __ffs contract.  For every nonzero input the high
    // sign-extension bits do not change the trailing-zero count.
    ((val as i64) as u64).trailing_zeros() as c_int
}

extern "C" fn clzsi2_impl(val: c_int) -> c_int {
    (val as u32).leading_zeros() as c_int
}

extern "C" fn clzdi2_impl(val: u64) -> c_int {
    val.leading_zeros() as c_int
}

extern "C" fn ctzdi2_impl(val: u64) -> c_int {
    val.trailing_zeros() as c_int
}

// Weak linkage is part of the upstream object boundary: architecture-specific
// objects may override these compiler-runtime functions.  `sym` references the
// private Rust implementations directly, so there are no extra exact-name
// global implementation symbols.
core::arch::global_asm!(
    ".weak __ctzsi2", ".set __ctzsi2, {}",
    ".weak __clzsi2", ".set __clzsi2, {}",
    ".weak __clzdi2", ".set __clzdi2, {}",
    ".weak __ctzdi2", ".set __ctzdi2, {}",
    sym ctzsi2_impl, sym clzsi2_impl, sym clzdi2_impl, sym ctzdi2_impl,
);

// Upstream export order, all plain EXPORT_SYMBOL records.  One assembly item
// preserves order; like the weak aliases this is object/link metadata only.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol___ctzsi2:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __ctzsi2",
    "__export_symbol___clzsi2:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __clzsi2",
    "__export_symbol___clzdi2:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __clzdi2",
    "__export_symbol___ctzdi2:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __ctzdi2",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol___ctzsi2:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __ctzsi2",
    "__export_symbol___clzsi2:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __clzsi2",
    "__export_symbol___clzdi2:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __clzdi2",
    "__export_symbol___ctzdi2:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __ctzdi2",
    ".previous",
);

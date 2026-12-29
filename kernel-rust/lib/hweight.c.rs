// SPDX-License-Identifier: GPL-2.0
//! Genuine source-level Rust port of Linux 7.3.7 `lib/hweight.c`.
//!
//! These are the software population-count helpers behind the kernel's bitops
//! and bitmap arithmetic.  The port preserves upstream's exact unsigned SWAR
//! state transitions, including the full-width input domain of the 16-bit and
//! 8-bit entry points and the config-dependent multiply or shift/add final
//! reduction.  Arithmetic is explicitly wrapping because the pinned kernel
//! rustc invocation enables overflow checks while C unsigned arithmetic is
//! modulo arithmetic.
//!
//! Active configuration facts: `CONFIG_64BIT` and
//! `CONFIG_ARCH_HAS_FAST_MULTIPLIER` are enabled.  Consequently the active
//! 32-bit and 64-bit implementations use the multiply finalizers and the
//! 64-bit implementation uses the direct 64-bit branch rather than the
//! BITS_PER_LONG=32 pair-of-halves branch.  The inactive upstream branches are
//! retained behind their configuration gates.  Compiler-generated
//! `.discard.addressable` metadata in the C oracle is dead link-discarded
//! export expansion noise and is intentionally not reproduced.

use kernel::bindings::__u64;
use kernel::ffi::{c_uint, c_ulong};
use kernel::prelude::*;

/// Exact upstream active/inactive `__sw_hweight32` computation.
#[inline(always)]
fn sw_hweight32_impl(w: c_uint) -> c_uint {
    #[cfg(CONFIG_ARCH_HAS_FAST_MULTIPLIER)]
    {
        let mut w = w;
        w = w.wrapping_sub((w >> 1) & 0x55555555);
        w = (w & 0x33333333).wrapping_add((w >> 2) & 0x33333333);
        w = w.wrapping_add(w >> 4) & 0x0f0f0f0f;
        w.wrapping_mul(0x01010101) >> 24
    }
    #[cfg(not(CONFIG_ARCH_HAS_FAST_MULTIPLIER))]
    {
        let mut res = w.wrapping_sub((w >> 1) & 0x55555555);
        res = (res & 0x33333333).wrapping_add((res >> 2) & 0x33333333);
        res = res.wrapping_add(res >> 4) & 0x0f0f0f0f;
        res = res.wrapping_add(res >> 8);
        res.wrapping_add(res >> 16) & 0x000000ff
    }
}

/// Return the Hamming weight of `w` using the upstream 32-bit SWAR algorithm.
///
/// This is a pure unsigned arithmetic function with no memory, lifetime,
/// aliasing, or concurrency contract.  The C ABI type is `unsigned int`.
#[export]
pub unsafe extern "C" fn __sw_hweight32(w: c_uint) -> c_uint {
    sw_hweight32_impl(w)
}

/// Return the Hamming weight of `w` using the upstream 16-bit SWAR algorithm.
///
/// As in upstream C, the ABI parameter is `unsigned int`; no input masking is
/// added before the exact sequence of mask/subtract/shift/add operations.
/// Callers normally supply a 16-bit value, but the implementation preserves
/// the full upstream arithmetic domain rather than strengthening the contract.
#[export]
pub unsafe extern "C" fn __sw_hweight16(w: c_uint) -> c_uint {
    let mut res = w.wrapping_sub((w >> 1) & 0x5555);
    res = (res & 0x3333).wrapping_add((res >> 2) & 0x3333);
    res = res.wrapping_add(res >> 4) & 0x0f0f;
    res.wrapping_add(res >> 8) & 0x00ff
}

/// Return the Hamming weight of `w` using the upstream 8-bit SWAR algorithm.
///
/// As in upstream C, the ABI parameter is `unsigned int` and is not pre-masked;
/// the exact upstream mask arithmetic determines the result.
#[export]
pub unsafe extern "C" fn __sw_hweight8(w: c_uint) -> c_uint {
    let mut res = w.wrapping_sub((w >> 1) & 0x55);
    res = (res & 0x33).wrapping_add((res >> 2) & 0x33);
    res.wrapping_add(res >> 4) & 0x0f
}

/// Return the Hamming weight of `w` using the upstream 64-bit SWAR algorithm.
///
/// The active 64-bit configuration uses the direct upstream branch.  The
/// 32-bit branch is retained behind the pointer-width gate because upstream
/// keys it on `BITS_PER_LONG`.
#[export]
pub unsafe extern "C" fn __sw_hweight64(w: __u64) -> c_ulong {
    #[cfg(target_pointer_width = "32")]
    {
        (sw_hweight32_impl((w >> 32) as c_uint).wrapping_add(sw_hweight32_impl(w as c_uint)))
            as c_ulong
    }
    #[cfg(not(target_pointer_width = "32"))]
    {
        #[cfg(CONFIG_ARCH_HAS_FAST_MULTIPLIER)]
        {
            let mut w = w;
            w = w.wrapping_sub((w >> 1) & 0x5555555555555555_u64);
            w = (w & 0x3333333333333333_u64).wrapping_add((w >> 2) & 0x3333333333333333_u64);
            w = w.wrapping_add(w >> 4) & 0x0f0f0f0f0f0f0f0f_u64;
            (w.wrapping_mul(0x0101010101010101_u64) >> 56) as c_ulong
        }
        #[cfg(not(CONFIG_ARCH_HAS_FAST_MULTIPLIER))]
        {
            let mut res = w.wrapping_sub((w >> 1) & 0x5555555555555555_u64);
            res = (res & 0x3333333333333333_u64)
                .wrapping_add((res >> 2) & 0x3333333333333333_u64);
            res = res.wrapping_add(res >> 4) & 0x0f0f0f0f0f0f0f0f_u64;
            res = res.wrapping_add(res >> 8);
            res = res.wrapping_add(res >> 16);
            (res.wrapping_add(res >> 32) & 0x00000000000000ff_u64) as c_ulong
        }
    }
}

// Upstream export order: __sw_hweight32, __sw_hweight16, __sw_hweight8,
// __sw_hweight64.  Emit all four plain-export records in one assembly item
// because separate global_asm! items are not a reliable ordering mechanism in
// LLVM integrated-assembler output.  This is module linkage metadata, not
// translated control flow.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol___sw_hweight32:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __sw_hweight32",
    "__export_symbol___sw_hweight16:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __sw_hweight16",
    "__export_symbol___sw_hweight8:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __sw_hweight8",
    "__export_symbol___sw_hweight64:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __sw_hweight64",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol___sw_hweight32:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long __sw_hweight32",
    "__export_symbol___sw_hweight16:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long __sw_hweight16",
    "__export_symbol___sw_hweight8:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long __sw_hweight8",
    "__export_symbol___sw_hweight64:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long __sw_hweight64",
    ".previous",
);

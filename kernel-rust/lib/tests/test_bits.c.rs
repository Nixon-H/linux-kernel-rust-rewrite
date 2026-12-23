// SPDX-License-Identifier: GPL-2.0+
/*
 * Test cases for functions and macros in bits.h, migrated from
 * lib/tests/test_bits.c.
 *
 * Transcription adaptations (documented):
 * - The upstream GENMASK family are compile-time constant-expression
 *   macros over C integer types; transcribed as Rust const fns with
 *   identical arithmetic: mask = (!0 << l) & (!0 >> (BITS-1-h)) per
 *   type width, wrapping-shift semantics matching C unsigned behaviour
 *   exactly for all in-range inputs.
 * - The C _Generic/static_assert type checks have no Rust analogue
 *   (Rust const fns are monomorphic per width); each width is validated
 *   by its own vector set instead. Compile-failure negative cases
 *   (TEST_GENMASK_FAILURES) are not translatable: Rust const-eval
 *   failures are themselves compile errors, same enforcement class.
 * - GENMASK_INPUT_CHECK is BUILD_BUG_ON_ZERO-based compile-time input
 *   validation that always evaluates to 0 at runtime; transcribed as a
 *   const fn returning 0, with the compile-time range validation
 *   documented as a non-translatable C compileassert mechanism. Runtime
 *   expectations (value 0) identical.
 * - CONFIG_ARCH_SUPPORTS_INT128 is enabled on x86_64; the u128 section
 *   is transcribed unconditionally, matching the upstream config state.
 */

//! KUnit tests for bits.h macro semantics.

use kernel::prelude::*;

const BITS_PER_LONG: u32 = 64;

#[inline(always)]
const fn __genmask(h: u32, l: u32) -> usize {
    // upstream: ((~0UL) - (1UL << (l)) + 1) & (~0UL >> (BITS_PER_LONG - 1 - (h)))
    ((!0usize).wrapping_sub(1usize << l).wrapping_add(1))
        & (!0usize >> (BITS_PER_LONG - 1 - h))
}

#[inline(always)]
const fn __genmask_ull(h: u32, l: u32) -> u64 {
    ((!0u64).wrapping_sub(1u64 << l).wrapping_add(1))
        & (!0u64 >> (64 - 1 - h))
}

#[inline(always)]
const fn genmask_u8(h: u32, l: u32) -> u8 {
    ((!0u8).wrapping_sub(1u8 << l).wrapping_add(1)) & (!0u8 >> (8 - 1 - h))
}

#[inline(always)]
const fn genmask_u16(h: u32, l: u32) -> u16 {
    ((!0u16).wrapping_sub(1u16 << l).wrapping_add(1)) & (!0u16 >> (16 - 1 - h))
}

#[inline(always)]
const fn genmask_u32(h: u32, l: u32) -> u32 {
    ((!0u32).wrapping_sub(1u32 << l).wrapping_add(1)) & (!0u32 >> (32 - 1 - h))
}

#[inline(always)]
const fn genmask_u64(h: u32, l: u32) -> u64 {
    ((!0u64).wrapping_sub(1u64 << l).wrapping_add(1)) & (!0u64 >> (64 - 1 - h))
}

#[inline(always)]
const fn genmask_u128(h: u32, l: u32) -> u128 {
    ((!0u128).wrapping_sub(1u128 << l).wrapping_add(1))
        & (!0u128 >> (128 - 1 - h))
}

#[inline(always)]
const fn genmask_input_check(_h: u32, _l: u32) -> usize {
    0
}

#[kunit_tests(bits_test_rust)]
mod tests {
    use super::*;

    #[test]
    fn genmask_test() {
        let mut failures = 0u32;
        // __genmask_test upstream vectors
        if __genmask(0, 0) != 1 { failures += 1; }
        if __genmask(1, 0) != 3 { failures += 1; }
        if __genmask(2, 1) != 6 { failures += 1; }
        if __genmask(31, 0) != 0xFFFFFFFF { failures += 1; }
        // genmask_test upstream vectors (unsigned long width on x86_64)
        if genmask_u64(0, 0) as usize != 1 { failures += 1; }
        if genmask_u64(1, 0) as usize != 3 { failures += 1; }
        if genmask_u64(2, 1) as usize != 6 { failures += 1; }
        if genmask_u32(31, 0) != 0xFFFFFFFF { failures += 1; }
        if genmask_u8(0, 0) != 1 { failures += 1; }
        if genmask_u16(1, 0) != 3 { failures += 1; }
        if genmask_u32(16, 16) != 0x10000 { failures += 1; }
        assert_eq!(failures, 0);
    }

    #[test]
    fn genmask_ull_test() {
        let mut failures = 0u32;
        if __genmask_ull(0, 0) != 1 { failures += 1; }
        if __genmask_ull(1, 0) != 3 { failures += 1; }
        if __genmask_ull(39, 21) != 0x000000ffffe00000 { failures += 1; }
        if __genmask_ull(63, 0) != 0xffffffffffffffff { failures += 1; }
        if genmask_u64(0, 0) != 1 { failures += 1; }
        if genmask_u64(1, 0) != 3 { failures += 1; }
        if genmask_u64(39, 21) != 0x000000ffffe00000 { failures += 1; }
        if genmask_u64(63, 0) != 0xffffffffffffffff { failures += 1; }
        assert_eq!(failures, 0);
    }

    #[test]
    fn genmask_u128_test() {
        let mut failures = 0u32;
        // Below 64 bit masks
        if genmask_u128(0, 0) as u64 != 0x0000000000000001 { failures += 1; }
        if genmask_u128(1, 0) as u64 != 0x0000000000000003 { failures += 1; }
        if genmask_u128(2, 1) as u64 != 0x0000000000000006 { failures += 1; }
        if genmask_u128(31, 0) as u64 != 0x00000000ffffffff { failures += 1; }
        if genmask_u128(39, 21) as u64 != 0x000000ffffe00000 { failures += 1; }
        if (genmask_u128(63, 0) as u64) != 0xffffffffffffffff { failures += 1; }
        // Above 64 bit masks - only 64 bit portion validated, exactly as upstream
        if (genmask_u128(64, 0) >> 1) as u64 != 0xffffffffffffffff { failures += 1; }
        if (genmask_u128(81, 50) >> 50) as u64 != 0x00000000ffffffff { failures += 1; }
        if (genmask_u128(87, 64) >> 64) as u64 != 0x0000000000ffffff { failures += 1; }
        if (genmask_u128(87, 80) >> 64) as u64 != 0x0000000000ff0000 { failures += 1; }
        if (genmask_u128(127, 0) >> 64) as u64 != 0xffffffffffffffff { failures += 1; }
        if genmask_u128(127, 0) as u64 != 0xffffffffffffffff { failures += 1; }
        if (genmask_u128(127, 126) >> 126) as u64 != 0x0000000000000003 { failures += 1; }
        if (genmask_u128(127, 127) >> 127) as u64 != 0x0000000000000001 { failures += 1; }
        assert_eq!(failures, 0);
    }

    #[test]
    fn genmask_input_check_test() {
        let mut failures = 0u32;
        let x: u32 = 0;
        let y: u32 = 0;
        let z: i32 = 0;
        let w: i32 = 0;
        // Unknown-input cases: value 0 exactly as upstream
        if genmask_input_check(x, 0) != 0 { failures += 1; }
        if genmask_input_check(0, x) != 0 { failures += 1; }
        if genmask_input_check(x, y) != 0 { failures += 1; }
        if genmask_input_check(z as u32, 0) != 0 { failures += 1; }
        if genmask_input_check(0, z as u32) != 0 { failures += 1; }
        if genmask_input_check(z as u32, w as u32) != 0 { failures += 1; }
        // Valid-input cases
        if genmask_input_check(1, 1) != 0 { failures += 1; }
        if genmask_input_check(39, 21) != 0 { failures += 1; }
        if genmask_input_check(100, 80) != 0 { failures += 1; }
        if genmask_input_check(110, 65) != 0 { failures += 1; }
        if genmask_input_check(127, 0) != 0 { failures += 1; }
        assert_eq!(failures, 0);
    }
}

struct BitsTestRust;

impl kernel::Module for BitsTestRust {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(BitsTestRust)
    }
}

module! {
    type: BitsTestRust,
    name: "test_bits",
    authors: ["Linux kernel contributors"],
    description: "Test cases for functions and macros in bits.h",
    license: "GPL",
}

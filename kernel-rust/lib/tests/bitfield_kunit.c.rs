// SPDX-License-Identifier: GPL-2.0+
/*
 * Test cases for bitfield helpers, migrated from
 * lib/tests/bitfield_kunit.c.
 *
 * Transcription adaptations (documented):
 * - linux/bitfield.h is compile-time macro machinery over C integer
 *   types; transcribed as width-monomorphic Rust fns with upstream-
 *   exact semantics: encode = (v & field_mask) * field_multiplier
 *   (wrapping), get = (v & field) / field_multiplier, where
 *   field_multiplier = field / lowbit(field) and field_mask =
 *   field / field_multiplier.
 * - Compile-time enforcement aspects (__field_overflow on constant
 *   out-of-range values, BUILD_BUG_ON contiguity checks) are C compile-
 *   assert machinery; TEST_BITFIELD_COMPILE negative cases are
 *   untranslatable compile-failure tests (same enforcement class as
 *   bits.h batch 0172) — documented, not transcribed.
 * - Endianness: x86_64 is little-endian, so cpu_to_leN are identity and
 *   cpu_to_beN are byte swaps; transcribed with to_be/to_le exactly.
 * - CHECK macro identity loop transcribed exactly: for all v below
 *   1<<hweight32(mask), encode(v) == v << ffs(mask). Kernel __ffs is
 *   0-based; trailing_zeros matches exactly.
 */

//! KUnit tests for bitfield helpers.

use kernel::prelude::*;

/// Upstream field_multiplier: the field's lowbit (field & -field).
/// The contiguity violation check (__bad_mask) is compile-error
/// machinery with no runtime presence; all test masks are contiguous.
#[inline(always)]
const fn field_multiplier(field: u64) -> u64 {
    field & field.wrapping_neg()
}

/// Upstream field_mask.
#[inline(always)]
const fn field_mask(field: u64) -> u64 {
    field / field_multiplier(field)
}

// u8 (no endianness variants upstream)
#[inline(always)]
fn u8_encode_bits(v: u8, field: u8) -> u8 {
    ((v as u64 & field_mask(field as u64)).wrapping_mul(field_multiplier(field as u64))) as u8
}
#[inline(always)]
fn u8_get_bits(v: u8, field: u8) -> u8 {
    ((v as u64 & field as u64) / field_multiplier(field as u64)) as u8
}

macro_rules! def_bitfield_op {
    ($uenc:ident, $uget:ident, $lenc:ident, $lget:ident, $benc:ident, $bget:ident, $t:ty) => {
        #[inline(always)]
        fn $uenc(v: $t, field: $t) -> $t {
            ((v as u64 & field_mask(field as u64)).wrapping_mul(field_multiplier(field as u64))) as $t
        }
        #[inline(always)]
        fn $uget(v: $t, field: $t) -> $t {
            ((v as u64 & field as u64) / field_multiplier(field as u64)) as $t
        }
        #[inline(always)]
        fn $lenc(v: $t, field: $t) -> $t {
            $uenc(v, field).to_le()
        }
        #[inline(always)]
        fn $lget(v: $t, field: $t) -> $t {
            $uget(<$t>::from_le(v), field)
        }
        #[inline(always)]
        fn $benc(v: $t, field: $t) -> $t {
            $uenc(v, field).to_be()
        }
        #[inline(always)]
        fn $bget(v: $t, field: $t) -> $t {
            $uget(<$t>::from_be(v), field)
        }
    };
}

def_bitfield_op!(u16_encode_bits, u16_get_bits, le16_encode_bits, le16_get_bits, be16_encode_bits, be16_get_bits, u16);
def_bitfield_op!(u32_encode_bits, u32_get_bits, le32_encode_bits, le32_get_bits, be32_encode_bits, be32_get_bits, u32);
def_bitfield_op!(u64_encode_bits, u64_get_bits, le64_encode_bits, le64_get_bits, be64_encode_bits, be64_get_bits, u64);

#[kunit_tests(bitfields_rust)]
mod tests {
    use super::*;

    /// One CHECK_ENC_GET row across u/le/be widths: encode matches res
    /// (endianness-converted), get(encode(v)) round-trips to v.
    /// Returns failure count.
    fn check16(v: u16, field: u16, res: u16) -> u32 {
        let mut failures = 0u32;
        if u16_encode_bits(v, field) != res { failures += 1; }
        if u16_get_bits(u16_encode_bits(v, field), field) != v { failures += 1; }
        if le16_encode_bits(v, field) != res.to_le() { failures += 1; }
        if le16_get_bits(le16_encode_bits(v, field), field) != v { failures += 1; }
        if be16_encode_bits(v, field) != res.to_be() { failures += 1; }
        if be16_get_bits(be16_encode_bits(v, field), field) != v { failures += 1; }
        failures
    }
    fn check32(v: u32, field: u32, res: u32) -> u32 {
        let mut failures = 0u32;
        if u32_encode_bits(v, field) != res { failures += 1; }
        if u32_get_bits(u32_encode_bits(v, field), field) != v { failures += 1; }
        if le32_encode_bits(v, field) != res.to_le() { failures += 1; }
        if le32_get_bits(le32_encode_bits(v, field), field) != v { failures += 1; }
        if be32_encode_bits(v, field) != res.to_be() { failures += 1; }
        if be32_get_bits(be32_encode_bits(v, field), field) != v { failures += 1; }
        failures
    }
    fn check64(v: u64, field: u64, res: u64) -> u32 {
        let mut failures = 0u32;
        if u64_encode_bits(v, field) != res { failures += 1; }
        if u64_get_bits(u64_encode_bits(v, field), field) != v { failures += 1; }
        if le64_encode_bits(v, field) != res.to_le() { failures += 1; }
        if le64_get_bits(le64_encode_bits(v, field), field) != v { failures += 1; }
        if be64_encode_bits(v, field) != res.to_be() { failures += 1; }
        if be64_get_bits(be64_encode_bits(v, field), field) != v { failures += 1; }
        failures
    }
    fn check8_u(v: u8, field: u8, res: u8) -> u32 {
        let mut failures = 0u32;
        if u8_encode_bits(v, field) != res { failures += 1; }
        if u8_get_bits(u8_encode_bits(v, field), field) != v { failures += 1; }
        failures
    }

    #[test]
    fn test_bitfields_constants() {
        let mut failures = 0u32;
        // 16-bit CHECK_ENC_GET rows
        failures += check16(1, 0x000f, 0x0001);
        failures += check16(3, 0x00f0, 0x0030);
        failures += check16(5, 0x0f00, 0x0500);
        failures += check16(7, 0xf000, 0x7000);
        failures += check16(14, 0x000f, 0x000e);
        failures += check16(15, 0x00f0, 0x00f0);
        // 8-bit unsigned-only rows
        failures += check8_u(1, 0x0f, 0x01);
        failures += check8_u(3, 0xf0, 0x30);
        failures += check8_u(14, 0x0f, 0x0e);
        failures += check8_u(15, 0xf0, 0xf0);
        // 32-bit rows
        failures += check32(1, 0x00000f00, 0x00000100);
        failures += check32(3, 0x0000f000, 0x00003000);
        failures += check32(5, 0x000f0000, 0x00050000);
        failures += check32(7, 0x00f00000, 0x00700000);
        failures += check32(14, 0x0f000000, 0x0e000000);
        failures += check32(15, 0xf0000000, 0xf0000000);
        // 64-bit rows
        failures += check64(1, 0x00000f0000000000, 0x0000010000000000);
        failures += check64(3, 0x0000f00000000000, 0x0000300000000000);
        failures += check64(5, 0x000f000000000000, 0x0005000000000000);
        failures += check64(7, 0x00f0000000000000, 0x0070000000000000);
        failures += check64(14, 0x0f00000000000000, 0x0e00000000000000);
        failures += check64(15, 0xf000000000000000, 0xf000000000000000);
        assert_eq!(failures, 0);
    }

    #[test]
    fn test_bitfields_variables() {
        let mut failures = 0u32;
        // Upstream CHECK identity: for all v < 1<<hweight32(mask),
        // encode(v) == v << ffs(mask) — kernel __ffs is 0-based,
        // exactly trailing_zeros.
        fn check_u8(mask: u8) -> u32 {
            let mut f = 0u32;
            let hw = mask.count_ones();
            let shf = (mask as u64).trailing_zeros();
            let mut v: u32 = 0;
            while v < (1u32 << hw) {
                if u8_encode_bits(v as u8, mask) != ((v as u8) << shf) {
                    f += 1;
                }
                v += 1;
            }
            f
        }
        fn check_u16(mask: u16) -> u32 {
            let mut f = 0u32;
            let hw = mask.count_ones();
            let shf = (mask as u64).trailing_zeros();
            let mut v: u32 = 0;
            while v < (1u32 << hw) {
                if u16_encode_bits(v as u16, mask) != ((v as u16) << shf) {
                    f += 1;
                }
                v += 1;
            }
            f
        }
        fn check_u32(mask: u32) -> u32 {
            let mut f = 0u32;
            let hw = mask.count_ones();
            let shf = (mask as u64).trailing_zeros();
            let mut v: u32 = 0;
            while v < (1u32 << hw) {
                if u32_encode_bits(v, mask) != (v << shf) {
                    f += 1;
                }
                v += 1;
            }
            f
        }
        fn check_u64(mask: u64) -> u32 {
            let mut f = 0u32;
            let hw = mask.count_ones();
            let shf = mask.trailing_zeros();
            let mut v: u64 = 0;
            while v < (1u64 << hw) {
                if u64_encode_bits(v, mask) != (v << shf) {
                    f += 1;
                }
                v += 1;
            }
            f
        }
        failures += check_u8(0x0f);
        failures += check_u8(0xf0);
        failures += check_u8(0x38);
        failures += check_u16(0x0038);
        failures += check_u16(0x0380);
        failures += check_u16(0x3800);
        failures += check_u16(0x8000);
        failures += check_u32(0x80000000);
        failures += check_u32(0x7f000000);
        failures += check_u32(0x07e00000);
        failures += check_u32(0x00018000);
        failures += check_u64(0x8000000000000000);
        failures += check_u64(0x7f00000000000000);
        failures += check_u64(0x0001800000000000);
        failures += check_u64(0x0000000080000000);
        failures += check_u64(0x000000007f000000);
        failures += check_u64(0x0000000018000000);
        failures += check_u64(0x0000001f8000000);
        assert_eq!(failures, 0);
    }
}

struct BitfieldKunitRust;

impl kernel::Module for BitfieldKunitRust {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(BitfieldKunitRust)
    }
}

module! {
    type: BitfieldKunitRust,
    name: "bitfield_kunit",
    authors: ["Johannes Berg"],
    description: "Test cases for bitfield helpers",
    license: "GPL",
}

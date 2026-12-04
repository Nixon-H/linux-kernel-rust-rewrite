// SPDX-License-Identifier: GPL-2.0

//! Safe Rust CRC4 implementation for kernel use.
//!
//! Behavioural reference: upstream `lib/crc/crc4.c`. This module does not itself export the
//! upstream C symbol name; when the migration option is enabled, the upstream C compatibility
//! shim delegates that symbol to the Rust implementation.

use macros::{export, kunit_tests};

/// CRC4 lookup table for polynomial 0b10111, matching upstream `crc4_tab`.
pub const CRC4_TABLE: [u8; 16] = [
    0x0, 0x7, 0xe, 0x9, 0xb, 0xc, 0x5, 0x2, 0x1, 0x6, 0xf, 0x8, 0xa, 0xd, 0x4, 0x3,
];

/// Calculate or continue a CRC4 over the low `bits` bits of `x`.
///
/// This follows the upstream API contract: `x` is masked to `bits`, the bit count is rounded
/// up to a nibble boundary, and nibbles are consumed starting at the most-significant end of
/// the rounded value. Non-positive bit counts produce the input CRC unchanged. Sixty-four-bit
/// inputs use all bits; the upstream C expression for that boundary relies on shifting by 64,
/// so this implementation explicitly defines the intended full-width behaviour.
pub fn crc4(mut crc: u8, mut x: u64, bits: i32) -> u8 {
    if bits <= 0 {
        return crc;
    }

    // Clamp out-of-range widths to the width of `x`; wider requests are outside the
    // meaningful upstream API domain and must not create invalid Rust shifts.
    let bits = bits.min(64) as usize;
    if bits < 64 {
        x &= (1u64 << bits) - 1;
    }
    let rounded_bits = (bits + 3) & !0x3;

    let mut shift = rounded_bits as i32 - 4;
    while shift >= 0 {
        crc = CRC4_TABLE[(crc ^ ((x >> shift) & 0xf) as u8) as usize];
        shift -= 4;
    }
    crc
}

/// Calculate or continue a CRC4 through the C ABI migration boundary.
///
/// This function has no pointer inputs and therefore no additional memory-safety contract
/// beyond the upstream C ABI.
#[export]
pub extern "C" fn rust_crc4(crc: u8, x: u64, bits: i32) -> u8 {
    crc4(crc, x, bits)
}

#[cfg(CONFIG_RUST_CRC4_KUNIT_TEST)]
#[kunit_tests(rust_crc4)]
mod tests {
    use super::*;

    #[test]
    fn table_matches_upstream_reference_entries() {
        assert_eq!(CRC4_TABLE[0], 0x0);
        assert_eq!(CRC4_TABLE[1], 0x7);
        assert_eq!(CRC4_TABLE[15], 0x3);
    }

    #[test]
    fn matches_reference_vectors() {
        assert_eq!(crc4(0, 0, 0), 0x0);
        assert_eq!(crc4(0, 1, 1), 0x7);
        assert_eq!(crc4(0, 0x12345678, 32), 0xe);
        assert_eq!(crc4(5, 0x12345678, 32), 0x2);
        assert_eq!(crc4(0, 0xffffffffffffffff, 64), 0xa);
        assert_eq!(crc4(0, 0x9, 4), 0x6);
        assert_eq!(crc4(0, 0x123, 9), 0x3);
    }

    #[test]
    fn masks_bits_above_requested_width() {
        assert_eq!(crc4(0, 0x1f, 4), crc4(0, 0xf, 4));
        assert_eq!(crc4(7, 0, 0), 7);
    }
}

// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of the kernel CRC4 library function.
//!
//! The checksum logic is entirely safe Rust. Unlike the historical C implementation, invalid
//! caller inputs cannot cause undefined behavior or an out-of-bounds table access: the initial CRC
//! is masked to its valid four bits, negative bit counts are treated as an empty input, and bit
//! counts above 64 are saturated to the width of the `u64` input. Behavior for every caller that
//! follows the documented API contract is unchanged.

use kernel::prelude::*;

const CRC4_TABLE: [u8; 16] = [
    0x0, 0x7, 0xe, 0x9, 0xb, 0xc, 0x5, 0x2, 0x1, 0x6, 0xf, 0x8, 0xa, 0xd, 0x4, 0x3,
];

fn crc4_impl(c: u8, x: u64, bits: i32) -> u8 {
    if bits <= 0 {
        return c & 0xf;
    }

    let bits = bits.min(64) as u32;
    let mask = if bits == 64 {
        u64::MAX
    } else {
        (1u64 << bits) - 1
    };
    let x = x & mask;
    let aligned_bits = (bits + 3) & !0x3;
    let mut crc = c & 0xf;
    let mut shift = aligned_bits as i32 - 4;

    while shift >= 0 {
        let nibble = ((x >> shift) & 0xf) as u8;
        crc = CRC4_TABLE[(crc ^ nibble) as usize];
        shift -= 4;
    }
    crc
}

/// Calculate the 4-bit CRC of a value.
///
/// This function has no pointer, lifetime, or aliasing requirements. The historical C API expects
/// `c` to be a valid four-bit CRC and `bits` to be in the range 0 through the width of `x`; Rust
/// keeps the ABI while making out-of-contract inputs deterministic instead of undefined.
#[export]
pub extern "C" fn crc4(c: u8, x: u64, bits: core::ffi::c_int) -> u8 {
    crc4_impl(c, x, bits)
}

kernel::export_c_symbol_gpl!(crc4);

struct Crc4Module;

impl kernel::Module for Crc4Module {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: Crc4Module,
    name: "crc4",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "CRC4 calculations implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(crc4_rust)]
mod tests {
    use super::*;

    #[test]
    fn matches_linux_reference_vectors() {
        assert_eq!(crc4_impl(0, 1, 1), 0x7);
        assert_eq!(crc4_impl(0, 1, 4), 0x7);
        assert_eq!(crc4_impl(0, 0x12345678, 32), 0xe);
        assert_eq!(crc4_impl(0, u64::MAX, 64), 0xa);
        assert_eq!(crc4_impl(5, 0, 0), 0x5);
        assert_eq!(crc4_impl(5, 0, 1), 0xc);
    }

    #[test]
    fn invalid_inputs_are_deterministic() {
        assert_eq!(crc4_impl(5, 123, -1), 5);
        assert_eq!(crc4_impl(5, u64::MAX, 65), crc4_impl(5, u64::MAX, 64));
        assert_eq!(crc4_impl(0xff, 0, 0), 0xf);
    }

    #[test]
    fn bits_above_request_are_ignored() {
        let low = 0x12345678u64;
        let with_high_bits = 0xdeadbeef00000000u64 | low;
        assert_eq!(crc4_impl(0, low, 32), crc4_impl(0, with_high_bits, 32));
    }
}

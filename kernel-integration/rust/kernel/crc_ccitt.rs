// SPDX-License-Identifier: GPL-2.0

//! Safe Rust CRC-CCITT implementation for kernel use.
//!
//! Behavioural reference: upstream `lib/crc/crc-ccitt.c`. The Rust API accepts slices,
//! eliminating the raw pointer/length mismatch class present in the C interface. This module
//! does not itself export the upstream C symbol name; the upstream C compatibility shim
//! unconditionally delegates that symbol to the Rust implementation.

use macros::{export, kunit_tests};

/// Number of entries in the CRC-CCITT lookup table.
pub const CRC_CCITT_TABLE_SIZE: usize = 256;

/// Reflected CRC-CCITT polynomial.
pub const CRC_CCITT_REFLECTED_POLYNOMIAL: u16 = 0x8408;

const fn generate_table() -> [u16; CRC_CCITT_TABLE_SIZE] {
    let mut table = [0u16; CRC_CCITT_TABLE_SIZE];
    let mut byte = 0;
    while byte < CRC_CCITT_TABLE_SIZE {
        let mut crc = byte as u16;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ CRC_CCITT_REFLECTED_POLYNOMIAL
            } else {
                crc >> 1
            };
            bit += 1;
        }
        table[byte] = crc;
        byte += 1;
    }
    table
}

/// CRC-CCITT lookup table matching upstream `crc_ccitt_table`.
pub const CRC_CCITT_TABLE: [u16; CRC_CCITT_TABLE_SIZE] = generate_table();

/// Calculate or continue a CRC-CCITT over `data`.
pub fn crc_ccitt(mut crc: u16, data: &[u8]) -> u16 {
    for byte in data {
        crc = (crc >> 8) ^ CRC_CCITT_TABLE[((crc as u8) ^ byte) as usize];
    }
    crc
}

/// Calculate a CRC-CCITT byte step.
pub fn crc_ccitt_byte(crc: u16, byte: u8) -> u16 {
    (crc >> 8) ^ CRC_CCITT_TABLE[((crc as u8) ^ byte) as usize]
}

/// Calculate a CRC-CCITT byte step through the C ABI migration boundary.
///
/// This function has no pointer inputs and therefore no additional memory-safety contract
/// beyond the upstream C ABI.
#[export]
pub extern "C" fn rust_crc_ccitt_byte(crc: u16, data: u8) -> u16 {
    crc_ccitt_byte(crc, data)
}

/// Calculate or continue a CRC-CCITT through the C ABI migration boundary.
///
/// # Safety
///
/// When `len` is non-zero, `data` must be valid for reads of `len` bytes. This is the same
/// lifetime and alignment contract as the upstream C `crc_ccitt()` function.
#[export]
pub unsafe extern "C" fn rust_crc_ccitt(crc: u16, data: *const u8, len: usize) -> u16 {
    if len == 0 {
        return crc;
    }

    // SAFETY: The caller upholds the C ABI contract documented above.
    let data = unsafe { core::slice::from_raw_parts(data, len) };
    crc_ccitt(crc, data)
}

#[cfg(CONFIG_RUST_CRC_CCITT_KUNIT_TEST)]
#[kunit_tests(rust_crc_ccitt)]
mod tests {
    use super::*;

    #[test]
    fn table_matches_upstream_reference_entries() {
        assert_eq!(CRC_CCITT_TABLE[0], 0x0000);
        assert_eq!(CRC_CCITT_TABLE[1], 0x1189);
        assert_eq!(CRC_CCITT_TABLE[2], 0x2312);
        assert_eq!(CRC_CCITT_TABLE[128], 0x8408);
        assert_eq!(CRC_CCITT_TABLE[255], 0x0f78);
    }

    #[test]
    fn matches_reference_vectors() {
        assert_eq!(crc_ccitt(0, b"123456789"), 0x2189);
        assert_eq!(crc_ccitt(0xffff, b"123456789"), 0x6f91);
        assert_eq!(crc_ccitt(0xffff, &[]), 0xffff);
    }

    #[test]
    fn crc_is_incremental() {
        let input = b"123456789";
        let whole = crc_ccitt(0, input);
        let first = crc_ccitt(0, &input[..4]);
        let incremental = crc_ccitt(first, &input[4..]);
        assert_eq!(whole, incremental);
    }
}

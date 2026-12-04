// SPDX-License-Identifier: GPL-2.0

//! Safe Rust CRC7 implementation for kernel use.
//!
//! Behavioural reference: upstream `lib/crc/crc7.c`. The CRC value is left-aligned in a byte,
//! matching the upstream ABI. This module does not itself export the upstream C symbol name;
//! when the migration option is enabled, the upstream C compatibility shim delegates that
//! symbol to the Rust implementation.

use macros::{export, kunit_tests};

/// Number of entries in the CRC7 lookup table.
pub const CRC7_TABLE_SIZE: usize = 256;

/// Left-aligned representation of the CRC7 polynomial used by the upstream syndrome table.
pub const CRC7_ALIGNED_POLYNOMIAL: u8 = 0x12;

const fn generate_table() -> [u8; CRC7_TABLE_SIZE] {
    let mut table = [0u8; CRC7_TABLE_SIZE];
    let mut byte = 0;
    while byte < CRC7_TABLE_SIZE {
        let mut crc = byte as u8;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 0x80 != 0 {
                (crc << 1) ^ CRC7_ALIGNED_POLYNOMIAL
            } else {
                crc << 1
            };
            bit += 1;
        }
        table[byte] = crc;
        byte += 1;
    }
    table
}

/// CRC7 big-endian syndrome table matching upstream `crc7_be_syndrome_table`.
pub const CRC7_BE_TABLE: [u8; CRC7_TABLE_SIZE] = generate_table();

/// Calculate or continue a left-aligned big-endian CRC7 over `data`.
pub fn crc7_be(mut crc: u8, data: &[u8]) -> u8 {
    for byte in data {
        crc = CRC7_BE_TABLE[(crc ^ byte) as usize];
    }
    crc
}

/// Calculate or continue a CRC7 through the C ABI migration boundary.
///
/// # Safety
///
/// When `len` is non-zero, `data` must be valid for reads of `len` bytes. This is the same
/// lifetime and alignment contract as the upstream C `crc7_be()` function.
#[export]
pub unsafe extern "C" fn rust_crc7_be(crc: u8, data: *const u8, len: usize) -> u8 {
    if len == 0 {
        return crc;
    }

    // SAFETY: The caller upholds the C ABI contract documented above.
    let data = unsafe { core::slice::from_raw_parts(data, len) };
    crc7_be(crc, data)
}

#[cfg(CONFIG_RUST_CRC7_KUNIT_TEST)]
#[kunit_tests(rust_crc7)]
mod tests {
    use super::*;

    #[test]
    fn table_matches_upstream_reference_entries() {
        assert_eq!(CRC7_BE_TABLE[0], 0x00);
        assert_eq!(CRC7_BE_TABLE[1], 0x12);
        assert_eq!(CRC7_BE_TABLE[2], 0x24);
        assert_eq!(CRC7_BE_TABLE[255], 0xf2);
    }

    #[test]
    fn matches_reference_vectors() {
        assert_eq!(crc7_be(0, b"123456789"), 0xea);
        assert_eq!(crc7_be(0xfe, b"123456789"), 0xa0);
        assert_eq!(crc7_be(0xfe, &[]), 0xfe);
    }

    #[test]
    fn crc_is_incremental() {
        let input = b"123456789";
        let whole = crc7_be(0, input);
        let first = crc7_be(0, &input[..4]);
        let incremental = crc7_be(first, &input[4..]);
        assert_eq!(whole, incremental);
    }
}

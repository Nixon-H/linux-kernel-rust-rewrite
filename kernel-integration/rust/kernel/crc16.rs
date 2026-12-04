// SPDX-License-Identifier: GPL-2.0

//! Safe Rust CRC16 implementation for kernel use.
//!
//! Behavioural reference: upstream `lib/crc/crc16.c`. The Rust API accepts slices,
//! eliminating the raw pointer/length mismatch class present in the C interface.
//! This module does not itself export the upstream C symbol name; when the migration option is
//! enabled, the upstream C compatibility shim delegates that symbol to the Rust implementation.

use macros::{export, kunit_tests};

/// Number of entries in the CRC16 lookup table.
pub const CRC16_TABLE_SIZE: usize = 256;

/// Reflected CRC16 polynomial corresponding to upstream's 0x8005 polynomial.
pub const CRC16_REFLECTED_POLYNOMIAL: u16 = 0xa001;

const fn generate_table() -> [u16; CRC16_TABLE_SIZE] {
    let mut table = [0u16; CRC16_TABLE_SIZE];
    let mut byte = 0;
    while byte < CRC16_TABLE_SIZE {
        let mut crc = byte as u16;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ CRC16_REFLECTED_POLYNOMIAL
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

/// CRC16 lookup table matching the table in upstream `lib/crc/crc16.c`.
pub const CRC16_TABLE: [u16; CRC16_TABLE_SIZE] = generate_table();

/// Calculate or continue a CRC16 over `data`.
pub fn crc16(mut crc: u16, data: &[u8]) -> u16 {
    for byte in data {
        crc = (crc >> 8) ^ CRC16_TABLE[((crc as u8) ^ byte) as usize];
    }
    crc
}

/// Calculate or continue a CRC16 through the C ABI migration boundary.
///
/// # Safety
///
/// When `len` is non-zero, `data` must be valid for reads of `len` bytes. This is the same
/// lifetime and alignment contract as the upstream C `crc16()` function.
#[export]
pub unsafe extern "C" fn rust_crc16(crc: u16, data: *const u8, len: usize) -> u16 {
    if len == 0 {
        return crc;
    }

    // SAFETY: The caller upholds the C ABI contract documented above.
    let data = unsafe { core::slice::from_raw_parts(data, len) };
    crc16(crc, data)
}

#[cfg(CONFIG_RUST_CRC16_KUNIT_TEST)]
#[kunit_tests(rust_crc16)]
mod tests {
    use super::*;

    #[test]
    fn table_matches_upstream_reference_entries() {
        assert_eq!(CRC16_TABLE[0], 0x0000);
        assert_eq!(CRC16_TABLE[1], 0xc0c1);
        assert_eq!(CRC16_TABLE[2], 0xc181);
        assert_eq!(CRC16_TABLE[255], 0x4040);
    }

    #[test]
    fn matches_standard_crc16_arc_vector() {
        assert_eq!(crc16(0, b"123456789"), 0xbb3d);
        assert_eq!(crc16(0xffff, &[]), 0xffff);
    }

    #[test]
    fn crc_is_incremental() {
        let input = b"123456789";
        let whole = crc16(0, input);
        let first = crc16(0, &input[..4]);
        let incremental = crc16(first, &input[4..]);
        assert_eq!(whole, incremental);
    }
}

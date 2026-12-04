// SPDX-License-Identifier: GPL-2.0

//! Safe Rust CRC ITU-T implementation for kernel use.
//!
//! Behavioural reference: upstream `lib/crc/crc-itu-t.c`. The Rust API accepts slices,
//! eliminating the raw pointer/length mismatch class present in the C interface. This module
//! does not itself export the upstream C symbol name; the upstream C compatibility shim
//! unconditionally delegates that symbol to the Rust implementation.

use macros::{export, kunit_tests};

/// Number of entries in the CRC ITU-T lookup table.
pub const CRC_ITU_T_TABLE_SIZE: usize = 256;

/// Non-reflected CRC ITU-T polynomial x^16 + x^12 + x^5 + 1.
pub const CRC_ITU_T_POLYNOMIAL: u16 = 0x1021;

const fn generate_table() -> [u16; CRC_ITU_T_TABLE_SIZE] {
    let mut table = [0u16; CRC_ITU_T_TABLE_SIZE];
    let mut byte = 0;
    while byte < CRC_ITU_T_TABLE_SIZE {
        let mut crc = (byte as u16) << 8;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ CRC_ITU_T_POLYNOMIAL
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

/// CRC ITU-T lookup table matching upstream `crc_itu_t_table`.
pub const CRC_ITU_T_TABLE: [u16; CRC_ITU_T_TABLE_SIZE] = generate_table();

/// Calculate or continue a CRC ITU-T over `data`.
pub fn crc_itu_t(mut crc: u16, data: &[u8]) -> u16 {
    for byte in data {
        crc = (crc << 8) ^ CRC_ITU_T_TABLE[(((crc >> 8) as u8) ^ byte) as usize];
    }
    crc
}

/// Calculate a CRC ITU-T byte step.
pub fn crc_itu_t_byte(crc: u16, byte: u8) -> u16 {
    (crc << 8) ^ CRC_ITU_T_TABLE[(((crc >> 8) as u8) ^ byte) as usize]
}

/// Calculate a CRC ITU-T byte step through the C ABI migration boundary.
///
/// This function has no pointer inputs and therefore no additional memory-safety contract
/// beyond the upstream C ABI.
#[export]
pub extern "C" fn rust_crc_itu_t_byte(crc: u16, data: u8) -> u16 {
    crc_itu_t_byte(crc, data)
}

/// Calculate or continue a CRC ITU-T through the C ABI migration boundary.
///
/// # Safety
///
/// When `len` is non-zero, `data` must be valid for reads of `len` bytes. This is the same
/// lifetime and alignment contract as the upstream C `crc_itu_t()` function.
#[export]
pub unsafe extern "C" fn rust_crc_itu_t(crc: u16, data: *const u8, len: usize) -> u16 {
    if len == 0 {
        return crc;
    }

    // SAFETY: The caller upholds the C ABI contract documented above.
    let data = unsafe { core::slice::from_raw_parts(data, len) };
    crc_itu_t(crc, data)
}

#[cfg(CONFIG_RUST_CRC_ITU_T_KUNIT_TEST)]
#[kunit_tests(rust_crc_itu_t)]
mod tests {
    use super::*;

    #[test]
    fn table_matches_upstream_reference_entries() {
        assert_eq!(CRC_ITU_T_TABLE[0], 0x0000);
        assert_eq!(CRC_ITU_T_TABLE[1], 0x1021);
        assert_eq!(CRC_ITU_T_TABLE[2], 0x2042);
        assert_eq!(CRC_ITU_T_TABLE[255], 0x1ef0);
    }

    #[test]
    fn matches_standard_ccitt_vectors() {
        assert_eq!(crc_itu_t(0, b"123456789"), 0x31c3);
        assert_eq!(crc_itu_t(0xffff, b"123456789"), 0x29b1);
        assert_eq!(crc_itu_t(0xffff, &[]), 0xffff);
    }

    #[test]
    fn crc_is_incremental() {
        let input = b"123456789";
        let whole = crc_itu_t(0, input);
        let first = crc_itu_t(0, &input[..4]);
        let incremental = crc_itu_t(first, &input[4..]);
        assert_eq!(whole, incremental);
    }
}

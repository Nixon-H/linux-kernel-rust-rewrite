// SPDX-License-Identifier: GPL-2.0

//! Safe Rust CRC8 implementation for kernel use.
//!
//! Behavioural reference: upstream `lib/crc/crc8.c`. The API accepts slices and fixed-size
//! arrays, eliminating the raw pointer/length mismatch class present in the C interface.
//! This module does not replace the exported C symbols; it is an idiomatic Rust implementation
//! for Rust kernel code and an integration/migration experiment.

use macros::kunit_tests;

/// Number of entries in a CRC8 lookup table.
pub const CRC8_TABLE_SIZE: usize = 256;

/// Initial CRC value used by Linux callers generating a CRC8.
pub const CRC8_INIT_VALUE: u8 = 0xff;

/// Fixed-size CRC8 lookup table.
pub type Crc8Table = [u8; CRC8_TABLE_SIZE];

/// Fill `table` for `polynomial` in reverse bit order (most-significant bit first).
pub fn populate_msb(table: &mut Crc8Table, polynomial: u8) {
    const MSBIT: u8 = 0x80;
    let mut t = MSBIT;
    table[0] = 0;

    let mut i = 1;
    while i < CRC8_TABLE_SIZE {
        t = (t << 1) ^ if t & MSBIT != 0 { polynomial } else { 0 };
        for j in 0..i {
            table[i + j] = table[j] ^ t;
        }
        i *= 2;
    }
}

/// Fill `table` for `polynomial` in regular bit order (least-significant bit first).
pub fn populate_lsb(table: &mut Crc8Table, polynomial: u8) {
    let mut t = 1u8;
    table[0] = 0;

    let mut i = CRC8_TABLE_SIZE >> 1;
    while i != 0 {
        t = (t >> 1) ^ if t & 1 != 0 { polynomial } else { 0 };
        let mut j = 0;
        while j < CRC8_TABLE_SIZE {
            table[i + j] = table[j] ^ t;
            j += 2 * i;
        }
        i >>= 1;
    }
}

/// Calculate or continue a CRC8 over `data` using a generated lookup table.
pub fn crc8(table: &Crc8Table, data: &[u8], mut crc: u8) -> u8 {
    for byte in data {
        crc = table[(crc ^ byte) as usize];
    }
    crc
}

#[cfg(CONFIG_RUST_CRC8_KUNIT_TEST)]
#[kunit_tests(rust_crc8)]
mod tests {
    use super::*;

    const SEQUENCE: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0xfe, 0xff];

    #[test]
    fn msb_matches_linux_reference_vectors() {
        let mut table: Crc8Table = [0; 256];
        populate_msb(&mut table, 0xd5);
        assert_eq!([table[1], table[2], table[255]], [0xd5, 0x7f, 0xf9]);
        assert_eq!(crc8(&table, &[], 0xff), 0xff);
        assert_eq!(crc8(&table, &SEQUENCE, 0xff), 0xd8);
        assert_eq!(crc8(&table, b"a", 0xff), 0x15);
        assert_eq!(crc8(&table, &SEQUENCE, 0), 0x74);
    }

    #[test]
    fn lsb_matches_linux_reference_vectors() {
        let mut table: Crc8Table = [0; 256];
        populate_lsb(&mut table, 0xab);
        assert_eq!([table[1], table[2], table[255]], [0xf7, 0xb9, 0x9f]);
        assert_eq!(crc8(&table, &SEQUENCE, 0xff), 0x17);
        assert_eq!(crc8(&table, b"a", 0xff), 0xe9);
    }

    #[test]
    fn crc_is_incremental() {
        let mut table: Crc8Table = [0; 256];
        populate_msb(&mut table, 0xd5);
        let whole = crc8(&table, &SEQUENCE, 0xff);
        let first = crc8(&table, &SEQUENCE[..5], 0xff);
        let incremental = crc8(&table, &SEQUENCE[5..], first);
        assert_eq!(whole, incremental);
    }
}

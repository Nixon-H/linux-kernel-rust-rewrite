// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of Linux's generic bit-reversal lookup table.
//!
//! The table is immutable shared read-only data and therefore has no pointer, ownership, or
//! concurrency hazards. It is exported under the exact C data symbol because the generic inline
//! bit-reversal helpers index this object directly. No C fallback implementation or export shim is
//! used.

use kernel::prelude::*;

const BYTE_REV_TABLE_SIZE: usize = 256;

const fn reverse_byte(mut x: u8) -> u8 {
    x = (x >> 4) | (x << 4);
    x = ((x & 0xcc) >> 2) | ((x & 0x33) << 2);
    ((x & 0xaa) >> 1) | ((x & 0x55) << 1)
}

const fn generate_byte_rev_table() -> [u8; BYTE_REV_TABLE_SIZE] {
    let mut table = [0u8; BYTE_REV_TABLE_SIZE];
    let mut i = 0;
    while i < BYTE_REV_TABLE_SIZE {
        table[i] = reverse_byte(i as u8);
        i += 1;
    }
    table
}

/// Lookup table mapping each byte to the byte with its bits reversed.
#[allow(non_upper_case_globals)]
#[no_mangle]
pub static byte_rev_table: [u8; BYTE_REV_TABLE_SIZE] = generate_byte_rev_table();

kernel::export_c_symbol_gpl!(byte_rev_table);

struct BitrevModule;

impl kernel::Module for BitrevModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: BitrevModule,
    name: "bitrev",
    authors: ["Akinobu Mita <akinobu.mita@gmail.com>", "Linux Rust migration contributors"],
    description: "Bit ordering reversal functions implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(bitrev_rust)]
mod tests {
    use super::*;

    #[test]
    fn table_matches_linux_reference_entries() {
        assert_eq!(byte_rev_table[0x00], 0x00);
        assert_eq!(byte_rev_table[0x01], 0x80);
        assert_eq!(byte_rev_table[0x02], 0x40);
        assert_eq!(byte_rev_table[0x03], 0xc0);
        assert_eq!(byte_rev_table[0x0f], 0xf0);
        assert_eq!(byte_rev_table[0x12], 0x48);
        assert_eq!(byte_rev_table[0x80], 0x01);
        assert_eq!(byte_rev_table[0xff], 0xff);
    }

    #[test]
    fn every_entry_is_an_involution() {
        for i in 0..BYTE_REV_TABLE_SIZE {
            let reversed = byte_rev_table[i] as usize;
            assert_eq!(byte_rev_table[reversed] as usize, i);
        }
    }

    #[test]
    fn table_has_no_duplicate_entries() {
        let mut seen = [false; BYTE_REV_TABLE_SIZE];
        for entry in byte_rev_table {
            assert!(!seen[entry as usize]);
            seen[entry as usize] = true;
        }
    }
}

// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of the kernel CRC-CCITT library.
//!
//! The reflected polynomial is 0x8408, matching the historical implementation. The exported
//! lookup table is generated at compile time and exposed with the exact C data symbol because
//! `crc_ccitt_byte()` is a static inline C helper that reads the table directly. The checksum loop
//! is safe Rust; unsafe code is confined to the raw-pointer FFI boundary.

use kernel::prelude::*;

const CRC_CCITT_TABLE_SIZE: usize = 256;
const CRC_CCITT_REFLECTED_POLYNOMIAL: u16 = 0x8408;

type CrcCcittTable = [u16; CRC_CCITT_TABLE_SIZE];

const fn generate_crc_ccitt_table() -> CrcCcittTable {
    let mut table = [0u16; CRC_CCITT_TABLE_SIZE];
    let mut i = 0;
    while i < CRC_CCITT_TABLE_SIZE {
        let mut crc = i as u16;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ CRC_CCITT_REFLECTED_POLYNOMIAL
            } else {
                crc >> 1
            };
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
}

/// Lookup table exported for the inline C helper in the corresponding kernel header.
#[allow(non_upper_case_globals)]
#[no_mangle]
pub static crc_ccitt_table: CrcCcittTable = generate_crc_ccitt_table();

fn crc_ccitt_impl(mut crc: u16, data: &[u8]) -> u16 {
    for byte in data {
        crc = (crc >> 8) ^ crc_ccitt_table[((crc ^ u16::from(*byte)) & 0xff) as usize];
    }
    crc
}

/// Recompute the CRC-CCITT for a data buffer.
///
/// # Safety
///
/// `buffer` must be valid for reading `len` bytes, except that it may be null when `len` is zero.
/// The memory must remain valid and must not be mutated for the duration of the call. This is the
/// Rust encoding of the historical C pointer/length contract.
#[export]
pub unsafe extern "C" fn crc_ccitt(crc: u16, buffer: *const u8, len: usize) -> u16 {
    let data = if len == 0 {
        &[]
    } else {
        // SAFETY: The caller guarantees that `buffer` is valid for reading `len` bytes and that
        // the memory is not mutated during this call. Zero-length buffers are handled above so a
        // null pointer is never used to construct a slice.
        unsafe { core::slice::from_raw_parts(buffer, len) }
    };
    crc_ccitt_impl(crc, data)
}

kernel::export_c_symbol!(crc_ccitt_table);
kernel::export_c_symbol!(crc_ccitt);

struct CrcCcittModule;

impl kernel::Module for CrcCcittModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: CrcCcittModule,
    name: "crc_ccitt",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "CRC-CCITT calculations implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(crc_ccitt_rust)]
mod tests {
    use super::*;

    #[test]
    fn table_matches_linux_reference_entries() {
        assert_eq!(crc_ccitt_table[0], 0x0000);
        assert_eq!(crc_ccitt_table[1], 0x1189);
        assert_eq!(crc_ccitt_table[128], 0x8408);
        assert_eq!(crc_ccitt_table[255], 0x0f78);
    }

    #[test]
    fn matches_reference_vectors() {
        assert_eq!(crc_ccitt_impl(0, b"123456789"), 0x2189);
        assert_eq!(crc_ccitt_impl(0xffff, b"123456789"), 0x6f91);
        assert_eq!(crc_ccitt_impl(0, b"a"), 0x728f);
        assert_eq!(crc_ccitt_impl(0, &[]), 0);
    }

    #[test]
    fn crc_is_incremental() {
        let input = b"123456789";
        let whole = crc_ccitt_impl(0, input);
        let first = crc_ccitt_impl(0, &input[..4]);
        let incremental = crc_ccitt_impl(first, &input[4..]);
        assert_eq!(whole, incremental);
    }
}

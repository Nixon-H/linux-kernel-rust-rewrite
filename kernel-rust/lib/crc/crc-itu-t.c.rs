// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of the kernel CRC ITU-T V.41 library.
//!
//! The big-endian polynomial is 0x1021. The exported lookup table is generated at compile time
//! and exposed with the exact C data symbol because `crc_itu_t_byte()` is a static inline C helper
//! that reads the table directly. The checksum loop is safe Rust; unsafe code is confined to the
//! raw-pointer FFI boundary.

use kernel::prelude::*;

const CRC_ITU_T_TABLE_SIZE: usize = 256;
const CRC_ITU_T_POLYNOMIAL: u16 = 0x1021;

type CrcItuTTable = [u16; CRC_ITU_T_TABLE_SIZE];

const fn generate_crc_itu_t_table() -> CrcItuTTable {
    let mut table = [0u16; CRC_ITU_T_TABLE_SIZE];
    let mut i = 0;
    while i < CRC_ITU_T_TABLE_SIZE {
        let mut crc = (i as u16) << 8;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ CRC_ITU_T_POLYNOMIAL
            } else {
                crc << 1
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
pub static crc_itu_t_table: CrcItuTTable = generate_crc_itu_t_table();

fn crc_itu_t_impl(mut crc: u16, data: &[u8]) -> u16 {
    for byte in data {
        crc = (crc << 8) ^ crc_itu_t_table[(((crc >> 8) ^ u16::from(*byte)) & 0xff) as usize];
    }
    crc
}

/// Compute the CRC-ITU-T for a data buffer.
///
/// # Safety
///
/// `buffer` must be valid for reading `len` bytes, except that it may be null when `len` is zero.
/// The memory must remain valid and must not be mutated for the duration of the call. This is the
/// Rust encoding of the historical C pointer/length contract.
#[export]
pub unsafe extern "C" fn crc_itu_t(crc: u16, buffer: *const u8, len: usize) -> u16 {
    let data = if len == 0 {
        &[]
    } else {
        // SAFETY: The caller guarantees that `buffer` is valid for reading `len` bytes and that
        // the memory is not mutated during this call. Zero-length buffers are handled above so a
        // null pointer is never used to construct a slice.
        unsafe { core::slice::from_raw_parts(buffer, len) }
    };
    crc_itu_t_impl(crc, data)
}

kernel::export_c_symbol!(crc_itu_t_table);
kernel::export_c_symbol!(crc_itu_t);

struct CrcItuTModule;

impl kernel::Module for CrcItuTModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: CrcItuTModule,
    name: "crc_itu_t",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "CRC ITU-T V.41 calculations implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(crc_itu_t_rust)]
mod tests {
    use super::*;

    #[test]
    fn table_matches_linux_reference_entries() {
        assert_eq!(crc_itu_t_table[0], 0x0000);
        assert_eq!(crc_itu_t_table[1], 0x1021);
        assert_eq!(crc_itu_t_table[2], 0x2042);
        assert_eq!(crc_itu_t_table[255], 0x1ef0);
    }

    #[test]
    fn matches_reference_vectors() {
        assert_eq!(crc_itu_t_impl(0, b"123456789"), 0x31c3);
        assert_eq!(crc_itu_t_impl(0xffff, b"123456789"), 0x29b1);
        assert_eq!(crc_itu_t_impl(0, b"a"), 0x7c87);
        assert_eq!(crc_itu_t_impl(0, &[]), 0);
    }

    #[test]
    fn crc_is_incremental() {
        let input = b"123456789";
        let whole = crc_itu_t_impl(0, input);
        let first = crc_itu_t_impl(0, &input[..4]);
        let incremental = crc_itu_t_impl(first, &input[4..]);
        assert_eq!(whole, incremental);
    }
}

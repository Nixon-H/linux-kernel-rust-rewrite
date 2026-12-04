// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of the kernel CRC7 library function.
//!
//! The externally visible C ABI is preserved while the lookup table is generated at compile time
//! and the checksum loop is implemented in safe Rust. Unsafe code is confined to the raw-pointer
//! FFI boundary required by existing C callers.

use kernel::prelude::*;

const CRC7_TABLE_SIZE: usize = 256;
const CRC7_BE_POLYNOMIAL_LEFT_ALIGNED: u8 = 0x12;

type Crc7Table = [u8; CRC7_TABLE_SIZE];

const fn generate_crc7_be_table() -> Crc7Table {
    let mut table = [0u8; CRC7_TABLE_SIZE];
    let mut i = 0;
    while i < CRC7_TABLE_SIZE {
        let mut crc = i as u8;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 0x80 != 0 {
                (crc << 1) ^ CRC7_BE_POLYNOMIAL_LEFT_ALIGNED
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

static CRC7_BE_SYNDROME_TABLE: Crc7Table = generate_crc7_be_table();

fn crc7_be_impl(mut crc: u8, data: &[u8]) -> u8 {
    for byte in data {
        crc = CRC7_BE_SYNDROME_TABLE[(crc ^ byte) as usize];
    }
    crc
}

/// Update the CRC7 for a data buffer.
///
/// # Safety
///
/// `buffer` must be valid for reading `len` bytes, except that it may be null when `len` is zero.
/// The memory must remain valid and must not be mutated for the duration of the call. This is the
/// Rust encoding of the historical C pointer/length contract.
#[export]
pub unsafe extern "C" fn crc7_be(crc: u8, buffer: *const u8, len: usize) -> u8 {
    let data = if len == 0 {
        &[]
    } else {
        // SAFETY: The caller guarantees that `buffer` is valid for reading `len` bytes and that
        // the memory is not mutated during this call. Zero-length buffers are handled above so a
        // null pointer is never used to construct a slice.
        unsafe { core::slice::from_raw_parts(buffer, len) }
    };
    crc7_be_impl(crc, data)
}

kernel::export_c_symbol!(crc7_be);

struct Crc7Module;

impl kernel::Module for Crc7Module {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: Crc7Module,
    name: "crc7",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "CRC7 calculations implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(crc7_rust)]
mod tests {
    use super::*;

    #[test]
    fn table_matches_linux_reference_entries() {
        assert_eq!(CRC7_BE_SYNDROME_TABLE[0], 0x00);
        assert_eq!(CRC7_BE_SYNDROME_TABLE[1], 0x12);
        assert_eq!(CRC7_BE_SYNDROME_TABLE[2], 0x24);
        assert_eq!(CRC7_BE_SYNDROME_TABLE[255], 0xf2);
    }

    #[test]
    fn matches_reference_vectors() {
        assert_eq!(crc7_be_impl(0, b"123456789"), 0xea);
        assert_eq!(crc7_be_impl(0xff, b"123456789"), 0xda);
        assert_eq!(crc7_be_impl(0, b"a"), 0xbe);
        assert_eq!(crc7_be_impl(0, &[]), 0);
    }

    #[test]
    fn crc_is_incremental() {
        let input = b"123456789";
        let whole = crc7_be_impl(0, input);
        let first = crc7_be_impl(0, &input[..4]);
        let incremental = crc7_be_impl(first, &input[4..]);
        assert_eq!(whole, incremental);
    }

    #[test]
    fn ffi_accepts_null_data_for_zero_length() {
        // SAFETY: The data pointer is null, which is permitted by the FFI contract only because
        // the length is zero.
        let result = unsafe { crc7_be(0x55, core::ptr::null(), 0) };
        assert_eq!(result, 0x55);
    }
}

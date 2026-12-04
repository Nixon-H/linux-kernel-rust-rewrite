// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of the kernel CRC16 library function.
//!
//! The polynomial and byte ordering match the historical CRC-16 implementation in
//! `lib/crc/crc16.c`: reflected polynomial 0xa001 corresponding to the normal polynomial
//! 0x8005. The lookup table is generated at compile time and the checksum loop is safe Rust.
//! Unsafe code is confined to the raw-pointer FFI boundary required by existing C callers.

use kernel::prelude::*;

const CRC16_TABLE_SIZE: usize = 256;
const CRC16_REFLECTED_POLYNOMIAL: u16 = 0xa001;

type Crc16Table = [u16; CRC16_TABLE_SIZE];

const fn generate_crc16_table() -> Crc16Table {
    let mut table = [0u16; CRC16_TABLE_SIZE];
    let mut i = 0;
    while i < CRC16_TABLE_SIZE {
        let mut crc = i as u16;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ CRC16_REFLECTED_POLYNOMIAL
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

static CRC16_TABLE: Crc16Table = generate_crc16_table();

fn crc16_impl(mut crc: u16, data: &[u8]) -> u16 {
    for byte in data {
        crc = (crc >> 8) ^ CRC16_TABLE[((crc & 0xff) as u8 ^ byte) as usize];
    }
    crc
}

/// Compute or continue a CRC16 over `p`.
///
/// # Safety
///
/// `p` must be valid for reading `len` bytes, except that it may be null when `len` is zero. The
/// memory must remain valid and must not be mutated for the duration of the call. This is the Rust
/// encoding of the historical C pointer/length contract.
#[export]
pub unsafe extern "C" fn crc16(crc: u16, p: *const u8, len: usize) -> u16 {
    let data = if len == 0 {
        &[]
    } else {
        // SAFETY: The caller guarantees that `p` is valid for reading `len` bytes and that the
        // memory is not mutated during this call. Zero-length buffers are handled above so a null
        // pointer is never used to construct a slice.
        unsafe { core::slice::from_raw_parts(p, len) }
    };
    crc16_impl(crc, data)
}

kernel::export_c_symbol!(crc16);

struct Crc16Module;

impl kernel::Module for Crc16Module {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: Crc16Module,
    name: "crc16",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "CRC16 calculations implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(crc16_rust)]
mod tests {
    use super::*;

    #[test]
    fn table_matches_linux_reference_entries() {
        assert_eq!(CRC16_TABLE[0], 0x0000);
        assert_eq!(CRC16_TABLE[1], 0xc0c1);
        assert_eq!(CRC16_TABLE[2], 0xc181);
        assert_eq!(CRC16_TABLE[255], 0x4040);
    }

    #[test]
    fn matches_reference_vectors() {
        assert_eq!(crc16_impl(0, b"123456789"), 0xbb3d);
        assert_eq!(crc16_impl(0xffff, b"123456789"), 0x4b37);
        assert_eq!(crc16_impl(0, b"a"), 0xe8c1);
        assert_eq!(crc16_impl(0, &[]), 0);
    }

    #[test]
    fn crc_is_incremental() {
        let input = b"123456789";
        let whole = crc16_impl(0, input);
        let first = crc16_impl(0, &input[..4]);
        let incremental = crc16_impl(first, &input[4..]);
        assert_eq!(whole, incremental);
    }

    #[test]
    fn ffi_accepts_null_data_for_zero_length() {
        // SAFETY: The data pointer is null, which is permitted by the FFI contract only because
        // the length is zero.
        let result = unsafe { crc16(0x5555, core::ptr::null(), 0) };
        assert_eq!(result, 0x5555);
    }
}

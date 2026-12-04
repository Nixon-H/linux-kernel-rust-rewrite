// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of the kernel CRC8 library functions.
//!
//! This is a semantic port of the Broadcom ISC-licensed implementation historically present in
//! `lib/crc/crc8.c`. The externally visible C ABI is preserved through `#[export]` functions,
//! while the table-generation and checksum logic itself is implemented in safe Rust.
//!
//! The raw-pointer boundary is unavoidable because existing C callers pass a table pointer and a
//! data pointer plus length. All unsafe operations are confined to constructing slices whose
//! validity is guaranteed by the documented C API contract.

use kernel::prelude::*;

const CRC8_TABLE_SIZE: usize = 256;
const CRC8_INIT_VALUE: u8 = 0xff;

type Crc8Table = [u8; CRC8_TABLE_SIZE];

fn crc8_populate_msb_impl(table: &mut Crc8Table, polynomial: u8) {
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

fn crc8_populate_lsb_impl(table: &mut Crc8Table, polynomial: u8) {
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

fn crc8_impl(table: &Crc8Table, data: &[u8], mut crc: u8) -> u8 {
    for byte in data {
        crc = table[(crc ^ byte) as usize];
    }
    crc
}

/// Fill `table` for `polynomial` in reverse bit order.
///
/// # Safety
///
/// `table` must be non-null, correctly aligned for `u8`, and valid for writing 256 bytes. The
/// memory must remain valid and exclusively writable for the duration of the call. These are the
/// same ownership and lifetime requirements as the historical C API; callers provide storage,
/// typically through `DECLARE_CRC8_TABLE`.
#[export]
pub unsafe extern "C" fn crc8_populate_msb(table: *mut u8, polynomial: u8) {
    // SAFETY: The caller guarantees that `table` points to a writable 256-byte table. Casting to
    // `[u8; 256]` is representation-correct because the table is a contiguous byte array. The
    // caller guarantees exclusive access for the duration of this call.
    let table = unsafe { &mut *(table as *mut Crc8Table) };
    crc8_populate_msb_impl(table, polynomial);
}

/// Fill `table` for `polynomial` in regular bit order.
///
/// # Safety
///
/// `table` must be non-null, correctly aligned for `u8`, and valid for writing 256 bytes. The
/// memory must remain valid and exclusively writable for the duration of the call. These are the
/// same ownership and lifetime requirements as the historical C API; callers provide storage,
/// typically through `DECLARE_CRC8_TABLE`.
#[export]
pub unsafe extern "C" fn crc8_populate_lsb(table: *mut u8, polynomial: u8) {
    // SAFETY: The caller guarantees that `table` points to a writable 256-byte table. Casting to
    // `[u8; 256]` is representation-correct because the table is a contiguous byte array. The
    // caller guarantees exclusive access for the duration of this call.
    let table = unsafe { &mut *(table as *mut Crc8Table) };
    crc8_populate_lsb_impl(table, polynomial);
}

/// Calculate or continue a CRC8 over `pdata` using a generated lookup table.
///
/// # Safety
///
/// `table` must point to an initialized 256-byte CRC8 table. `pdata` must be valid for reading
/// `nbytes` bytes, except that it may be null when `nbytes` is zero. Both memory regions must
/// remain valid and must not be mutated for the duration of the call. These requirements are the
/// Rust encoding of the historical C pointer/length contract.
#[export]
pub unsafe extern "C" fn crc8(table: *const u8, pdata: *const u8, nbytes: usize, crc: u8) -> u8 {
    // SAFETY: The caller guarantees that `table` points to an initialized 256-byte table. The
    // cast is representation-correct because the table is contiguous bytes.
    let table = unsafe { &*(table as *const Crc8Table) };
    let data = if nbytes == 0 {
        &[]
    } else {
        // SAFETY: The caller guarantees that `pdata` is valid for reading `nbytes` bytes and that
        // the memory is not mutated during this call. Zero-length buffers are handled above so
        // a null data pointer is never used to construct a slice.
        unsafe { core::slice::from_raw_parts(pdata, nbytes) }
    };
    crc8_impl(table, data, crc)
}

kernel::export_c_symbol!(crc8_populate_msb);
kernel::export_c_symbol!(crc8_populate_lsb);
kernel::export_c_symbol!(crc8);

struct Crc8Module;

impl kernel::Module for Crc8Module {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: Crc8Module,
    name: "crc8",
    authors: ["Broadcom Corporation", "Linux Rust migration contributors"],
    description: "CRC8 (by Williams, Ross N.) function implemented in Rust",
    license: "Dual BSD/GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(crc8_rust)]
mod tests {
    use super::*;

    const SEQUENCE: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0xfe, 0xff];

    #[test]
    fn msb_matches_linux_reference_vectors() {
        let mut table: Crc8Table = [0; CRC8_TABLE_SIZE];
        crc8_populate_msb_impl(&mut table, 0xd5);
        assert_eq!([table[1], table[2], table[255]], [0xd5, 0x7f, 0xf9]);
        assert_eq!(crc8_impl(&table, &[], CRC8_INIT_VALUE), CRC8_INIT_VALUE);
        assert_eq!(crc8_impl(&table, &SEQUENCE, CRC8_INIT_VALUE), 0xd8);
        assert_eq!(crc8_impl(&table, b"a", CRC8_INIT_VALUE), 0x15);
        assert_eq!(crc8_impl(&table, &SEQUENCE, 0), 0x74);
    }

    #[test]
    fn lsb_matches_linux_reference_vectors() {
        let mut table: Crc8Table = [0; CRC8_TABLE_SIZE];
        crc8_populate_lsb_impl(&mut table, 0xab);
        assert_eq!([table[1], table[2], table[255]], [0xf7, 0xb9, 0x9f]);
        assert_eq!(crc8_impl(&table, &SEQUENCE, CRC8_INIT_VALUE), 0x17);
        assert_eq!(crc8_impl(&table, b"a", CRC8_INIT_VALUE), 0xe9);
    }

    #[test]
    fn crc_is_incremental() {
        let mut table: Crc8Table = [0; CRC8_TABLE_SIZE];
        crc8_populate_msb_impl(&mut table, 0xd5);
        let whole = crc8_impl(&table, &SEQUENCE, CRC8_INIT_VALUE);
        let first = crc8_impl(&table, &SEQUENCE[..5], CRC8_INIT_VALUE);
        let incremental = crc8_impl(&table, &SEQUENCE[5..], first);
        assert_eq!(whole, incremental);
    }

    #[test]
    fn ffi_accepts_null_data_for_zero_length() {
        let mut table: Crc8Table = [0; CRC8_TABLE_SIZE];
        crc8_populate_msb_impl(&mut table, 0xd5);
        // SAFETY: `table` is valid for 256 bytes and outlives the call. The data pointer is null,
        // which is permitted by the FFI contract only because the length is zero.
        let result = unsafe { crc8(table.as_ptr(), core::ptr::null(), 0, CRC8_INIT_VALUE) };
        assert_eq!(result, CRC8_INIT_VALUE);
    }
}

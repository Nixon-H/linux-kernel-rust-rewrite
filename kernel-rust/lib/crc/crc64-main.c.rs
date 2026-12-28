// SPDX-License-Identifier: GPL-2.0
//! lib/crc/crc64-main.c — CRC64 library functions — exact Rust port.
//!
//! Batch A (lib/crc). Config gates in the reference object: CONFIG_CRC64=m,
//! CONFIG_CRC_OPTIMIZATIONS and CONFIG_CRC64_ARCH are unset, so only the
//! generic ECMA-182 big-endian and reflected NVMe table-driven paths exist.
//! The architecture init/exit hooks are therefore absent. The pristine object
//! has no module init/exit machinery; .modinfo is emitted as one concatenated
//! static. The two 256-entry tables use the same generation algorithms as
//! lib/crc/gen_crc64table.c and are object-verified byte-for-byte.

#![allow(dead_code)]
#![allow(missing_docs)]
#![allow(non_upper_case_globals)]
#![allow(static_mut_refs)]

const CRC64_TABLE_SIZE: usize = 256;
const CRC64_ECMA182_POLY: u64 = 0x42f0e1eba9ea3693;
const CRC64_NVME_POLY: u64 = 0x9a6c9329ac4bc9b5;

#[repr(align(64))]
struct AlignedCrc64Table([u64; CRC64_TABLE_SIZE]);

const fn generate_crc64_table(polynomial: u64) -> [u64; CRC64_TABLE_SIZE] {
    let mut table = [0u64; CRC64_TABLE_SIZE];
    let mut i = 0usize;

    while i < CRC64_TABLE_SIZE {
        let mut crc = 0u64;
        let mut c = (i as u64) << 56;
        let mut j = 0usize;
        while j < 8 {
            if (crc ^ c) & 0x8000000000000000 != 0 {
                crc = (crc << 1) ^ polynomial;
            } else {
                crc <<= 1;
            }
            c <<= 1;
            j += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
}

const fn generate_reflected_crc64_table(polynomial: u64) -> [u64; CRC64_TABLE_SIZE] {
    let mut table = [0u64; CRC64_TABLE_SIZE];
    let mut i = 0usize;

    while i < CRC64_TABLE_SIZE {
        let mut crc = 0u64;
        let c = i as u64;
        let mut j = 0usize;
        while j < 8 {
            if (crc ^ (c >> j)) & 1 != 0 {
                crc = (crc >> 1) ^ polynomial;
            } else {
                crc >>= 1;
            }
            j += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
}

#[no_mangle]
static crc64table: AlignedCrc64Table =
    AlignedCrc64Table(generate_crc64_table(CRC64_ECMA182_POLY));
#[no_mangle]
static crc64nvmetable: AlignedCrc64Table =
    AlignedCrc64Table(generate_reflected_crc64_table(CRC64_NVME_POLY));

#[inline(always)]
unsafe fn crc64_be_generic(mut crc: u64, mut p: *const u8, mut len: usize) -> u64 {
    while len != 0 {
        len = len.wrapping_sub(1);
        // SAFETY: The caller supplies a pointer valid for the original `len` bytes. Each
        // iteration consumes one byte, so `p` is in bounds here and advancing it remains within
        // the buffer or at its one-past-the-end address. The high byte index is at most 255,
        // matching the table length exactly.
        unsafe {
            let byte = *p;
            crc = (crc << 8)
                ^ *crc64table
                    .0
                    .get_unchecked(((crc >> 56) ^ byte as u64) as usize);
            p = p.add(1);
        }
    }
    crc
}

#[inline(always)]
unsafe fn crc64_nvme_generic(mut crc: u64, mut p: *const u8, mut len: usize) -> u64 {
    while len != 0 {
        len = len.wrapping_sub(1);
        // SAFETY: The caller supplies a pointer valid for the original `len` bytes. Each
        // iteration consumes one byte, so `p` is in bounds here and advancing it remains within
        // the buffer or at its one-past-the-end address. The index is masked to at most 255,
        // matching the table length exactly.
        unsafe {
            let byte = *p;
            crc = (crc >> 8)
                ^ *crc64nvmetable
                    .0
                    .get_unchecked(((crc & 0xff) ^ byte as u64) as usize);
            p = p.add(1);
        }
    }
    crc
}

/// Calculate a bitwise big-endian ECMA-182 CRC64.
///
/// # Safety
///
/// `p` must be valid for reading `len` bytes and must not be mutated for the duration of the
/// call, exactly as required by the C pointer/length contract.
#[no_mangle]
pub unsafe extern "C" fn crc64_be(crc: u64, p: *const core::ffi::c_void, len: usize) -> u64 {
    // SAFETY: The caller of this FFI entry point guarantees the C pointer/length contract.
    unsafe { crc64_be_generic(crc, p as *const u8, len) }
}

/// Calculate a CRC64-NVME, including the initial and final bitwise inversion.
///
/// # Safety
///
/// `p` must be valid for reading `len` bytes and must not be mutated for the duration of the
/// call, exactly as required by the C pointer/length contract.
#[no_mangle]
pub unsafe extern "C" fn crc64_nvme(crc: u64, p: *const core::ffi::c_void, len: usize) -> u64 {
    // SAFETY: The caller of this FFI entry point guarantees the C pointer/length contract.
    let crc = unsafe { crc64_nvme_generic(!crc, p as *const u8, len) };
    !crc
}

kernel::export_c_symbol_gpl!(crc64_be);
kernel::export_c_symbol_gpl!(crc64_nvme);

// Exact concatenated .modinfo bytes from the pristine module object.
#[used]
#[link_section = ".modinfo"]
static MODINFO: [u8; 48] = *b"license=GPL\0description=CRC64 library functions\0";

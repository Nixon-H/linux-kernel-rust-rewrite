// SPDX-License-Identifier: GPL-2.0-only
//! lib/crc/crc32-main.c — CRC32 library functions — exact Rust port.
//!
//! Batch A (lib/crc). Config gates in the reference object: CONFIG_CRC32=y,
//! CONFIG_CRC_OPTIMIZATIONS and CONFIG_CRC32_ARCH are unset, so only the
//! generic little-endian, big-endian, and CRC32C table-driven paths exist.
//! Consequently crc32_optimizations and the architecture init/exit hooks are
//! absent. The pristine object has no module init/exit machinery; .modinfo is
//! emitted as one concatenated static. The three 256-entry tables are generated
//! with the same algorithms as lib/crc/gen_crc32table.c and are object-verified
//! byte-for-byte.

#![allow(dead_code)]
#![allow(missing_docs)]
#![allow(non_upper_case_globals)]
#![allow(static_mut_refs)]

const CRC32_TABLE_SIZE: usize = 256;
const CRC32_POLY_LE: u32 = 0xedb88320;
const CRC32_POLY_BE: u32 = 0x04c11db7;
const CRC32C_POLY_LE: u32 = 0x82f63b78;

#[repr(align(64))]
struct AlignedCrc32Table([u32; CRC32_TABLE_SIZE]);

const fn crc32init_le_generic(polynomial: u32) -> [u32; CRC32_TABLE_SIZE] {
    let mut table = [0u32; CRC32_TABLE_SIZE];
    let mut crc = 1u32;
    let mut i = 128usize;

    while i != 0 {
        crc = (crc >> 1) ^ if crc & 1 != 0 { polynomial } else { 0 };
        let mut j = 0usize;
        while j < CRC32_TABLE_SIZE {
            table[i + j] = crc ^ table[j];
            j += 2 * i;
        }
        i >>= 1;
    }
    table
}

const fn crc32init_be() -> [u32; CRC32_TABLE_SIZE] {
    let mut table = [0u32; CRC32_TABLE_SIZE];
    let mut crc = 0x80000000u32;
    let mut i = 1usize;

    while i < CRC32_TABLE_SIZE {
        crc = (crc << 1)
            ^ if crc & 0x80000000 != 0 {
                CRC32_POLY_BE
            } else {
                0
            };
        let mut j = 0usize;
        while j < i {
            table[i + j] = crc ^ table[j];
            j += 1;
        }
        i <<= 1;
    }
    table
}

#[no_mangle]
static crc32table_le: AlignedCrc32Table =
    AlignedCrc32Table(crc32init_le_generic(CRC32_POLY_LE));
#[no_mangle]
static crc32table_be: AlignedCrc32Table = AlignedCrc32Table(crc32init_be());
#[no_mangle]
static crc32ctable_le: AlignedCrc32Table =
    AlignedCrc32Table(crc32init_le_generic(CRC32C_POLY_LE));

#[inline(always)]
unsafe fn crc32_le_base(mut crc: u32, mut p: *const u8, mut len: usize) -> u32 {
    while len != 0 {
        len = len.wrapping_sub(1);
        // SAFETY: The caller supplies a pointer valid for the original `len` bytes. Each
        // iteration consumes one byte, so `p` is in bounds here and advancing it remains within
        // the buffer or at its one-past-the-end address. The index is masked to at most 255,
        // matching the table length exactly.
        unsafe {
            let byte = *p;
            crc = (crc >> 8)
                ^ *crc32table_le
                    .0
                    .get_unchecked(((crc & 0xff) ^ byte as u32) as usize);
            p = p.add(1);
        }
    }
    crc
}

#[inline(always)]
unsafe fn crc32_be_base(mut crc: u32, mut p: *const u8, mut len: usize) -> u32 {
    while len != 0 {
        len = len.wrapping_sub(1);
        // SAFETY: The caller supplies a pointer valid for the original `len` bytes. Each
        // iteration consumes one byte, so `p` is in bounds here and advancing it remains within
        // the buffer or at its one-past-the-end address. The high byte index is at most 255,
        // matching the table length exactly.
        unsafe {
            let byte = *p;
            crc = (crc << 8)
                ^ *crc32table_be
                    .0
                    .get_unchecked(((crc >> 24) ^ byte as u32) as usize);
            p = p.add(1);
        }
    }
    crc
}

#[inline(always)]
unsafe fn crc32c_base(mut crc: u32, mut p: *const u8, mut len: usize) -> u32 {
    while len != 0 {
        len = len.wrapping_sub(1);
        // SAFETY: The caller supplies a pointer valid for the original `len` bytes. Each
        // iteration consumes one byte, so `p` is in bounds here and advancing it remains within
        // the buffer or at its one-past-the-end address. The index is masked to at most 255,
        // matching the table length exactly.
        unsafe {
            let byte = *p;
            crc = (crc >> 8)
                ^ *crc32ctable_le
                    .0
                    .get_unchecked(((crc & 0xff) ^ byte as u32) as usize);
            p = p.add(1);
        }
    }
    crc
}

/// Compute or continue a least-significant-bit-first IEEE CRC-32.
///
/// # Safety
///
/// `p` must be valid for reading `len` bytes and must not be mutated for the duration of the
/// call, exactly as required by the C pointer/length contract.
#[no_mangle]
pub unsafe extern "C" fn crc32_le(crc: u32, p: *const core::ffi::c_void, len: usize) -> u32 {
    // SAFETY: The caller of this FFI entry point guarantees the C pointer/length contract.
    unsafe { crc32_le_base(crc, p as *const u8, len) }
}

/// Compute or continue a most-significant-bit-first IEEE CRC-32.
///
/// # Safety
///
/// `p` must be valid for reading `len` bytes and must not be mutated for the duration of the
/// call, exactly as required by the C pointer/length contract.
#[no_mangle]
pub unsafe extern "C" fn crc32_be(crc: u32, p: *const core::ffi::c_void, len: usize) -> u32 {
    // SAFETY: The caller of this FFI entry point guarantees the C pointer/length contract.
    unsafe { crc32_be_base(crc, p as *const u8, len) }
}

/// Compute or continue a CRC-32C.
///
/// # Safety
///
/// `p` must be valid for reading `len` bytes and must not be mutated for the duration of the
/// call, exactly as required by the C pointer/length contract.
#[no_mangle]
pub unsafe extern "C" fn crc32c(crc: u32, p: *const core::ffi::c_void, len: usize) -> u32 {
    // SAFETY: The caller of this FFI entry point guarantees the C pointer/length contract.
    unsafe { crc32c_base(crc, p as *const u8, len) }
}

kernel::export_c_symbol!(crc32_le);
kernel::export_c_symbol!(crc32_be);
kernel::export_c_symbol!(crc32c);

// Exact concatenated .modinfo bytes from the pristine built-in object.
#[used]
#[link_section = ".modinfo"]
static MODINFO: [u8; 85] = *b"crc32.license=GPL\0crc32.file=lib/crc/crc32\0crc32.description=CRC32 library functions\0";

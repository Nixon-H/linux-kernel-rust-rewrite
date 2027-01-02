// SPDX-License-Identifier: GPL-2.0

//! Genuine source-level Rust port of Linux 7.3.7 `fs/fs_dirent.c`.

use kernel::bindings;
use kernel::ffi::{c_uchar, c_uint};
use kernel::prelude::*;

const FT_REG_FILE: u8 = 1;
const FT_DIR: u8 = 2;
const FT_CHRDEV: u8 = 3;
const FT_BLKDEV: u8 = 4;
const FT_FIFO: u8 = 5;
const FT_SOCK: u8 = 6;
const FT_SYMLINK: u8 = 7;
const FT_MAX: usize = 8;

const DT_UNKNOWN: u8 = 0;
const DT_FIFO: u8 = 1;
const DT_CHR: u8 = 2;
const DT_DIR: u8 = 4;
const DT_BLK: u8 = 6;
const DT_REG: u8 = 8;
const DT_LNK: u8 = 10;
const DT_SOCK: u8 = 12;
const DT_MAX: usize = 16;
const S_DT_SHIFT: u32 = 12;
const S_IFMT: u32 = 0o170000;

#[no_mangle]
#[allow(non_upper_case_globals)]
static fs_dtype_by_ftype: [u8; FT_MAX] = [
    DT_UNKNOWN, DT_REG, DT_DIR, DT_CHR, DT_BLK, DT_FIFO, DT_SOCK, DT_LNK,
];

#[no_mangle]
#[allow(non_upper_case_globals)]
static fs_ftype_by_dtype: [u8; DT_MAX] = [
    0,
    FT_FIFO,
    FT_CHRDEV,
    0,
    FT_DIR,
    0,
    FT_BLKDEV,
    0,
    FT_REG_FILE,
    0,
    FT_SYMLINK,
    0,
    FT_SOCK,
    0,
    0,
    0,
];

/// Upstream `unsigned char fs_ftype_to_dtype(unsigned int filetype)`.
///
/// # Safety
///
/// Pure value conversion with no pointer preconditions.
#[export]
pub unsafe extern "C" fn fs_ftype_to_dtype(filetype: c_uint) -> c_uchar {
    if filetype as usize >= FT_MAX {
        return DT_UNKNOWN;
    }
    // SAFETY: the index was range-checked above.
    unsafe { *fs_dtype_by_ftype.get_unchecked(filetype as usize) }
}

/// Upstream `unsigned char fs_umode_to_ftype(umode_t mode)`.
///
/// # Safety
///
/// Pure value conversion with no pointer preconditions.
#[export]
pub unsafe extern "C" fn fs_umode_to_ftype(mode: bindings::umode_t) -> c_uchar {
    let idx = ((mode as u32 & S_IFMT) >> S_DT_SHIFT) as usize;
    // SAFETY: S_DT(mode) is inherently within DT_MAX.
    unsafe { *fs_ftype_by_dtype.get_unchecked(idx) }
}

/// Upstream `unsigned char fs_umode_to_dtype(umode_t mode)`.
///
/// # Safety
///
/// Pure value conversion with no pointer preconditions.
#[export]
pub unsafe extern "C" fn fs_umode_to_dtype(mode: bindings::umode_t) -> c_uchar {
    // SAFETY: pure composition of the two conversions above.
    unsafe { fs_ftype_to_dtype(fs_umode_to_ftype(mode) as c_uint) }
}

kernel::export_c_symbol_gpl!(fs_ftype_to_dtype);
kernel::export_c_symbol_gpl!(fs_umode_to_ftype);
kernel::export_c_symbol_gpl!(fs_umode_to_dtype);

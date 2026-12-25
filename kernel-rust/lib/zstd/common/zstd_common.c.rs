// SPDX-License-Identifier: GPL-2.0+ OR BSD-3-Clause
//! Object-verified transcription of Linux 7.3.7 `lib/zstd/common/zstd_common.c` (batch C).
//!
//! Verified configuration: `DEBUGLEVEL=0`, `ZSTD_STRIP_ERROR_STRINGS` undefined, x86-64
//! `size_t` width.  Error strings are supplied by the sibling `error_private` object; only
//! `ERR_getErrorString` is intentionally undefined here.

use core::ffi::{c_char, c_int, c_uint};

const ZSTD_VERSION_NUMBER: c_uint = 10507; // 1.5.7: 1*100*100 + 5*100 + 7
const ZSTD_ERROR_MAX_CODE_SIZE: usize = 0usize.wrapping_sub(120);

unsafe extern "C" {
    fn ERR_getErrorString(code: c_int) -> *const c_char;
}

#[inline(always)]
fn err_is_error(code: usize) -> bool {
    code > ZSTD_ERROR_MAX_CODE_SIZE
}

#[inline(always)]
fn err_get_error_code(code: usize) -> c_int {
    if !err_is_error(code) {
        return 0;
    }
    0usize.wrapping_sub(code) as c_int
}

/// Return the zstd library version number, encoded as upstream `ZSTD_VERSION_NUMBER`.
///
/// This function has no pointer, lifetime, aliasing, or concurrency requirements.
#[no_mangle]
pub unsafe extern "C" fn ZSTD_versionNumber() -> c_uint {
    ZSTD_VERSION_NUMBER
}

/// Return a pointer to the immutable upstream zstd version string (`"1.5.7"`).
///
/// This function has no caller-imposed safety requirements; the returned string is immutable
/// and has static lifetime.
#[no_mangle]
pub unsafe extern "C" fn ZSTD_versionString() -> *const c_char {
    b"1.5.7\0".as_ptr().cast::<c_char>()
}

/// Report whether a zstd result word encodes an error.
///
/// This function has no pointer, lifetime, aliasing, or concurrency requirements.
#[no_mangle]
pub unsafe extern "C" fn ZSTD_isError(code: usize) -> c_uint {
    c_uint::from(err_is_error(code))
}

/// Return the error string corresponding to a zstd result word.
///
/// This function has no caller-imposed safety requirements; the returned string is immutable
/// and has static lifetime.
#[no_mangle]
pub unsafe extern "C" fn ZSTD_getErrorName(code: usize) -> *const c_char {
    // SAFETY: the translated enum value is exactly the argument contract of `ERR_getErrorString`.
    unsafe { ERR_getErrorString(err_get_error_code(code)) }
}

/// Convert a zstd result word to its positive `ZSTD_ErrorCode` value, or zero for non-errors.
///
/// This function has no pointer, lifetime, aliasing, or concurrency requirements.
#[no_mangle]
pub unsafe extern "C" fn ZSTD_getErrorCode(code: usize) -> c_int {
    err_get_error_code(code)
}

/// Return the error string corresponding to a positive `ZSTD_ErrorCode` value.
///
/// This function has no caller-imposed safety requirements; the returned string is immutable
/// and has static lifetime.
#[no_mangle]
pub unsafe extern "C" fn ZSTD_getErrorString(code: c_int) -> *const c_char {
    // SAFETY: the argument is forwarded unchanged under the exact upstream prototype.
    unsafe { ERR_getErrorString(code) }
}

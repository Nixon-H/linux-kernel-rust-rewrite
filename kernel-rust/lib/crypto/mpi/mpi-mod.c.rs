// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of lib/crypto/mpi/mpi-mod.c.

#![allow(missing_docs)]

use core::ffi::c_void;
use kernel::ffi::c_int;

extern "C" {
    fn mpi_fdiv_r(rem: *mut c_void, dividend: *mut c_void, divisor: *mut c_void) -> c_int;
}

#[no_mangle]
pub unsafe extern "C" fn mpi_mod(
    rem: *mut c_void,
    dividend: *mut c_void,
    divisor: *mut c_void,
) -> c_int {
    unsafe { mpi_fdiv_r(rem, dividend, divisor) }
}

// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of drivers/firmware/efi/libstub/systable.c.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::c_void;

#[no_mangle]
pub static mut efi_system_table: *const c_void = core::ptr::null();

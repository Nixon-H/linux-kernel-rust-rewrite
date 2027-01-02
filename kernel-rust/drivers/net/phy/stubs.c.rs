// SPDX-License-Identifier: GPL-2.0+
//! Source-level Rust implementation of drivers/net/phy/stubs.c.

#![allow(missing_docs)]

use core::ffi::c_void;

#[no_mangle]
pub static mut phylib_stubs: *const c_void = core::ptr::null();

kernel::export_c_symbol_gpl!(phylib_stubs);

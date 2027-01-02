// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of net/dsa/stubs.c.

#![allow(missing_docs)]

use core::ffi::c_void;

#[no_mangle]
pub static mut dsa_stubs: *const c_void = core::ptr::null();

kernel::export_c_symbol_gpl!(dsa_stubs);

// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of lib/debug_locks.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::sync::atomic::{AtomicI32, Ordering};
use kernel::ffi::c_int;

#[no_mangle]
pub static mut debug_locks: c_int = 1;

#[no_mangle]
#[link_section = ".data..read_mostly"]
pub static mut debug_locks_silent: c_int = 0;

extern "C" {
    fn console_verbose();
}

#[no_mangle]
pub unsafe extern "C" fn debug_locks_off() -> c_int {
    if debug_locks != 0 && AtomicI32::from_ptr(&raw mut debug_locks).swap(0, Ordering::SeqCst) != 0 {
        if debug_locks_silent == 0 {
            console_verbose();
            return 1;
        }
    }
    0
}

kernel::export_c_symbol_gpl!(debug_locks);
kernel::export_c_symbol_gpl!(debug_locks_silent);
kernel::export_c_symbol_gpl!(debug_locks_off);

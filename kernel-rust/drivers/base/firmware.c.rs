// SPDX-License-Identifier: GPL-2.0

//! Genuine source-level Rust port of Linux 7.3.7 `drivers/base/firmware.c`.

use core::ffi::{c_int, c_char};
use core::ptr;
use kernel::bindings;
use kernel::prelude::*;

/// Global firmware kobject exported to the kernel.
#[no_mangle]
pub static mut firmware_kobj: *mut bindings::kobject = ptr::null_mut();

extern "C" {
    fn kobject_create_and_add(name: *const c_char, parent: *mut bindings::kobject)
        -> *mut bindings::kobject;
}

/// Initialise the firmware subsystem kobject.
///
/// # Safety
///
/// Called once during early driver-model initialisation.
#[export]
pub unsafe extern "C" fn firmware_init() -> c_int {
    // SAFETY: static NUL-terminated C string and valid parent `NULL` as upstream.
    let kobj = unsafe { kobject_create_and_add(b"firmware\0".as_ptr() as *const c_char, ptr::null_mut()) };
    // SAFETY: single-threaded early init stores the pointer once.
    unsafe { firmware_kobj = kobj };
    if kobj.is_null() {
        return -12;
    }
    0
}

kernel::export_c_symbol_gpl!(firmware_kobj);

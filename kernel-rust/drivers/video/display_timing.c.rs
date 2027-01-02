// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of drivers/video/display_timing.c.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::c_void;
use kernel::bindings;

#[repr(C)]
pub struct DisplayTimings {
    pub num_timings: u32,
    pub native_mode: u32,
    pub timings: *mut *mut c_void,
}

#[no_mangle]
pub unsafe extern "C" fn display_timings_release(disp: *mut DisplayTimings) {
    if !(*disp).timings.is_null() {
        let num = (*disp).num_timings;
        let mut i = 0;
        while i < num {
            bindings::kfree(*(*disp).timings.add(i as usize) as *const c_void);
            i += 1;
        }
        bindings::kfree((*disp).timings as *const c_void);
    }
    bindings::kfree(disp as *const c_void);
}

kernel::export_c_symbol_gpl!(display_timings_release);

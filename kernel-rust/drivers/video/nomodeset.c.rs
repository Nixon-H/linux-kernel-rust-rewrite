// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of drivers/video/nomodeset.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(non_upper_case_globals)]

use kernel::ffi::{c_char, c_int};

static mut VIDEO_NOMODESET: bool = false;

extern "C" {
    fn _printk(fmt: *const c_char, ...);
}

#[no_mangle]
pub unsafe extern "C" fn video_firmware_drivers_only() -> bool {
    VIDEO_NOMODESET
}

#[link_section = ".init.text"]
unsafe extern "C" fn disable_modeset(_str: *mut c_char) -> c_int {
    VIDEO_NOMODESET = true;
    _printk(
        b"Booted with the nomodeset parameter. Only the system framebuffer will be available\n\0"
            .as_ptr() as *const c_char,
    );
    1
}

#[repr(C)]
pub struct ObsKernelParam {
    str_: *const c_char,
    setup_func: Option<unsafe extern "C" fn(*mut c_char) -> c_int>,
    early: c_int,
}
unsafe impl Sync for ObsKernelParam {}

#[used]
#[link_section = ".init.rodata"]
static __setup_str_disable_modeset: [u8; 10] = *b"nomodeset\0";

#[used]
#[no_mangle]
#[link_section = ".init.setup"]
static __setup_disable_modeset: ObsKernelParam = ObsKernelParam {
    str_: __setup_str_disable_modeset.as_ptr() as *const c_char,
    setup_func: Some(disable_modeset),
    early: 0,
};

kernel::export_c_symbol!(video_firmware_drivers_only);

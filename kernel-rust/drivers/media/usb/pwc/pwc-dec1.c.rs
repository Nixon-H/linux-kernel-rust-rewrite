// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of drivers/media/usb/pwc/pwc-dec1.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::c_uchar;

#[repr(C)]
pub struct PwcDevice {
    _before_release: [u8; 0xce4],
    release: u32,
    _before_dec1: [u8; 0x80],
    dec1_version: u32,
}

#[no_mangle]
pub unsafe extern "C" fn pwc_dec1_init(pdev: *mut PwcDevice, _cmd: *const c_uchar) {
    let pdev = &mut *pdev;
    pdev.dec1_version = pdev.release;
}

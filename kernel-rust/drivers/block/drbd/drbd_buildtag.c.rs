// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of drivers/block/drbd/drbd_buildtag.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::c_char;

static mut BUILDTAG: [u8; 38] = [
    0x00, b'u', b'i', b'l', b't', b'-', b'i', b'n', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

#[no_mangle]
pub unsafe extern "C" fn drbd_buildtag() -> *const c_char {
    let tag = core::ptr::addr_of_mut!(BUILDTAG) as *mut u8;
    if *tag == 0 {
        *tag = b'b';
    }
    tag as *const c_char
}

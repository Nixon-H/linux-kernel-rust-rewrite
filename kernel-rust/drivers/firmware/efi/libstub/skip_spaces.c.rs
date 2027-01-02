// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of drivers/firmware/efi/libstub/skip_spaces.c.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ptr;
use kernel::bindings;
use kernel::ffi::c_char;

const SPACE_MASK: u8 = 0x20;

#[inline(always)]
unsafe fn is_space(c: c_char) -> bool {
    let table = ptr::addr_of!(bindings::_ctype) as *const u8;
    (ptr::read(table.add(c as u8 as usize)) & SPACE_MASK) != 0
}

#[no_mangle]
pub unsafe extern "C" fn skip_spaces(mut str_: *const c_char) -> *mut c_char {
    while is_space(*str_) {
        str_ = str_.add(1);
    }
    str_ as *mut c_char
}

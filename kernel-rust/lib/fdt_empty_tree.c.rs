// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of lib/fdt_empty_tree.c.
#![allow(unsafe_op_in_unsafe_fn)]

#![allow(missing_docs)]

use core::ffi::{c_char, c_int, c_void};

unsafe extern "C" {
    fn fdt_create(buf: *mut c_void, bufsize: c_int) -> c_int;
    fn fdt_finish_reservemap(buf: *mut c_void) -> c_int;
    fn fdt_begin_node(buf: *mut c_void, name: *const c_char) -> c_int;
    fn fdt_end_node(buf: *mut c_void) -> c_int;
    fn fdt_finish(buf: *mut c_void) -> c_int;
    fn fdt_open_into(buf: *mut c_void, dest: *mut c_void, bufsize: c_int) -> c_int;
}

#[no_mangle]
pub unsafe extern "C" fn fdt_create_empty_tree(buf: *mut c_void, bufsize: c_int) -> c_int {
    let mut err = fdt_create(buf, bufsize);
    if err != 0 {
        return err;
    }
    err = fdt_finish_reservemap(buf);
    if err != 0 {
        return err;
    }
    err = fdt_begin_node(buf, b"\0".as_ptr() as *const c_char);
    if err != 0 {
        return err;
    }
    err = fdt_end_node(buf);
    if err != 0 {
        return err;
    }
    err = fdt_finish(buf);
    if err != 0 {
        return err;
    }
    fdt_open_into(buf, buf, bufsize)
}

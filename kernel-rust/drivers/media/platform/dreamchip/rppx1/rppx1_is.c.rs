// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of drivers/media/platform/dreamchip/rppx1/rppx1_is.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_int, c_void};

unsafe extern "C" {
    fn rpp_module_read(module: *mut c_void, offset: u32) -> u32;
    fn rpp_module_write(module: *mut c_void, offset: u32, value: u32);
}

#[repr(C)]
pub struct V4l2MbusFramefmt {
    width: u32,
    height: u32,
}

#[repr(C)]
pub struct RppModuleOps {
    probe: Option<unsafe extern "C" fn(module: *mut c_void) -> c_int>,
    start: Option<unsafe extern "C" fn(module: *mut c_void, fmt: *const V4l2MbusFramefmt) -> c_int>,
    fill_params: *const c_void,
    fill_stats: *const c_void,
}

unsafe impl Sync for RppModuleOps {}

unsafe extern "C" fn rppx1_is_probe(module: *mut c_void) -> c_int {
    if rpp_module_read(module, 0) != 1 {
        return -22;
    }
    0
}

unsafe extern "C" fn rppx1_is_start(module: *mut c_void, fmt: *const V4l2MbusFramefmt) -> c_int {
    let fmt = &*fmt;
    rpp_module_write(module, 0x08, 0);
    rpp_module_write(module, 0x0c, 0);
    rpp_module_write(module, 0x10, fmt.width);
    rpp_module_write(module, 0x14, fmt.height);
    0
}

#[no_mangle]
pub static rppx1_is_ops: RppModuleOps = RppModuleOps {
    probe: Some(rppx1_is_probe),
    start: Some(rppx1_is_start),
    fill_params: core::ptr::null(),
    fill_stats: core::ptr::null(),
};

// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of drivers/media/platform/dreamchip/rppx1/rppx1_rmapmeas.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_int, c_void};

unsafe extern "C" {
    fn rpp_module_read(module: *mut c_void, offset: u32) -> u32;
}

#[repr(C)]
pub struct RppModuleOps {
    probe: Option<unsafe extern "C" fn(module: *mut c_void) -> c_int>,
    start: *const c_void,
    fill_params: *const c_void,
    fill_stats: *const c_void,
}

unsafe impl Sync for RppModuleOps {}

unsafe extern "C" fn rppx1_rmapmeas_probe(module: *mut c_void) -> c_int {
    if rpp_module_read(module, 0) != 3 {
        return -22;
    }
    0
}

#[no_mangle]
pub static rppx1_rmapmeas_ops: RppModuleOps = RppModuleOps {
    probe: Some(rppx1_rmapmeas_probe),
    start: core::ptr::null(),
    fill_params: core::ptr::null(),
    fill_stats: core::ptr::null(),
};

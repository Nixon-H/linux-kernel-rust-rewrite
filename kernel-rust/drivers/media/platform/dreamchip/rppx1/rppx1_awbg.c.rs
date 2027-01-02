// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of drivers/media/platform/dreamchip/rppx1/rppx1_awbg.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_int, c_void};

unsafe extern "C" {
    fn rpp_module_read(module: *mut c_void, offset: u32) -> u32;
}

type RppRegWrite = unsafe extern "C" fn(priv_: *mut c_void, addr: u32, value: u32);

#[repr(C)]
pub struct RppModule {
    _pad0: [u8; 8],
    base: u32,
}

#[repr(C)]
pub struct RppAwbgParams {
    flags: u32,
    _pad0: u32,
    gain_red: u32,
    gain_green_r: u32,
    gain_blue: u32,
    gain_green_b: u32,
}

#[repr(C)]
pub struct RppModuleOps {
    probe: Option<unsafe extern "C" fn(module: *mut c_void) -> c_int>,
    start: *const c_void,
    fill_params: Option<
        unsafe extern "C" fn(
            module: *mut RppModule,
            block: *const RppAwbgParams,
            write: RppRegWrite,
            priv_: *mut c_void,
        ) -> c_int,
    >,
    fill_stats: *const c_void,
}

unsafe impl Sync for RppModuleOps {}

unsafe extern "C" fn rppx1_awbg_probe(module: *mut c_void) -> c_int {
    if rpp_module_read(module, 0) != 3 {
        return -22;
    }
    0
}

unsafe extern "C" fn rppx1_awbg_fill_params(
    module: *mut RppModule,
    block: *const RppAwbgParams,
    write: RppRegWrite,
    priv_: *mut c_void,
) -> c_int {
    let module = &*module;
    let cfg = &*block;
    if cfg.flags & (1 << 16) != 0 {
        write(priv_, module.base.wrapping_add(0x04), 0);
        return 0;
    }
    write(priv_, module.base.wrapping_add(0x08), cfg.gain_green_r);
    write(priv_, module.base.wrapping_add(0x0c), cfg.gain_green_b);
    write(priv_, module.base.wrapping_add(0x10), cfg.gain_red);
    write(priv_, module.base.wrapping_add(0x14), cfg.gain_blue);
    write(priv_, module.base.wrapping_add(0x04), 1);
    0
}

#[no_mangle]
pub static rppx1_awbg_ops: RppModuleOps = RppModuleOps {
    probe: Some(rppx1_awbg_probe),
    start: core::ptr::null(),
    fill_params: Some(rppx1_awbg_fill_params),
    fill_stats: core::ptr::null(),
};

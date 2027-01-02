// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of drivers/net/ethernet/mediatek/mtk_wed_ops.c.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::c_void;

#[no_mangle]
pub static mut mtk_soc_wed_ops: *const c_void = core::ptr::null();

kernel::export_c_symbol_gpl!(mtk_soc_wed_ops);

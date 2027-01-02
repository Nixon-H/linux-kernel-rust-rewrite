// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of drivers/virtio/virtio_anchor.c.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::c_void;

#[no_mangle]
pub unsafe extern "C" fn virtio_require_restricted_mem_acc(
    _dev: *mut c_void,
) -> bool {
    true
}

unsafe extern "C" fn virtio_no_restricted_mem_acc(
    _dev: *mut c_void,
) -> bool {
    false
}

#[no_mangle]
pub static mut virtio_check_mem_acc_cb:
    Option<unsafe extern "C" fn(*mut c_void) -> bool> =
    Some(virtio_no_restricted_mem_acc);

kernel::export_c_symbol_gpl!(virtio_require_restricted_mem_acc);
kernel::export_c_symbol_gpl!(virtio_check_mem_acc_cb);

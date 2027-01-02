// SPDX-License-Identifier: MIT
//! Source-level Rust implementation of drivers/gpu/drm/i915/display/intel_display_conversion.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::c_void;

#[repr(C)]
pub struct IntelGenericDevice {
    _drm: [u8; 0x610],
    display: *mut c_void,
}

#[no_mangle]
pub unsafe extern "C" fn __drm_to_display(drm: *mut c_void) -> *mut c_void {
    let device = drm as *mut IntelGenericDevice;
    (*device).display
}

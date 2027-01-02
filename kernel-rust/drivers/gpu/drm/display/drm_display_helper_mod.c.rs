// SPDX-License-Identifier: MIT
//! Source-level Rust implementation of drivers/gpu/drm/display/drm_display_helper_mod.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

#[inline(always)]
unsafe fn drm_dp_aux_dev_init() -> i32 {
    0
}

#[inline(always)]
unsafe fn drm_dp_aux_dev_exit() {}

#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn drm_display_helper_module_init() -> i32 {
    drm_dp_aux_dev_init()
}

#[no_mangle]
#[link_section = ".exit.text"]
pub unsafe extern "C" fn drm_display_helper_module_exit() {
    drm_dp_aux_dev_exit();
}

core::arch::global_asm!(
    ".pushsection .initcall6.init,\"a\"",
    ".balign 4",
    ".long drm_display_helper_module_init - .",
    ".popsection",
);

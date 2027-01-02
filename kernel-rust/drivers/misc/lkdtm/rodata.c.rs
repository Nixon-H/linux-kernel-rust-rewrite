// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of drivers/misc/lkdtm/rodata.c.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(unsafe_op_in_unsafe_fn)]

#[no_mangle]
#[link_section = ".noinstr.text"]
pub unsafe extern "C" fn lkdtm_rodata_do_nothing() {}

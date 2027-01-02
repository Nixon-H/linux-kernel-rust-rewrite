// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of lib/irq_regs.c.

#![allow(missing_docs)]

#[no_mangle]
#[link_section = ".data..percpu"]
static mut __irq_regs: *mut core::ffi::c_void = core::ptr::null_mut();

kernel::export_c_symbol!(__irq_regs);

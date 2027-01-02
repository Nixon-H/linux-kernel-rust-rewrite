// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of drivers/clk/bcm/clk-hr2.c.

#![allow(missing_docs)]
#![allow(dead_code)]
#![allow(non_upper_case_globals)]
#![allow(unsafe_op_in_unsafe_fn)]

#[cfg(CONFIG_CLK_BCM_HR2)]
use core::ffi::c_void;

#[cfg(CONFIG_CLK_BCM_HR2)]
extern "C" {
    fn iproc_armpll_setup(node: *mut c_void);
}

#[cfg(CONFIG_CLK_BCM_HR2)]
#[no_mangle]
#[link_section = ".init.text"]
unsafe extern "C" fn hr2_armpll_init(node: *mut c_void) {
    iproc_armpll_setup(node);
}

#[cfg(CONFIG_CLK_BCM_HR2)]
core::arch::global_asm!(
    ".pushsection __clk_of_table,\"a\",@progbits",
    ".p2align 3",
    ".type __of_table_hr2_armpll,@object",
    "__of_table_hr2_armpll:",
    ".size __of_table_hr2_armpll,0xc8",
    ".zero 0x40",
    ".asciz \"brcm,hr2-armpll\"",
    ".zero 0x40",
    ".quad 0",
    ".reloc 0xc0,R_X86_64_64,hr2_armpll_init",
    ".popsection",
);

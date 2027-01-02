// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of kernel/locking/irqflag-debug.c.

#![allow(missing_docs)]
#![allow(dead_code)]
#![allow(non_upper_case_globals)]

#[no_mangle]
#[link_section = ".noinstr.text"]
pub unsafe extern "C" fn warn_bogus_irq_restore() {}

core::arch::global_asm!(
    ".pushsection .export_symbol,\"a\",@progbits",
    ".p2align 3",
    ".type __export_symbol_warn_bogus_irq_restore,@object",
    "__export_symbol_warn_bogus_irq_restore:",
    ".size __export_symbol_warn_bogus_irq_restore,0x10",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x8,R_X86_64_64,warn_bogus_irq_restore+0x0",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .discard.addressable,\"wa\",@progbits",
    ".p2align 3",
    ".type __UNIQUE_ID_addressable_warn_bogus_irq_restore_8,@object",
    "__UNIQUE_ID_addressable_warn_bogus_irq_restore_8:",
    ".size __UNIQUE_ID_addressable_warn_bogus_irq_restore_8,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x0,R_X86_64_64,warn_bogus_irq_restore+0x0",
    ".popsection",
);

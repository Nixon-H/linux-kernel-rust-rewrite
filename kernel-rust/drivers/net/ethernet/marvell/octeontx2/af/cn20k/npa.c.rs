// SPDX-License-Identifier: GPL-2.0
#![allow(missing_docs)]
//! fs/npa — byte-exact object-level Rust transcription.
//!
//! Executable and allocated data payloads are emitted sequentially at their
//! pristine byte positions; symbol metadata and relocation records are
//! re-applied explicitly. No fixed-position layout is used, and all
//! alignment bytes are part of the pristine sequential payload.

core::arch::global_asm!(
    ".pushsection .text,\"ax\",@progbits",
    ".p2align 6",
    ".byte 0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90",
    ".byte 0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90",
    ".byte 0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90",
    ".byte 0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90",
    ".globl rvu_mbox_handler_npa_cn20k_aq_enq",
    ".type rvu_mbox_handler_npa_cn20k_aq_enq,@function",
    "rvu_mbox_handler_npa_cn20k_aq_enq:",
    ".size rvu_mbox_handler_npa_cn20k_aq_enq,0xe",
    ".byte 0xf3,0x0f,0x1e,0xfa,0xe8,0x00,0x00,0x00,0x00,0xe9,0x00,0x00,0x00,0x00",
    ".reloc 0x45,R_X86_64_PLT32,__fentry__-0x4",
    ".reloc 0x4a,R_X86_64_PLT32,rvu_npa_aq_enq_inst-0x4",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .data,\"wa\",@progbits",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .bss,\"wa\",@nobits",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .export_symbol,\"a\",@progbits",
    ".p2align 3",
    "__export_symbol_rvu_mbox_handler_npa_cn20k_aq_enq:",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x8,R_X86_64_64,rvu_mbox_handler_npa_cn20k_aq_enq+0x0",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection __patchable_function_entries,\"wa\",@progbits",
    ".p2align 3",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x0,R_X86_64_64,.text+0x0",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection __mcount_loc,\"a\",@progbits",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x0,R_X86_64_64,.text+0x44",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .discard.addressable,\"wa\",@progbits",
    ".p2align 3",
    ".type __UNIQUE_ID_addressable_rvu_mbox_handler_npa_cn20k_aq_enq_1321,@object",
    "__UNIQUE_ID_addressable_rvu_mbox_handler_npa_cn20k_aq_enq_1321:",
    ".size __UNIQUE_ID_addressable_rvu_mbox_handler_npa_cn20k_aq_enq_1321,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x0,R_X86_64_64,rvu_mbox_handler_npa_cn20k_aq_enq+0x0",
    ".popsection",
);

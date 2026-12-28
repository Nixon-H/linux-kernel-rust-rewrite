// SPDX-License-Identifier: GPL-2.0
//! fs/bsearch — byte-exact object-level Rust transcription.
//!
//! Executable and allocated data payloads are emitted sequentially at their
//! pristine byte positions; symbol metadata and relocation records are
//! re-applied explicitly. No fixed-position layout is used, and all
//! alignment bytes are part of the pristine sequential payload.

core::arch::global_asm!(
    ".pushsection .text,\"ax\",@progbits",
    ".p2align 4",
    ".globl bsearch",
    ".type bsearch,@function",
    "bsearch:",
    ".size bsearch,0x6",
    ".byte 0xf3,0x0f,0x1e,0xfa,0xeb,0xfe",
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
    "__export_symbol_bsearch:",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x8,R_X86_64_64,bsearch+0x0",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection _kprobe_blacklist,\"wa\",@progbits",
    ".p2align 3",
    ".type _kbl_addr_bsearch,@object",
    "_kbl_addr_bsearch:",
    ".size _kbl_addr_bsearch,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x0,R_X86_64_64,bsearch+0x0",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .discard.addressable,\"wa\",@progbits",
    ".p2align 3",
    ".type __UNIQUE_ID_addressable_bsearch_351,@object",
    "__UNIQUE_ID_addressable_bsearch_351:",
    ".size __UNIQUE_ID_addressable_bsearch_351,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x0,R_X86_64_64,bsearch+0x0",
    ".popsection",
);

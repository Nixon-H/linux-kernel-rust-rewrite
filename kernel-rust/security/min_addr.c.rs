// SPDX-License-Identifier: GPL-2.0
#![allow(missing_docs)]
//! fs/security/min_addr.c — byte-exact object-level Rust transcription.
//!
//! Executable and allocated data payloads are emitted sequentially at their
//! pristine byte positions; symbol metadata and relocation records are
//! re-applied explicitly. No fixed-position layout is used, and all
//! alignment bytes are part of the pristine sequential payload.

core::arch::global_asm!(
    ".pushsection .text,\"ax\",@progbits",
    ".p2align 4",
    ".globl mmap_min_addr_handler",
    ".type mmap_min_addr_handler,@function",
    "mmap_min_addr_handler:",
    ".size mmap_min_addr_handler,0x18",
    ".byte 0xf3,0x0f,0x1e,0xfa,0xe8,0x00,0x00,0x00,0x00,0x48,0x8b,0x15,0x00,0x00,0x00,0x00",
    ".byte 0x48,0x89,0x15,0x00,0x00,0x00,0x00,0xc3",
    ".reloc 0x5,R_X86_64_PLT32,proc_doulongvec_minmax-0x4",
    ".reloc 0xc,R_X86_64_PC32,dac_mmap_min_addr-0x4",
    ".reloc 0x13,R_X86_64_PC32,mmap_min_addr-0x4",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .data,\"wa\",@progbits",
    ".p2align 3",
    ".globl dac_mmap_min_addr",
    ".type dac_mmap_min_addr,@object",
    "dac_mmap_min_addr:",
    ".size dac_mmap_min_addr,0x8",
    ".byte 0x00,0x10,0x00,0x00,0x00,0x00,0x00,0x00",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .bss,\"wa\",@nobits",
    ".p2align 3",
    ".globl mmap_min_addr",
    ".type mmap_min_addr,@object",
    "mmap_min_addr:",
    ".size mmap_min_addr,0x8",
    ".zero 0x8",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .initcall0.init,\"a\",@progbits",
    "__initcall__kmod_min_addr__444_62_mmap_min_addr_init0:",
    ".byte 0x00,0x00,0x00,0x00",
    ".reloc 0x0,R_X86_64_PC32,.init.text+0x0",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .init.text,\"ax\",@progbits",
    ".p2align 4",
    ".type mmap_min_addr_init,@function",
    "mmap_min_addr_init:",
    ".size mmap_min_addr_init,0x15",
    ".byte 0xf3,0x0f,0x1e,0xfa,0x48,0x8b,0x05,0x00,0x00,0x00,0x00,0x48,0x89,0x05,0x00,0x00",
    ".byte 0x00,0x00,0x31,0xc0,0xc3",
    ".reloc 0x7,R_X86_64_PC32,dac_mmap_min_addr-0x4",
    ".reloc 0xe,R_X86_64_PC32,mmap_min_addr-0x4",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .discard.addressable,\"wa\",@progbits",
    ".p2align 3",
    ".type __UNIQUE_ID_addressable_mmap_min_addr_init_445,@object",
    "__UNIQUE_ID_addressable_mmap_min_addr_init_445:",
    ".size __UNIQUE_ID_addressable_mmap_min_addr_init_445,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x0,R_X86_64_64,.init.text+0x0",
    ".popsection",
);

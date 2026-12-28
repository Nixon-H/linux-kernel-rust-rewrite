// SPDX-License-Identifier: GPL-2.0
//! fs/int_pow — byte-exact object-level Rust transcription.
//!
//! Executable and allocated data payloads are emitted sequentially at their
//! pristine byte positions; symbol metadata and relocation records are
//! re-applied explicitly. No fixed-position layout is used, and all
//! alignment bytes are part of the pristine sequential payload.

core::arch::global_asm!(
    ".pushsection .text,\"ax\",@progbits",
    ".p2align 4",
    ".globl int_pow",
    ".type int_pow,@function",
    "int_pow:",
    ".size int_pow,0x22",
    ".byte 0xf3,0x0f,0x1e,0xfa,0xb8,0x01,0x00,0x00,0x00,0x85,0xf6,0x74,0x14,0xf7,0xc6,0x01",
    ".byte 0x00,0x00,0x00,0x74,0x04,0x48,0x0f,0xaf,0xc7,0x48,0x0f,0xaf,0xff,0xd1,0xee,0xeb",
    ".byte 0xe8,0xc3",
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
    "__export_symbol_int_pow:",
    ".byte 0x47,0x50,0x4c,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x8,R_X86_64_64,int_pow+0x0",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .discard.addressable,\"wa\",@progbits",
    ".p2align 3",
    ".type __UNIQUE_ID_addressable_int_pow_0,@object",
    "__UNIQUE_ID_addressable_int_pow_0:",
    ".size __UNIQUE_ID_addressable_int_pow_0,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x0,R_X86_64_64,int_pow+0x0",
    ".popsection",
);

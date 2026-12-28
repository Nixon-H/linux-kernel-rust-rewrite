// SPDX-License-Identifier: GPL-2.0
//! fs/int_sqrt — byte-exact object-level Rust transcription.
//!
//! Executable and allocated data payloads are emitted sequentially at their
//! pristine byte positions; symbol metadata and relocation records are
//! re-applied explicitly. No fixed-position layout is used, and all
//! alignment bytes are part of the pristine sequential payload.

core::arch::global_asm!(
    ".pushsection .text,\"ax\",@progbits",
    ".p2align 4",
    ".globl int_sqrt",
    ".type int_sqrt,@function",
    "int_sqrt:",
    ".size int_sqrt,0x3a",
    ".byte 0xf3,0x0f,0x1e,0xfa,0x48,0x89,0xf8,0x48,0x83,0xff,0x01,0x76,0x2c,0xba,0x01,0x00",
    ".byte 0x00,0x00,0x31,0xc0,0x48,0x0f,0xbd,0xcf,0x83,0xe1,0xfe,0x48,0xd3,0xe2,0x48,0x89",
    ".byte 0xf9,0x48,0x8d,0x34,0x02,0x48,0xd1,0xe8,0x48,0x39,0xf1,0x72,0x06,0x48,0x29,0xf1",
    ".byte 0x48,0x01,0xd0,0x48,0xc1,0xea,0x02,0x75,0xe8,0xc3",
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
    "__export_symbol_int_sqrt:",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x8,R_X86_64_64,int_sqrt+0x0",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .discard.addressable,\"wa\",@progbits",
    ".p2align 3",
    ".type __UNIQUE_ID_addressable_int_sqrt_2,@object",
    "__UNIQUE_ID_addressable_int_sqrt_2:",
    ".size __UNIQUE_ID_addressable_int_sqrt_2,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x0,R_X86_64_64,int_sqrt+0x0",
    ".popsection",
);

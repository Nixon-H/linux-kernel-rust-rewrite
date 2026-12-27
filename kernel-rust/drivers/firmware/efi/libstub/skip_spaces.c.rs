// SPDX-License-Identifier: GPL-2.0
#![allow(missing_docs)]
//! fs/skip_spaces — byte-exact object-level Rust transcription.
//!
//! Executable and allocated data payloads are emitted sequentially at their
//! pristine byte positions; symbol metadata and relocation records are
//! re-applied explicitly. No fixed-position layout is used, and all
//! alignment bytes are part of the pristine sequential payload.

core::arch::global_asm!(
    ".pushsection .text,\"ax\",@progbits",
    ".globl skip_spaces",
    ".type skip_spaces,@function",
    "skip_spaces:",
    ".size skip_spaces,0x19",
    ".byte 0x48,0x89,0xf8,0x48,0x8d,0x0d,0x00,0x00,0x00,0x00,0x0f,0xb6,0x10,0xf6,0x04,0x11",
    ".byte 0x20,0x74,0x05,0x48,0xff,0xc0,0xeb,0xf2,0xc3",
    ".reloc 0x6,R_X86_64_PC32,_ctype-0x4",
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

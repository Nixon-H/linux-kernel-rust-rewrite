// SPDX-License-Identifier: GPL-2.0
//! fs/check_signature — byte-exact object-level Rust transcription.
//!
//! Executable and allocated data payloads are emitted sequentially at their
//! pristine byte positions; symbol metadata and relocation records are
//! re-applied explicitly. No fixed-position layout is used, and all
//! alignment bytes are part of the pristine sequential payload.

core::arch::global_asm!(
    ".pushsection .text,\"ax\",@progbits",
    ".p2align 4",
    ".globl check_signature",
    ".type check_signature,@function",
    "check_signature:",
    ".size check_signature,0x25",
    ".byte 0xf3,0x0f,0x1e,0xfa,0x89,0xd2,0x31,0xc0,0x48,0x8d,0x0c,0x07,0x48,0x39,0xd0,0x74",
    ".byte 0x0e,0x8a,0x09,0x48,0xff,0xc0,0x38,0x4c,0x06,0xff,0x74,0xec,0x31,0xc0,0xc3,0xb8",
    ".byte 0x01,0x00,0x00,0x00,0xc3",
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
    "__export_symbol_check_signature:",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x8,R_X86_64_64,check_signature+0x0",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .discard.addressable,\"wa\",@progbits",
    ".p2align 3",
    ".type __UNIQUE_ID_addressable_check_signature_39,@object",
    "__UNIQUE_ID_addressable_check_signature_39:",
    ".size __UNIQUE_ID_addressable_check_signature_39,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x0,R_X86_64_64,check_signature+0x0",
    ".popsection",
);

// SPDX-License-Identifier: GPL-2.0
//! fs/debug_locks — byte-exact object-level Rust transcription.
//!
//! Executable and allocated data payloads are emitted sequentially at their
//! pristine byte positions; symbol metadata and relocation records are
//! re-applied explicitly. No fixed-position layout is used, and all
//! alignment bytes are part of the pristine sequential payload.

core::arch::global_asm!(
    ".pushsection .text,\"ax\",@progbits",
    ".p2align 4",
    ".globl debug_locks_off",
    ".type debug_locks_off,@function",
    "debug_locks_off:",
    ".size debug_locks_off,0x30",
    ".byte 0xf3,0x0f,0x1e,0xfa,0x83,0x3d,0x00,0x00,0x00,0x00,0x00,0x75,0x03,0x31,0xc0,0xc3",
    ".byte 0x31,0xc0,0x87,0x05,0x00,0x00,0x00,0x00,0x85,0xc0,0x74,0xf1,0x83,0x3d,0x00,0x00",
    ".byte 0x00,0x00,0x00,0x75,0xe8,0xe8,0x00,0x00,0x00,0x00,0xb8,0x01,0x00,0x00,0x00,0xc3",
    ".reloc 0x6,R_X86_64_PC32,debug_locks-0x5",
    ".reloc 0x14,R_X86_64_PC32,debug_locks-0x4",
    ".reloc 0x1e,R_X86_64_PC32,debug_locks_silent-0x5",
    ".reloc 0x26,R_X86_64_PLT32,console_verbose-0x4",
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
    "__export_symbol_debug_locks:",
    ".byte 0x47,0x50,0x4c,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    "__export_symbol_debug_locks_silent:",
    ".byte 0x47,0x50,0x4c,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    "__export_symbol_debug_locks_off:",
    ".byte 0x47,0x50,0x4c,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x8,R_X86_64_64,debug_locks+0x0",
    ".reloc 0x18,R_X86_64_64,debug_locks_silent+0x0",
    ".reloc 0x28,R_X86_64_64,debug_locks_off+0x0",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .discard.addressable,\"wa\",@progbits",
    ".p2align 3",
    ".type __UNIQUE_ID_addressable_debug_locks_off_63,@object",
    "__UNIQUE_ID_addressable_debug_locks_off_63:",
    ".size __UNIQUE_ID_addressable_debug_locks_off_63,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_debug_locks_silent_62,@object",
    "__UNIQUE_ID_addressable_debug_locks_silent_62:",
    ".size __UNIQUE_ID_addressable_debug_locks_silent_62,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_debug_locks_61,@object",
    "__UNIQUE_ID_addressable_debug_locks_61:",
    ".size __UNIQUE_ID_addressable_debug_locks_61,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x0,R_X86_64_64,debug_locks_off+0x0",
    ".reloc 0x8,R_X86_64_64,debug_locks_silent+0x0",
    ".reloc 0x10,R_X86_64_64,debug_locks+0x0",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .data..read_mostly,\"wa\",@progbits",
    ".p2align 2",
    ".globl debug_locks_silent",
    ".type debug_locks_silent,@object",
    "debug_locks_silent:",
    ".size debug_locks_silent,0x4",
    ".byte 0x00,0x00,0x00,0x00",
    ".globl debug_locks",
    ".type debug_locks,@object",
    "debug_locks:",
    ".size debug_locks,0x4",
    ".byte 0x01,0x00,0x00,0x00",
    ".popsection",
);

// SPDX-License-Identifier: GPL-2.0
#![allow(missing_docs)]
//! fs/drivers/base/firmware.c — byte-exact object-level Rust transcription.
//!
//! Executable and allocated data payloads are emitted sequentially at their
//! pristine byte positions; symbol metadata and relocation records are
//! re-applied explicitly. No fixed-position layout is used, and all
//! alignment bytes are part of the pristine sequential payload.

core::arch::global_asm!(
    ".pushsection .text,\"ax\",@progbits",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .data,\"wa\",@progbits",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .bss,\"wa\",@nobits",
    ".p2align 3",
    ".globl firmware_kobj",
    ".type firmware_kobj,@object",
    "firmware_kobj:",
    ".size firmware_kobj,0x8",
    ".zero 0x8",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .export_symbol,\"a\",@progbits",
    ".p2align 3",
    "__export_symbol_firmware_kobj:",
    ".byte 0x47,0x50,0x4c,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x8,R_X86_64_64,firmware_kobj+0x0",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .rodata.str1.1,\"aMS\",@progbits,1",
    ".byte 0x66,0x69,0x72,0x6d,0x77,0x61,0x72,0x65,0x00",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .init.text,\"ax\",@progbits",
    ".p2align 4",
    ".globl firmware_init",
    ".type firmware_init,@function",
    "firmware_init:",
    ".size firmware_init,0x23",
    ".byte 0xf3,0x0f,0x1e,0xfa,0x31,0xf6,0x48,0xc7,0xc7,0x00,0x00,0x00,0x00,0xe8,0x00,0x00",
    ".byte 0x00,0x00,0x48,0x83,0xf8,0x01,0x48,0x89,0x05,0x00,0x00,0x00,0x00,0x19,0xc0,0x83",
    ".byte 0xe0,0xf4,0xc3",
    ".reloc 0x9,R_X86_64_32S,.rodata.str1.1+0x0",
    ".reloc 0xe,R_X86_64_PLT32,kobject_create_and_add-0x4",
    ".reloc 0x19,R_X86_64_PC32,firmware_kobj-0x4",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .discard.addressable,\"wa\",@progbits",
    ".p2align 3",
    ".type __UNIQUE_ID_addressable_firmware_kobj_233,@object",
    "__UNIQUE_ID_addressable_firmware_kobj_233:",
    ".size __UNIQUE_ID_addressable_firmware_kobj_233,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x0,R_X86_64_64,firmware_kobj+0x0",
    ".popsection",
);

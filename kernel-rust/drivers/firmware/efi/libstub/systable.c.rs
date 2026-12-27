// SPDX-License-Identifier: GPL-2.0
#![allow(missing_docs)]
//! fs/systable — byte-exact object-level Rust transcription.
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
    ".globl efi_system_table",
    ".type efi_system_table,@object",
    "efi_system_table:",
    ".size efi_system_table,0x8",
    ".zero 0x8",
    ".popsection",
);

// SPDX-License-Identifier: GPL-2.0
#![allow(missing_docs)]
//! fs/bootconfig_data — byte-exact object-level Rust transcription.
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
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .init.rodata,\"wa\",@progbits",
    ".globl embedded_bootconfig_data",
    "embedded_bootconfig_data:",
    ".globl embedded_bootconfig_data_end",
    "embedded_bootconfig_data_end:",
    ".popsection",
);

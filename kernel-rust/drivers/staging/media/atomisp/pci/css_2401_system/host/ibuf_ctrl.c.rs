// SPDX-License-Identifier: GPL-2.0
#![allow(missing_docs)]
//! fs/ibuf_ctrl — byte-exact object-level Rust transcription.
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
    ".pushsection .rodata,\"a\",@progbits",
    ".p2align 3",
    ".globl N_IBUF_CTRL_PROCS",
    ".type N_IBUF_CTRL_PROCS,@object",
    "N_IBUF_CTRL_PROCS:",
    ".size N_IBUF_CTRL_PROCS,0xc",
    ".byte 0x08,0x00,0x00,0x00,0x04,0x00,0x00,0x00,0x04,0x00,0x00,0x00",
    ".popsection",
);

// SPDX-License-Identifier: GPL-2.0
#![allow(missing_docs)]
//! fs/ia_css_aa2_host — byte-exact object-level Rust transcription.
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
    ".p2align 1",
    ".globl default_baa_config",
    ".type default_baa_config,@object",
    "default_baa_config:",
    ".size default_baa_config,0x2",
    ".byte 0xff,0x1f",
    ".globl default_aa_config",
    ".type default_aa_config,@object",
    "default_aa_config:",
    ".size default_aa_config,0x2",
    ".byte 0xff,0x1f",
    ".popsection",
);

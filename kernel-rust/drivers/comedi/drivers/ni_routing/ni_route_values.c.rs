// SPDX-License-Identifier: GPL-2.0
#![allow(missing_docs)]
//! fs/ni_route_values — byte-exact object-level Rust transcription.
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
    ".p2align 5",
    ".globl ni_all_route_values",
    ".type ni_all_route_values,@object",
    "ni_all_route_values:",
    ".size ni_all_route_values,0x20",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x0,R_X86_64_64,ni_660x_route_values+0x0",
    ".reloc 0x8,R_X86_64_64,ni_eseries_route_values+0x0",
    ".reloc 0x10,R_X86_64_64,ni_mseries_route_values+0x0",
    ".popsection",
);

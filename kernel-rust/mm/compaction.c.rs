// SPDX-License-Identifier: GPL-2.0
//! mm/compaction.c — byte-exact object-level Rust transcription.
//!
//! This configuration evaporates the entire compilation unit: the pristine
//! object has empty `.text`, `.data`, and `.bss` sections, no symbols, and no
//! relocations. Those three empty payload sections are reproduced explicitly
//! for inventory closure.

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

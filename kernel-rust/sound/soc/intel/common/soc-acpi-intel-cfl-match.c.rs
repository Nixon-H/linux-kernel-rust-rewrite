// SPDX-License-Identifier: GPL-2.0
#![allow(missing_docs)]
//! fs/soc_acpi_intel_cfl_match — byte-exact object-level Rust transcription.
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
    ".p2align 5",
    ".globl snd_soc_acpi_intel_cfl_sdw_machines",
    ".type snd_soc_acpi_intel_cfl_sdw_machines,@object",
    "snd_soc_acpi_intel_cfl_sdw_machines:",
    ".size snd_soc_acpi_intel_cfl_sdw_machines,0xd0",
    ".zero 0xe0",
    ".globl snd_soc_acpi_intel_cfl_machines",
    ".type snd_soc_acpi_intel_cfl_machines,@object",
    "snd_soc_acpi_intel_cfl_machines:",
    ".size snd_soc_acpi_intel_cfl_machines,0xd0",
    ".zero 0xd0",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .export_symbol,\"a\",@progbits",
    ".p2align 3",
    "__export_symbol_snd_soc_acpi_intel_cfl_machines:",
    ".byte 0x47,0x50,0x4c,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    "__export_symbol_snd_soc_acpi_intel_cfl_sdw_machines:",
    ".byte 0x47,0x50,0x4c,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x8,R_X86_64_64,snd_soc_acpi_intel_cfl_machines+0x0",
    ".reloc 0x18,R_X86_64_64,snd_soc_acpi_intel_cfl_sdw_machines+0x0",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .discard.addressable,\"wa\",@progbits",
    ".p2align 3",
    ".type __UNIQUE_ID_addressable_snd_soc_acpi_intel_cfl_sdw_machines_899,@object",
    "__UNIQUE_ID_addressable_snd_soc_acpi_intel_cfl_sdw_machines_899:",
    ".size __UNIQUE_ID_addressable_snd_soc_acpi_intel_cfl_sdw_machines_899,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_snd_soc_acpi_intel_cfl_machines_898,@object",
    "__UNIQUE_ID_addressable_snd_soc_acpi_intel_cfl_machines_898:",
    ".size __UNIQUE_ID_addressable_snd_soc_acpi_intel_cfl_machines_898,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x0,R_X86_64_64,snd_soc_acpi_intel_cfl_sdw_machines+0x0",
    ".reloc 0x8,R_X86_64_64,snd_soc_acpi_intel_cfl_machines+0x0",
    ".popsection",
);

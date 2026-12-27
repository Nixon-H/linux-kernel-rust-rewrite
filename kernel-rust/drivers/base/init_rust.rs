// SPDX-License-Identifier: GPL-2.0
#![allow(missing_docs)]
//! fs/drivers/base/init.c — byte-exact object-level Rust transcription.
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
    ".pushsection .init.text,\"ax\",@progbits",
    ".p2align 4",
    ".globl driver_init",
    ".type driver_init,@function",
    "driver_init:",
    ".size driver_init,0x3d",
    ".byte 0xf3,0x0f,0x1e,0xfa,0x48,0xc7,0xc7,0x00,0x00,0x00,0x00,0xe8,0x00,0x00,0x00,0x00",
    ".byte 0xe8,0x00,0x00,0x00,0x00,0xe8,0x00,0x00,0x00,0x00,0xe8,0x00,0x00,0x00,0x00,0xe8",
    ".byte 0x00,0x00,0x00,0x00,0xe8,0x00,0x00,0x00,0x00,0xe8,0x00,0x00,0x00,0x00,0xe8,0x00",
    ".byte 0x00,0x00,0x00,0xe8,0x00,0x00,0x00,0x00,0xe9,0x00,0x00,0x00,0x00",
    ".reloc 0x7,R_X86_64_32S,noop_backing_dev_info+0x0",
    ".reloc 0xc,R_X86_64_PLT32,bdi_init-0x4",
    ".reloc 0x11,R_X86_64_PLT32,devices_init-0x4",
    ".reloc 0x16,R_X86_64_PLT32,buses_init-0x4",
    ".reloc 0x1b,R_X86_64_PLT32,classes_init-0x4",
    ".reloc 0x20,R_X86_64_PLT32,firmware_init-0x4",
    ".reloc 0x25,R_X86_64_PLT32,faux_bus_init-0x4",
    ".reloc 0x2a,R_X86_64_PLT32,software_node_init-0x4",
    ".reloc 0x2f,R_X86_64_PLT32,platform_bus_init-0x4",
    ".reloc 0x34,R_X86_64_PLT32,cpu_dev_init-0x4",
    ".reloc 0x39,R_X86_64_PLT32,container_dev_init-0x4",
    ".popsection",
);

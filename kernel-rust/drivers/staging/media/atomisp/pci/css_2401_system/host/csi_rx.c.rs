// SPDX-License-Identifier: GPL-2.0
#![allow(missing_docs)]
//! fs/csi_rx — byte-exact object-level Rust transcription.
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
    ".globl N_CSI_RX_BE_SID_WIDTH",
    ".type N_CSI_RX_BE_SID_WIDTH,@object",
    "N_CSI_RX_BE_SID_WIDTH:",
    ".size N_CSI_RX_BE_SID_WIDTH,0xc",
    ".byte 0x03,0x00,0x00,0x00,0x02,0x00,0x00,0x00,0x02,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".globl N_CSI_RX_FE_CTRL_DLANES",
    ".type N_CSI_RX_FE_CTRL_DLANES,@object",
    "N_CSI_RX_FE_CTRL_DLANES:",
    ".size N_CSI_RX_FE_CTRL_DLANES,0xc",
    ".byte 0x04,0x00,0x00,0x00,0x04,0x00,0x00,0x00,0x04,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".globl N_LONG_PACKET_LUT_ENTRIES",
    ".type N_LONG_PACKET_LUT_ENTRIES,@object",
    "N_LONG_PACKET_LUT_ENTRIES:",
    ".size N_LONG_PACKET_LUT_ENTRIES,0xc",
    ".byte 0x08,0x00,0x00,0x00,0x04,0x00,0x00,0x00,0x04,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".globl N_SHORT_PACKET_LUT_ENTRIES",
    ".type N_SHORT_PACKET_LUT_ENTRIES,@object",
    "N_SHORT_PACKET_LUT_ENTRIES:",
    ".size N_SHORT_PACKET_LUT_ENTRIES,0xc",
    ".byte 0x04,0x00,0x00,0x00,0x04,0x00,0x00,0x00,0x04,0x00,0x00,0x00",
    ".popsection",
);

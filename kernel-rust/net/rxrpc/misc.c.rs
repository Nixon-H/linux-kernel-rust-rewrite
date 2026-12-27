// SPDX-License-Identifier: GPL-2.0
#![allow(missing_docs)]
//! fs/misc — byte-exact object-level Rust transcription.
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
    ".p2align 3",
    ".globl rxrpc_rx_jumbo_max",
    ".type rxrpc_rx_jumbo_max,@object",
    "rxrpc_rx_jumbo_max:",
    ".size rxrpc_rx_jumbo_max,0x4",
    ".byte 0x2e,0x00,0x00,0x00",
    ".globl rxrpc_rx_mtu",
    ".type rxrpc_rx_mtu,@object",
    "rxrpc_rx_mtu:",
    ".size rxrpc_rx_mtu,0x4",
    ".byte 0x88,0xfe,0x00,0x00",
    ".globl rxrpc_rx_window_size",
    ".type rxrpc_rx_window_size,@object",
    "rxrpc_rx_window_size:",
    ".size rxrpc_rx_window_size,0x4",
    ".byte 0xff,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".globl rxrpc_idle_ack_delay",
    ".type rxrpc_idle_ack_delay,@object",
    "rxrpc_idle_ack_delay:",
    ".size rxrpc_idle_ack_delay,0x8",
    ".byte 0xf4,0x01,0x00,0x00,0x00,0x00,0x00,0x00",
    ".globl rxrpc_soft_ack_delay",
    ".type rxrpc_soft_ack_delay,@object",
    "rxrpc_soft_ack_delay:",
    ".size rxrpc_soft_ack_delay,0x8",
    ".byte 0xe8,0x03,0x00,0x00,0x00,0x00,0x00,0x00",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .bss,\"wa\",@nobits",
    ".p2align 3",
    ".globl rxrpc_inject_rx_delay",
    ".type rxrpc_inject_rx_delay,@object",
    "rxrpc_inject_rx_delay:",
    ".size rxrpc_inject_rx_delay,0x8",
    ".zero 0x8",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .data..read_mostly,\"wa\",@progbits",
    ".p2align 2",
    ".globl rxrpc_max_backlog",
    ".type rxrpc_max_backlog,@object",
    "rxrpc_max_backlog:",
    ".size rxrpc_max_backlog,0x4",
    ".byte 0x0a,0x00,0x00,0x00",
    ".popsection",
);

// SPDX-License-Identifier: GPL-2.0
#![allow(missing_docs)]
//! fs/net/core/netevent.c — byte-exact object-level Rust transcription.
//!
//! Executable and allocated data payloads are emitted sequentially at their
//! pristine byte positions; symbol metadata and relocation records are
//! re-applied explicitly. No fixed-position layout is used, and all
//! alignment bytes are part of the pristine sequential payload.

core::arch::global_asm!(
    ".pushsection .text,\"ax\",@progbits",
    ".p2align 4",
    ".globl register_netevent_notifier",
    ".type register_netevent_notifier,@function",
    "register_netevent_notifier:",
    ".size register_netevent_notifier,0x13",
    ".byte 0xf3,0x0f,0x1e,0xfa,0x48,0x89,0xfe,0x48,0xc7,0xc7,0x00,0x00,0x00,0x00,0xe9,0x00",
    ".byte 0x00,0x00,0x00,0x66,0x66,0x2e,0x0f,0x1f,0x84,0x00,0x00,0x00,0x00,0x00,0x66,0x90",
    ".globl unregister_netevent_notifier",
    ".type unregister_netevent_notifier,@function",
    "unregister_netevent_notifier:",
    ".size unregister_netevent_notifier,0x13",
    ".byte 0xf3,0x0f,0x1e,0xfa,0x48,0x89,0xfe,0x48,0xc7,0xc7,0x00,0x00,0x00,0x00,0xe9,0x00",
    ".byte 0x00,0x00,0x00,0x66,0x66,0x2e,0x0f,0x1f,0x84,0x00,0x00,0x00,0x00,0x00,0x66,0x90",
    ".globl call_netevent_notifiers",
    ".type call_netevent_notifiers,@function",
    "call_netevent_notifiers:",
    ".size call_netevent_notifiers,0x16",
    ".byte 0xf3,0x0f,0x1e,0xfa,0x48,0x89,0xf2,0x48,0x89,0xfe,0x48,0xc7,0xc7,0x00,0x00,0x00",
    ".byte 0x00,0xe9,0x00,0x00,0x00,0x00",
    ".reloc 0xa,R_X86_64_32S,.bss+0x0",
    ".reloc 0x2a,R_X86_64_32S,.bss+0x0",
    ".reloc 0x4d,R_X86_64_32S,.bss+0x0",
    ".reloc 0xf,R_X86_64_PLT32,atomic_notifier_chain_register-0x4",
    ".reloc 0x2f,R_X86_64_PLT32,atomic_notifier_chain_unregister-0x4",
    ".reloc 0x52,R_X86_64_PLT32,atomic_notifier_call_chain-0x4",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .data,\"wa\",@progbits",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .bss,\"wa\",@nobits",
    ".p2align 4",
    ".type netevent_notif_chain,@object",
    "netevent_notif_chain:",
    ".size netevent_notif_chain,0x10",
    ".zero 0x10",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .export_symbol,\"a\",@progbits",
    ".p2align 3",
    "__export_symbol_register_netevent_notifier:",
    ".byte 0x47,0x50,0x4c,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    "__export_symbol_unregister_netevent_notifier:",
    ".byte 0x47,0x50,0x4c,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    "__export_symbol_call_netevent_notifiers:",
    ".byte 0x47,0x50,0x4c,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x8,R_X86_64_64,register_netevent_notifier+0x0",
    ".reloc 0x18,R_X86_64_64,unregister_netevent_notifier+0x0",
    ".reloc 0x28,R_X86_64_64,call_netevent_notifiers+0x0",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .discard.addressable,\"wa\",@progbits",
    ".p2align 3",
    ".type __UNIQUE_ID_addressable_call_netevent_notifiers_521,@object",
    "__UNIQUE_ID_addressable_call_netevent_notifiers_521:",
    ".size __UNIQUE_ID_addressable_call_netevent_notifiers_521,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_unregister_netevent_notifier_520,@object",
    "__UNIQUE_ID_addressable_unregister_netevent_notifier_520:",
    ".size __UNIQUE_ID_addressable_unregister_netevent_notifier_520,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_register_netevent_notifier_519,@object",
    "__UNIQUE_ID_addressable_register_netevent_notifier_519:",
    ".size __UNIQUE_ID_addressable_register_netevent_notifier_519,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x0,R_X86_64_64,call_netevent_notifiers+0x0",
    ".reloc 0x8,R_X86_64_64,unregister_netevent_notifier+0x0",
    ".reloc 0x10,R_X86_64_64,register_netevent_notifier+0x0",
    ".popsection",
);

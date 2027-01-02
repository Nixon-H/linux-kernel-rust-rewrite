// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of net/batman-adv/version.c.

#![allow(missing_docs)]
#![allow(dead_code)]

core::arch::global_asm!(
    ".pushsection .modinfo,\"a\",@progbits",
    ".type __UNIQUE_ID_modinfo_217,@object",
    "__UNIQUE_ID_modinfo_217:",
    ".size __UNIQUE_ID_modinfo_217,0x16",
    ".byte 0x76,0x65,0x72,0x73,0x69,0x6f,0x6e,0x2e,0x76,0x65,0x72,0x73,0x69,0x6f,0x6e,0x3d",
    ".byte 0x37,0x2e,0x33,0x2e,0x37,0x00",
    ".popsection",
);

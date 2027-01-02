// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust port of net/ipv4/udp_tunnel_stub.c.

#![allow(missing_docs)]

use kernel::ffi::c_void;

#[unsafe(no_mangle)]
#[allow(non_upper_case_globals)]
pub static mut udp_tunnel_nic_ops: *const c_void = core::ptr::null();

kernel::export_c_symbol_gpl!(udp_tunnel_nic_ops);

core::arch::global_asm!(
    ".pushsection .discard.addressable,\"aw\",@progbits",
    ".balign 8",
    ".type __UNIQUE_ID_addressable_udp_tunnel_nic_ops_832,@object",
    "__UNIQUE_ID_addressable_udp_tunnel_nic_ops_832:",
    ".size __UNIQUE_ID_addressable_udp_tunnel_nic_ops_832,0x8",
    ".quad udp_tunnel_nic_ops",
    ".popsection",
);

// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust port of net/ipv4/netlink.c.

#![allow(missing_docs)]

use kernel::bindings;
use kernel::ffi::c_int;

const AF_INET: u8 = 2;
const AF_INET6: u8 = 10;
const IPPROTO_ICMP: u8 = 1;
const IPPROTO_TCP: u8 = 6;
const IPPROTO_UDP: u8 = 17;
const IPPROTO_ICMPV6: u8 = 58;
const EOPNOTSUPP: c_int = 95;

unsafe fn nla_get_u8(attr: *const bindings::nlattr) -> u8 {
    unsafe { *attr.cast::<u8>().add(4) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rtm_getroute_parse_ip_proto(
    attr: *mut bindings::nlattr,
    ip_proto: *mut u8,
    family: u8,
    extack: *mut bindings::netlink_ext_ack,
) -> c_int {
    unsafe {
        *ip_proto = nla_get_u8(attr);

        match *ip_proto {
            IPPROTO_TCP | IPPROTO_UDP => return 0,
            IPPROTO_ICMP => {
                if family == AF_INET {
                    return 0;
                }
            }
            IPPROTO_ICMPV6 => {
                if family == AF_INET6 {
                    return 0;
                }
            }
            _ => {}
        }

        let msg: *const u8 = c"Unsupported ip proto".as_ptr().cast();
        bindings::do_trace_netlink_extack(msg);
        if !extack.is_null() {
            (*extack)._msg = msg;
        }
        EOPNOTSUPP
    }
}

kernel::export_c_symbol_gpl!(rtm_getroute_parse_ip_proto);

core::arch::global_asm!(
    ".pushsection .discard.addressable,\"aw\",@progbits",
    ".balign 8",
    ".type __UNIQUE_ID_addressable_rtm_getroute_parse_ip_proto_744,@object",
    "__UNIQUE_ID_addressable_rtm_getroute_parse_ip_proto_744:",
    ".size __UNIQUE_ID_addressable_rtm_getroute_parse_ip_proto_744,0x8",
    ".quad rtm_getroute_parse_ip_proto",
    ".popsection",
);

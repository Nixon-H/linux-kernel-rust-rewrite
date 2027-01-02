// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust port of net/ipv6/xfrm6_state.c.

#![allow(missing_docs)]
#![allow(non_camel_case_types)]

use kernel::ffi::{c_int, c_uint, c_void};

#[repr(C)]
pub struct net {
    _private: [u8; 0],
}

#[repr(C)]
pub struct sock {
    _private: [u8; 0],
}

#[repr(C)]
pub struct sk_buff {
    _private: [u8; 0],
}

#[repr(C)]
pub struct xfrm_state_afinfo {
    pub family: u8,
    pub proto: u8,
    pub type_offload_esp: *const c_void,
    pub type_esp: *const c_void,
    pub type_ipip: *const c_void,
    pub type_ipip6: *const c_void,
    pub type_comp: *const c_void,
    pub type_ah: *const c_void,
    pub type_routing: *const c_void,
    pub type_dstopts: *const c_void,
    pub output: Option<unsafe extern "C" fn(*mut net, *mut sock, *mut sk_buff) -> c_int>,
    pub transport_finish: Option<unsafe extern "C" fn(*mut sk_buff, c_int) -> c_int>,
    pub local_error: Option<unsafe extern "C" fn(*mut sk_buff, c_uint)>,
}

unsafe extern "C" {
    fn xfrm6_output(net: *mut net, sk: *mut sock, skb: *mut sk_buff) -> c_int;
    fn xfrm6_transport_finish(skb: *mut sk_buff, async_: c_int) -> c_int;
    fn xfrm6_local_error(skb: *mut sk_buff, mtu: c_uint);
    fn xfrm_state_register_afinfo(afinfo: *mut xfrm_state_afinfo) -> c_int;
    fn xfrm_state_unregister_afinfo(afinfo: *mut xfrm_state_afinfo);
}

const AF_INET6: u8 = 10;
const IPPROTO_IPV6: u8 = 41;

static mut XFRM6_STATE_AFINFO: xfrm_state_afinfo = xfrm_state_afinfo {
    family: AF_INET6,
    proto: IPPROTO_IPV6,
    type_offload_esp: core::ptr::null(),
    type_esp: core::ptr::null(),
    type_ipip: core::ptr::null(),
    type_ipip6: core::ptr::null(),
    type_comp: core::ptr::null(),
    type_ah: core::ptr::null(),
    type_routing: core::ptr::null(),
    type_dstopts: core::ptr::null(),
    output: Some(xfrm6_output),
    transport_finish: Some(xfrm6_transport_finish),
    local_error: Some(xfrm6_local_error),
};

#[unsafe(no_mangle)]
#[link_section = ".init.text"]
pub unsafe extern "C" fn xfrm6_state_init() -> c_int {
    unsafe { xfrm_state_register_afinfo(&raw mut XFRM6_STATE_AFINFO) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn xfrm6_state_fini() {
    unsafe { xfrm_state_unregister_afinfo(&raw mut XFRM6_STATE_AFINFO) }
}

// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust port of net/ipv6/exthdrs_offload.c.

#![allow(missing_docs)]

use kernel::ffi::{c_int, c_uint, c_void};

#[repr(C)]
pub struct offload_callbacks {
    pub gso_segment: Option<unsafe extern "C" fn(*mut c_void, u64) -> *mut c_void>,
    pub gro_receive: Option<unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void>,
    pub gro_complete: Option<unsafe extern "C" fn(*mut c_void, c_int) -> c_int>,
}

#[repr(C)]
pub struct net_offload {
    pub callbacks: offload_callbacks,
    pub flags: c_uint,
    pub secret: u32,
}

unsafe extern "C" {
    fn inet6_add_offload(prot: *const net_offload, num: u8) -> c_int;
    fn inet6_del_offload(prot: *const net_offload, num: u8);
}

const INET6_PROTO_GSO_EXTHDR: c_uint = 0x1;
const IPPROTO_HOPOPTS: u8 = 0;
const IPPROTO_ROUTING: u8 = 43;
const IPPROTO_DSTOPTS: u8 = 60;

const EMPTY_CALLBACKS: offload_callbacks = offload_callbacks {
    gso_segment: None,
    gro_receive: None,
    gro_complete: None,
};

static RTHDR_OFFLOAD: net_offload = net_offload {
    callbacks: EMPTY_CALLBACKS,
    flags: INET6_PROTO_GSO_EXTHDR,
    secret: 0,
};

static DSTOPT_OFFLOAD: net_offload = net_offload {
    callbacks: EMPTY_CALLBACKS,
    flags: INET6_PROTO_GSO_EXTHDR,
    secret: 0,
};

static HBH_OFFLOAD: net_offload = net_offload {
    callbacks: EMPTY_CALLBACKS,
    flags: INET6_PROTO_GSO_EXTHDR,
    secret: 0,
};

#[unsafe(no_mangle)]
#[link_section = ".init.text"]
pub unsafe extern "C" fn ipv6_exthdrs_offload_init() -> c_int {
    unsafe {
        let mut ret = inet6_add_offload(&RTHDR_OFFLOAD, IPPROTO_ROUTING);
        if ret != 0 {
            return ret;
        }

        ret = inet6_add_offload(&DSTOPT_OFFLOAD, IPPROTO_DSTOPTS);
        if ret != 0 {
            inet6_del_offload(&RTHDR_OFFLOAD, IPPROTO_ROUTING);
            return ret;
        }

        ret = inet6_add_offload(&HBH_OFFLOAD, IPPROTO_HOPOPTS);
        if ret != 0 {
            inet6_del_offload(&DSTOPT_OFFLOAD, IPPROTO_DSTOPTS);
            inet6_del_offload(&RTHDR_OFFLOAD, IPPROTO_ROUTING);
        }
        ret
    }
}

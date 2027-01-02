// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of net/ethtool/debug.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(dead_code)]
#![allow(non_upper_case_globals)]

use core::ffi::{c_char, c_int, c_uint, c_void};

const EOPNOTSUPP: c_int = -95;
const ETHTOOL_FLAG_COMPACT_BITSETS: u32 = 1;
const ETHTOOL_A_DEBUG_MSGMASK: u32 = 2;
const NETIF_MSG_CLASS_COUNT: c_uint = 15;
const NLA_NESTED: u8 = 8;
const DEV_ETHTOOL_OPS: usize = 0x2b8;
const ETHTOOL_GET_MSGELEVEL: usize = 0x48;
const ETHTOOL_SET_MSGELEVEL: usize = 0x50;
const GENL_INFO_ATTRS: usize = 0x20;
const GENL_INFO_EXTACK: usize = 0x58;

#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct Ptr(*const c_void);
unsafe impl Sync for Ptr {}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct NlaPolicy {
    pub type_: u8,
    pub validation_type: u8,
    pub len: u16,
    pub nested_policy: Ptr,
}

impl NlaPolicy {
    const fn empty() -> Self {
        Self {
            type_: 0,
            validation_type: 0,
            len: 0,
            nested_policy: Ptr(core::ptr::null()),
        }
    }
    const fn nested(policy: *const c_void, len: u16) -> Self {
        Self {
            type_: NLA_NESTED,
            validation_type: 0,
            len,
            nested_policy: Ptr(policy),
        }
    }
}

#[repr(C)]
pub struct EthnLReqInfo {
    pub dev: *mut c_void,
    pub flags: u32,
    pub phy_index: u32,
}

#[repr(C)]
pub struct EthnLReplyData {
    pub dev: *mut c_void,
}

#[repr(C)]
pub struct DebugReplyData {
    pub base: EthnLReplyData,
    pub msg_mask: u32,
}

#[repr(C)]
pub struct EthnLRequestOps {
    pub request_cmd: u8,
    pub reply_cmd: u8,
    pub hdr_attr: u16,
    pub req_info_size: c_uint,
    pub reply_data_size: c_uint,
    pub allow_nodev_do: bool,
    pub set_ntf_cmd: u8,
    pub parse_request: Option<
        unsafe extern "C" fn(
            *mut EthnLReqInfo,
            *const c_void,
            *const c_void,
            *const c_void,
        ) -> c_int,
    >,
    pub prepare_data: Option<
        unsafe extern "C" fn(
            *const EthnLReqInfo,
            *mut EthnLReplyData,
            *const c_void,
        ) -> c_int,
    >,
    pub reply_size: Option<
        unsafe extern "C" fn(*const EthnLReqInfo, *const EthnLReplyData) -> c_int,
    >,
    pub fill_reply: Option<
        unsafe extern "C" fn(
            *mut c_void,
            *const EthnLReqInfo,
            *const EthnLReplyData,
        ) -> c_int,
    >,
    pub cleanup_data: Option<unsafe extern "C" fn(*mut EthnLReplyData)>,
    pub set_validate: Option<
        unsafe extern "C" fn(*mut EthnLReqInfo, *const c_void) -> c_int,
    >,
    pub set: Option<unsafe extern "C" fn(*mut EthnLReqInfo, *const c_void) -> c_int>,
}

extern "C" {
    static ethnl_header_policy: [NlaPolicy; 0];
    static netif_msg_class_names: [*const c_char; 0];
    fn ethnl_ops_begin(dev: *mut c_void) -> c_int;
    fn ethnl_ops_complete(dev: *mut c_void);
    fn ethnl_bitset32_size(
        val: *const u32,
        names: *const c_void,
        max: c_uint,
        names2: *const *const c_char,
        compact: bool,
    ) -> c_int;
    fn ethnl_put_bitset32(
        skb: *mut c_void,
        attrtype: c_uint,
        val: *const u32,
        mask: *const u32,
        max: c_uint,
        names: *const *const c_char,
        compact: bool,
    ) -> c_int;
    fn ethnl_update_bitset32(
        val: *mut u32,
        max: c_uint,
        attr: *const c_void,
        names: *const *const c_char,
        extack: *const c_void,
        mod_: *mut bool,
    ) -> c_int;
}

#[no_mangle]
pub static ethnl_debug_get_policy: [NlaPolicy; 2] = [
    NlaPolicy::empty(),
    NlaPolicy::nested(core::ptr::addr_of!(ethnl_header_policy) as *const c_void, 3),
];

#[no_mangle]
pub static ethnl_debug_set_policy: [NlaPolicy; 3] = [
    NlaPolicy::empty(),
    NlaPolicy::nested(core::ptr::addr_of!(ethnl_header_policy) as *const c_void, 3),
    NlaPolicy::nested(core::ptr::null(), 0),
];

#[no_mangle]
pub unsafe extern "C" fn debug_prepare_data(
    _req_base: *const EthnLReqInfo,
    reply_base: *mut EthnLReplyData,
    _info: *const c_void,
) -> c_int {
    let data = reply_base as *mut DebugReplyData;
    let dev = (*reply_base).dev;
    let ops = *(dev.add(DEV_ETHTOOL_OPS) as *const *mut u8);
    let get_msglevel = *(ops.add(ETHTOOL_GET_MSGELEVEL) as *const *const c_void);
    if get_msglevel.is_null() {
        return EOPNOTSUPP;
    }
    let ret = ethnl_ops_begin(dev);
    if ret < 0 {
        return ret;
    }
    let get_msglevel_fn: unsafe extern "C" fn(*mut c_void) -> u32 =
        core::mem::transmute(get_msglevel);
    (*data).msg_mask = get_msglevel_fn(dev);
    ethnl_ops_complete(dev);
    0
}

#[no_mangle]
pub unsafe extern "C" fn debug_reply_size(
    req_base: *const EthnLReqInfo,
    reply_base: *const EthnLReplyData,
) -> c_int {
    let data = reply_base as *const DebugReplyData;
    let compact = ((*req_base).flags & ETHTOOL_FLAG_COMPACT_BITSETS) != 0;
    ethnl_bitset32_size(
        &(*data).msg_mask,
        core::ptr::null(),
        NETIF_MSG_CLASS_COUNT,
        netif_msg_class_names.as_ptr(),
        compact,
    )
}

#[no_mangle]
pub unsafe extern "C" fn debug_fill_reply(
    skb: *mut c_void,
    req_base: *const EthnLReqInfo,
    reply_base: *const EthnLReplyData,
) -> c_int {
    let data = reply_base as *const DebugReplyData;
    let compact = ((*req_base).flags & ETHTOOL_FLAG_COMPACT_BITSETS) != 0;
    ethnl_put_bitset32(
        skb,
        ETHTOOL_A_DEBUG_MSGMASK,
        &(*data).msg_mask,
        core::ptr::null(),
        NETIF_MSG_CLASS_COUNT,
        netif_msg_class_names.as_ptr(),
        compact,
    )
}

#[no_mangle]
pub unsafe extern "C" fn ethnl_set_debug_validate(
    req_info: *mut EthnLReqInfo,
    _info: *const c_void,
) -> c_int {
    let dev = (*req_info).dev;
    let ops = *(dev.add(DEV_ETHTOOL_OPS) as *const *mut u8);
    let get_msglevel = *(ops.add(ETHTOOL_GET_MSGELEVEL) as *const *const c_void);
    if get_msglevel.is_null() {
        return EOPNOTSUPP;
    }
    let set_msglevel = *(ops.add(ETHTOOL_SET_MSGELEVEL) as *const *const c_void);
    if set_msglevel.is_null() {
        return EOPNOTSUPP;
    }
    1
}

#[no_mangle]
pub unsafe extern "C" fn ethnl_set_debug(
    req_info: *mut EthnLReqInfo,
    info: *const c_void,
) -> c_int {
    let dev = (*req_info).dev;
    let ops = *(dev.add(DEV_ETHTOOL_OPS) as *const *mut u8);
    let get_msglevel = *(ops.add(ETHTOOL_GET_MSGELEVEL) as *const *const c_void);
    let set_msglevel = *(ops.add(ETHTOOL_SET_MSGELEVEL) as *const *const c_void);
    let get_msglevel_fn: unsafe extern "C" fn(*mut c_void) -> u32 =
        core::mem::transmute(get_msglevel);
    let set_msglevel_fn: unsafe extern "C" fn(*mut c_void, u32) =
        core::mem::transmute(set_msglevel);
    let tb = *(info as *const u8).add(GENL_INFO_ATTRS) as *const *const c_void;
    let extack = *(info as *const u8).add(GENL_INFO_EXTACK) as *const c_void;
    let mut msg_mask: u32 = get_msglevel_fn(dev);
    let mut mod_: bool = false;
    let ret = ethnl_update_bitset32(
        &mut msg_mask,
        NETIF_MSG_CLASS_COUNT,
        *tb.add(ETHTOOL_A_DEBUG_MSGMASK as usize) as *const c_void,
        netif_msg_class_names.as_ptr(),
        extack,
        &mut mod_,
    );
    if ret < 0 || !mod_ {
        return ret;
    }
    set_msglevel_fn(dev, msg_mask);
    1
}

#[no_mangle]
pub static ethnl_debug_request_ops: EthnLRequestOps = EthnLRequestOps {
    request_cmd: 7,
    reply_cmd: 7,
    hdr_attr: 1,
    req_info_size: 0x10,
    reply_data_size: 0x10,
    allow_nodev_do: false,
    set_ntf_cmd: 8,
    parse_request: None,
    prepare_data: Some(debug_prepare_data),
    reply_size: Some(debug_reply_size),
    fill_reply: Some(debug_fill_reply),
    cleanup_data: None,
    set_validate: Some(ethnl_set_debug_validate),
    set: Some(ethnl_set_debug),
};

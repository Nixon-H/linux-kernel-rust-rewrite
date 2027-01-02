// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of net/ethtool/phc_vclocks.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(dead_code)]
#![allow(non_upper_case_globals)]

use core::ffi::{c_int, c_uint, c_void};

const EMSGSIZE: c_int = -90;
const NLA_NESTED: u8 = 8;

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
pub struct PhcVclocksReplyData {
    pub base: EthnLReplyData,
    pub num: c_int,
    pub index: *mut c_int,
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
    fn ethnl_ops_begin(dev: *mut c_void) -> c_int;
    fn ethnl_ops_complete(dev: *mut c_void);
    fn ethtool_get_phc_vclocks(dev: *mut c_void, index: *mut *mut c_int) -> c_int;
    fn nla_put(
        skb: *mut c_void,
        attrtype: c_int,
        attrlen: c_int,
        data: *const c_void,
    ) -> c_int;
    fn kfree(obj: *const c_void);
}

#[no_mangle]
pub static ethnl_phc_vclocks_get_policy: [NlaPolicy; 2] = [
    NlaPolicy::empty(),
    NlaPolicy::nested(core::ptr::addr_of!(ethnl_header_policy) as *const c_void, 3),
];

#[no_mangle]
pub unsafe extern "C" fn phc_vclocks_prepare_data(
    _req_base: *const EthnLReqInfo,
    reply_base: *mut EthnLReplyData,
    _info: *const c_void,
) -> c_int {
    let data = reply_base as *mut PhcVclocksReplyData;
    let dev = (*reply_base).dev;
    let ret = ethnl_ops_begin(dev);
    if ret < 0 {
        return ret;
    }
    (*data).num = ethtool_get_phc_vclocks(dev, &mut (*data).index);
    ethnl_ops_complete(dev);
    ret
}

#[no_mangle]
pub unsafe extern "C" fn phc_vclocks_reply_size(
    _req_base: *const EthnLReqInfo,
    reply_base: *const EthnLReplyData,
) -> c_int {
    let data = reply_base as *const PhcVclocksReplyData;
    let mut len: c_int = 0;
    if (*data).num > 0 {
        len = len.wrapping_add(4 + 4);
        len = len.wrapping_add((*data).num.wrapping_mul(4).wrapping_add(4));
    }
    len
}

#[no_mangle]
pub unsafe extern "C" fn phc_vclocks_fill_reply(
    skb: *mut c_void,
    _req_base: *const EthnLReqInfo,
    reply_base: *const EthnLReplyData,
) -> c_int {
    let data = reply_base as *const PhcVclocksReplyData;
    if (*data).num <= 0 {
        return 0;
    }
    let mut num = (*data).num;
    if nla_put(
        skb,
        2,
        4,
        &mut num as *mut c_int as *const c_void,
    ) != 0
    {
        return EMSGSIZE;
    }
    if nla_put(
        skb,
        3,
        (*data).num.wrapping_mul(4),
        (*data).index as *const c_void,
    ) != 0
    {
        return EMSGSIZE;
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn phc_vclocks_cleanup_data(reply_base: *mut EthnLReplyData) {
    let data = reply_base as *mut PhcVclocksReplyData;
    kfree((*data).index as *const c_void);
}

#[no_mangle]
pub static ethnl_phc_vclocks_request_ops: EthnLRequestOps = EthnLRequestOps {
    request_cmd: 0x21,
    reply_cmd: 0x22,
    hdr_attr: 1,
    req_info_size: 0x10,
    reply_data_size: 0x18,
    allow_nodev_do: false,
    set_ntf_cmd: 0,
    parse_request: None,
    prepare_data: Some(phc_vclocks_prepare_data),
    reply_size: Some(phc_vclocks_reply_size),
    fill_reply: Some(phc_vclocks_fill_reply),
    cleanup_data: Some(phc_vclocks_cleanup_data),
    set_validate: None,
    set: None,
};

// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of net/ethtool/linkstate.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(dead_code)]
#![allow(non_upper_case_globals)]

use core::ffi::{c_int, c_uint, c_void};

const EOPNOTSUPP: c_int = -95;
const ENETDOWN: c_int = -100;
const ENODATA: c_int = -61;
const EMSGSIZE: c_int = -90;
const ETHTOOL_FLAG_STATS: u32 = 4;
const NLA_NESTED: u8 = 8;

const DEV_FLAGS: usize = 0x90;
const DEV_ETHTOOL_OPS: usize = 0x2b8;
const ETHTOOL_GET_LINK_EXT_STATE: usize = 0x68;
const ETHTOOL_GET_LINK_EXT_STATS: usize = 0x70;
const PHY_DRV: usize = 0x218;
const PHY_LINK_FLAG: usize = 0x2b9;
const PHY_MUTEX: usize = 0x400;
const DRV_GET_SQI: usize = 0x200;
const DRV_GET_SQI_MAX: usize = 0x208;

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
pub struct LinkstateReplyData {
    pub base: EthnLReplyData,
    pub link: c_int,
    pub sqi: c_int,
    pub sqi_max: c_int,
    pub link_stats: u64,
    pub link_ext_state_provided: bool,
    pub _pad: [u8; 3],
    pub link_ext_state: u32,
    pub __link_ext_substate: u32,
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
    static ethnl_header_policy_stats: [NlaPolicy; 0];
    fn ethnl_req_get_phydev(
        req_info: *const EthnLReqInfo,
        tb: *const *const c_void,
        header: c_uint,
        extack: *const c_void,
    ) -> *mut c_void;
    fn ethnl_ops_begin(dev: *mut c_void) -> c_int;
    fn ethnl_ops_complete(dev: *mut c_void);
    fn __ethtool_get_link(dev: *mut c_void) -> c_int;
    fn mutex_lock(lock: *mut c_void);
    fn mutex_unlock(lock: *mut c_void);
    fn nla_put(
        skb: *mut c_void,
        attrtype: c_int,
        attrlen: c_int,
        data: *const c_void,
    ) -> c_int;
}

#[inline]
unsafe fn phy_link(phydev: *mut c_void) -> bool {
    (*(phydev as *const u8).add(PHY_LINK_FLAG) & 0x80) != 0
}

unsafe fn linkstate_get_sqi(phydev: *mut c_void) -> c_int {
    if phydev.is_null() {
        return EOPNOTSUPP;
    }
    mutex_lock((phydev as *mut u8).add(PHY_MUTEX) as *mut c_void);
    let drv = *(phydev as *const u8).add(PHY_DRV) as *const *const u8;
    let mut ret = EOPNOTSUPP;
    if !drv.is_null() {
        let f = *drv.add(DRV_GET_SQI) as *const c_void;
        if !f.is_null() {
            if !phy_link(phydev) {
                ret = ENETDOWN;
            } else {
                let get: unsafe extern "C" fn(*mut c_void) -> c_int =
                    core::mem::transmute(f);
                ret = get(phydev);
            }
        }
    }
    mutex_unlock((phydev as *mut u8).add(PHY_MUTEX) as *mut c_void);
    ret
}

unsafe fn linkstate_get_sqi_max(phydev: *mut c_void) -> c_int {
    if phydev.is_null() {
        return EOPNOTSUPP;
    }
    mutex_lock((phydev as *mut u8).add(PHY_MUTEX) as *mut c_void);
    let drv = *(phydev as *const u8).add(PHY_DRV) as *const *const u8;
    let mut ret = EOPNOTSUPP;
    if !drv.is_null() {
        let f = *drv.add(DRV_GET_SQI_MAX) as *const c_void;
        if !f.is_null() {
            if !phy_link(phydev) {
                ret = ENETDOWN;
            } else {
                let get: unsafe extern "C" fn(*mut c_void) -> c_int =
                    core::mem::transmute(f);
                ret = get(phydev);
            }
        }
    }
    mutex_unlock((phydev as *mut u8).add(PHY_MUTEX) as *mut c_void);
    ret
}

#[inline]
fn linkstate_sqi_critical_error(sqi: c_int) -> bool {
    sqi < 0 && sqi != EOPNOTSUPP && sqi != ENETDOWN
}

#[inline]
unsafe fn linkstate_sqi_valid(data: *const LinkstateReplyData) -> bool {
    (*data).sqi >= 0 && (*data).sqi_max >= 0 && (*data).sqi <= (*data).sqi_max
}

unsafe fn linkstate_get_link_ext_state(
    dev: *mut c_void,
    data: *mut LinkstateReplyData,
) -> c_int {
    let ops = *(dev as *const u8).add(DEV_ETHTOOL_OPS) as *const *const u8;
    let f = *ops.add(ETHTOOL_GET_LINK_EXT_STATE) as *const c_void;
    if f.is_null() {
        return EOPNOTSUPP;
    }
    let get: unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int =
        core::mem::transmute(f);
    let err = get(
        dev,
        &mut (*data).link_ext_state as *mut u32 as *mut c_void,
    );
    if err != 0 {
        return err;
    }
    (*data).link_ext_state_provided = true;
    0
}

#[no_mangle]
pub unsafe extern "C" fn linkstate_prepare_data(
    req_base: *const EthnLReqInfo,
    reply_base: *mut EthnLReplyData,
    info: *const c_void,
) -> c_int {
    let data = reply_base as *mut LinkstateReplyData;
    let dev = (*reply_base).dev;
    let tb = *(info as *const u8).add(0x20) as *const *const c_void;
    let extack = *(info as *const u8).add(0x58) as *const c_void;
    let phydev = ethnl_req_get_phydev(req_base, tb, 1, extack);
    if (phydev as usize) >= (usize::MAX - 4095usize) {
        return phydev as isize as c_int;
    }

    let ret = ethnl_ops_begin(dev);
    if ret < 0 {
        return ret;
    }
    (*data).link = __ethtool_get_link(dev);
    let mut ret = linkstate_get_sqi(phydev);
    if linkstate_sqi_critical_error(ret) {
        ethnl_ops_complete(dev);
        return ret;
    }
    (*data).sqi = ret;
    ret = linkstate_get_sqi_max(phydev);
    if linkstate_sqi_critical_error(ret) {
        ethnl_ops_complete(dev);
        return ret;
    }
    (*data).sqi_max = ret;

    if (*(dev as *const u8).add(DEV_FLAGS) & 1) != 0 {
        ret = linkstate_get_link_ext_state(dev, data);
        if ret < 0 && ret != EOPNOTSUPP && ret != ENODATA {
            ethnl_ops_complete(dev);
            return ret;
        }
    }

    (*data).link_stats = u64::MAX;
    if ((*req_base).flags & ETHTOOL_FLAG_STATS) != 0 {
        let ops = *(dev as *const u8).add(DEV_ETHTOOL_OPS) as *const *const u8;
        let f = *ops.add(ETHTOOL_GET_LINK_EXT_STATS) as *const c_void;
        if !f.is_null() {
            let get: unsafe extern "C" fn(*mut c_void, *mut c_void) =
                core::mem::transmute(f);
            get(
                dev,
                &mut (*data).link_stats as *mut u64 as *mut c_void,
            );
        }
    }
    ethnl_ops_complete(dev);
    0
}

#[no_mangle]
pub unsafe extern "C" fn linkstate_reply_size(
    _req_base: *const EthnLReqInfo,
    reply_base: *const EthnLReplyData,
) -> c_int {
    let data = reply_base as *const LinkstateReplyData;
    let mut len: c_int = 8;
    if linkstate_sqi_valid(data) {
        len = len.wrapping_add(8).wrapping_add(8);
    }
    if (*data).link_ext_state_provided {
        len = len.wrapping_add(8);
    }
    if (*data).__link_ext_substate != 0 {
        len = len.wrapping_add(8);
    }
    if (*data).link_stats != u64::MAX {
        len = len.wrapping_add(8);
    }
    len
}

#[no_mangle]
pub unsafe extern "C" fn linkstate_fill_reply(
    skb: *mut c_void,
    _req_base: *const EthnLReqInfo,
    reply_base: *const EthnLReplyData,
) -> c_int {
    let data = reply_base as *const LinkstateReplyData;
    if (*data).link >= 0 {
        let mut v: u8 = if (*data).link != 0 { 1 } else { 0 };
        if nla_put(skb, 2, 1, &mut v as *mut u8 as *const c_void) != 0 {
            return EMSGSIZE;
        }
    }
    if linkstate_sqi_valid(data) {
        let mut v = (*data).sqi;
        if nla_put(skb, 3, 4, &mut v as *mut c_int as *const c_void) != 0 {
            return EMSGSIZE;
        }
        let mut v = (*data).sqi_max;
        if nla_put(skb, 4, 4, &mut v as *mut c_int as *const c_void) != 0 {
            return EMSGSIZE;
        }
    }
    if (*data).link_ext_state_provided {
        let mut v: u8 = (*data).link_ext_state as u8;
        if nla_put(skb, 5, 1, &mut v as *mut u8 as *const c_void) != 0 {
            return EMSGSIZE;
        }
        if (*data).__link_ext_substate != 0 {
            let mut v: u8 = (*data).__link_ext_substate as u8;
            if nla_put(skb, 6, 1, &mut v as *mut u8 as *const c_void) != 0 {
                return EMSGSIZE;
            }
        }
    }
    if (*data).link_stats != u64::MAX {
        let mut v: u32 = (*data).link_stats as u32;
        if nla_put(skb, 7, 4, &mut v as *mut u32 as *const c_void) != 0 {
            return EMSGSIZE;
        }
    }
    0
}

#[no_mangle]
pub static ethnl_linkstate_get_policy: [NlaPolicy; 2] = [
    NlaPolicy::empty(),
    NlaPolicy::nested(
        core::ptr::addr_of!(ethnl_header_policy_stats) as *const c_void,
        3,
    ),
];

#[no_mangle]
pub static ethnl_linkstate_request_ops: EthnLRequestOps = EthnLRequestOps {
    request_cmd: 6,
    reply_cmd: 6,
    hdr_attr: 1,
    req_info_size: 0x10,
    reply_data_size: 0x30,
    allow_nodev_do: false,
    set_ntf_cmd: 0,
    parse_request: None,
    prepare_data: Some(linkstate_prepare_data),
    reply_size: Some(linkstate_reply_size),
    fill_reply: Some(linkstate_fill_reply),
    cleanup_data: None,
    set_validate: None,
    set: None,
};

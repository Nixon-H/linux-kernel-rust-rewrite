// SPDX-License-Identifier: (GPL-2.0 WITH Linux-syscall-note) OR BSD-3-Clause
//! Source-level Rust port of net/ipv4/fou_nl.c.

#![allow(missing_docs)]
#![allow(non_upper_case_globals)]
#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::c_int;

const FOU_ATTR_IFINDEX: usize = 11;

const FOU_CMD_ADD: u8 = 1;
const FOU_CMD_DEL: u8 = 2;
const FOU_CMD_GET: u8 = 3;

const GENL_DONT_VALIDATE: u8 = 1 | 2;

#[repr(transparent)]
pub struct SyncPolicy(pub bindings::nla_policy);

unsafe impl Sync for SyncPolicy {}

const fn policy(t: u8, v: u8, l: u16, min: i16, max: i16) -> SyncPolicy {
    SyncPolicy(bindings::nla_policy {
        type_: t,
        validation_type: v,
        len: l,
        __bindgen_anon_1: bindings::nla_policy__bindgen_ty_1 {
            __bindgen_anon_1: bindings::nla_policy__bindgen_ty_1__bindgen_ty_1 { min, max },
        },
    })
}

#[unsafe(no_mangle)]
pub static fou_nl_policy: [SyncPolicy; FOU_ATTR_IFINDEX + 1] = [
    policy(0, 0, 0, 0, 0),
    policy(bindings::NLA_BE16 as u8, 0, 0, 0, 0),
    policy(bindings::NLA_U8 as u8, 0, 0, 0, 0),
    policy(
        bindings::NLA_U8 as u8,
        bindings::nla_policy_validation_NLA_VALIDATE_MIN as u8,
        0,
        1,
        0,
    ),
    policy(bindings::NLA_U8 as u8, 0, 0, 0, 0),
    policy(bindings::NLA_FLAG as u8, 0, 0, 0, 0),
    policy(bindings::NLA_U32 as u8, 0, 0, 0, 0),
    policy(
        bindings::NLA_BINARY as u8,
        bindings::nla_policy_validation_NLA_VALIDATE_RANGE as u8,
        0,
        16,
        16,
    ),
    policy(bindings::NLA_U32 as u8, 0, 0, 0, 0),
    policy(
        bindings::NLA_BINARY as u8,
        bindings::nla_policy_validation_NLA_VALIDATE_RANGE as u8,
        0,
        16,
        16,
    ),
    policy(bindings::NLA_BE16 as u8, 0, 0, 0, 0),
    policy(bindings::NLA_S32 as u8, 0, 0, 0, 0),
];

unsafe extern "C" {
    fn fou_nl_add_doit(skb: *mut bindings::sk_buff, info: *mut bindings::genl_info) -> c_int;
    fn fou_nl_del_doit(skb: *mut bindings::sk_buff, info: *mut bindings::genl_info) -> c_int;
    fn fou_nl_get_doit(skb: *mut bindings::sk_buff, info: *mut bindings::genl_info) -> c_int;
    fn fou_nl_get_dumpit(
        skb: *mut bindings::sk_buff,
        cb: *mut bindings::netlink_callback,
    ) -> c_int;
}

#[unsafe(no_mangle)]
pub static fou_nl_ops: [bindings::genl_small_ops; 3] = [
    bindings::genl_small_ops {
        doit: Some(fou_nl_add_doit),
        dumpit: None,
        cmd: FOU_CMD_ADD,
        internal_flags: 0,
        flags: bindings::GENL_ADMIN_PERM as u8,
        validate: GENL_DONT_VALIDATE,
    },
    bindings::genl_small_ops {
        doit: Some(fou_nl_del_doit),
        dumpit: None,
        cmd: FOU_CMD_DEL,
        internal_flags: 0,
        flags: bindings::GENL_ADMIN_PERM as u8,
        validate: GENL_DONT_VALIDATE,
    },
    bindings::genl_small_ops {
        doit: Some(fou_nl_get_doit),
        dumpit: Some(fou_nl_get_dumpit),
        cmd: FOU_CMD_GET,
        internal_flags: 0,
        flags: 0,
        validate: GENL_DONT_VALIDATE,
    },
];

// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of lib/ts_fsm.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(dead_code)]

use core::ffi::{c_char, c_int, c_uint, c_void};

const TS_IGNORECASE: c_int = 2;
const UINT_MAX: c_uint = u32::MAX;
const EINVAL: c_int = -22;
const ENOMEM: c_int = -12;
const __GFP_ZERO: c_uint = 0x100;
const TS_CONFIG_SIZE: usize = 32;
const TS_FSM_SIZE: usize = 4;
const TS_FSM_TOKEN_SIZE: usize = 4;
const TS_FSM_TYPE_MAX: u16 = 13;
const TS_FSM_RECUR_MAX: u8 = 4;
const TS_FSM_SINGLE: u8 = 0;
const TS_FSM_PERHAPS: u8 = 1;
const TS_FSM_ANY: u8 = 2;
const TS_FSM_MULTI: u8 = 3;
const TS_FSM_HEAD_IGNORE: u8 = 4;

#[repr(C)]
#[derive(Clone, Copy)]
struct ListHead {
    next: *mut ListHead,
    prev: *mut ListHead,
}

#[repr(C)]
pub struct TsConfig {
    ops: *mut TsOps,
    flags: c_int,
    get_next_block: Option<
        unsafe extern "C" fn(c_uint, *mut *const u8, *mut TsConfig, *mut TsState) -> c_uint,
    >,
    finish: Option<unsafe extern "C" fn(*mut TsConfig, *mut TsState)>,
}

#[repr(C)]
pub struct TsState {
    offset: c_uint,
    cb: [c_char; 48],
}

#[repr(C)]
struct TsOps {
    name: *const c_char,
    init: Option<
        unsafe extern "C" fn(*const c_void, c_uint, c_uint, c_int) -> *mut TsConfig,
    >,
    find: Option<unsafe extern "C" fn(*mut TsConfig, *mut TsState) -> c_uint>,
    destroy: Option<unsafe extern "C" fn(*mut TsConfig)>,
    get_pattern: Option<unsafe extern "C" fn(*mut TsConfig) -> *mut c_void>,
    get_pattern_len: Option<unsafe extern "C" fn(*mut TsConfig) -> c_uint>,
    owner: *mut c_void,
    list: ListHead,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FsmToken {
    type_: u16,
    recur: u8,
    value: u8,
}

struct Search {
    consumed: c_uint,
    block_idx: c_uint,
    block_len: c_uint,
    data: *const u8,
}

extern "C" {
    fn __kmalloc_noprof(size: usize, flags: c_uint) -> *mut c_void;
    fn memcpy(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void;
    fn textsearch_register(ops: *mut TsOps) -> c_int;
    fn textsearch_unregister(ops: *mut TsOps);
}

static TOKEN_MAP: [u16; 14] = [
    0x000, 0x200, 0x008, 0x002, 0x001, 0x010, 0x020, 0x004, 0x044, 0x003, 0x007, 0x097, 0x017, 0x100,
];

static TOKEN_LOOKUP_TBL: [u16; 256] = [
    0x308, 0x308, 0x308, 0x308, 0x308, 0x308, 0x308, 0x308,
    0x308, 0x328, 0x328, 0x328, 0x328, 0x328, 0x308, 0x308,
    0x308, 0x308, 0x308, 0x308, 0x308, 0x308, 0x308, 0x308,
    0x308, 0x308, 0x308, 0x308, 0x308, 0x308, 0x308, 0x308,
    0x3a0, 0x310, 0x310, 0x310, 0x310, 0x310, 0x310, 0x310,
    0x310, 0x310, 0x310, 0x310, 0x310, 0x310, 0x310, 0x310,
    0x304, 0x304, 0x304, 0x304, 0x304, 0x304, 0x304, 0x304,
    0x304, 0x304, 0x310, 0x310, 0x310, 0x310, 0x310, 0x310,
    0x310, 0x341, 0x341, 0x341, 0x341, 0x341, 0x341, 0x301,
    0x301, 0x301, 0x301, 0x301, 0x301, 0x301, 0x301, 0x301,
    0x301, 0x301, 0x301, 0x301, 0x301, 0x301, 0x301, 0x301,
    0x301, 0x301, 0x301, 0x310, 0x310, 0x310, 0x310, 0x310,
    0x310, 0x342, 0x342, 0x342, 0x342, 0x342, 0x342, 0x302,
    0x302, 0x302, 0x302, 0x302, 0x302, 0x302, 0x302, 0x302,
    0x302, 0x302, 0x302, 0x302, 0x302, 0x302, 0x302, 0x302,
    0x302, 0x302, 0x302, 0x310, 0x310, 0x310, 0x310, 0x308,
    0x200, 0x200, 0x200, 0x200, 0x200, 0x200, 0x200, 0x200,
    0x200, 0x200, 0x200, 0x200, 0x200, 0x200, 0x200, 0x200,
    0x200, 0x200, 0x200, 0x200, 0x200, 0x200, 0x200, 0x200,
    0x200, 0x200, 0x200, 0x200, 0x200, 0x200, 0x200, 0x200,
    0x2a0, 0x210, 0x210, 0x210, 0x210, 0x210, 0x210, 0x210,
    0x210, 0x210, 0x210, 0x210, 0x210, 0x210, 0x210, 0x210,
    0x210, 0x210, 0x210, 0x210, 0x210, 0x210, 0x210, 0x210,
    0x210, 0x210, 0x210, 0x210, 0x210, 0x210, 0x210, 0x210,
    0x201, 0x201, 0x201, 0x201, 0x201, 0x201, 0x201, 0x201,
    0x201, 0x201, 0x201, 0x201, 0x201, 0x201, 0x201, 0x201,
    0x201, 0x201, 0x201, 0x201, 0x201, 0x201, 0x201, 0x210,
    0x201, 0x201, 0x201, 0x201, 0x201, 0x201, 0x201, 0x202,
    0x202, 0x202, 0x202, 0x202, 0x202, 0x202, 0x202, 0x202,
    0x202, 0x202, 0x202, 0x202, 0x202, 0x202, 0x202, 0x202,
    0x202, 0x202, 0x202, 0x202, 0x202, 0x202, 0x202, 0x210,
    0x202, 0x202, 0x202, 0x202, 0x202, 0x202, 0x202, 0x202,
];

static mut FSM_OPS: TsOps = TsOps {
    name: b"fsm\0".as_ptr() as *const c_char,
    init: None,
    find: None,
    destroy: None,
    get_pattern: None,
    get_pattern_len: None,
    owner: core::ptr::null_mut(),
    list: ListHead {
        next: core::ptr::null_mut(),
        prev: core::ptr::null_mut(),
    },
};

#[inline]
unsafe fn match_token(t: *const FsmToken, d: u8) -> bool {
    let ty = (*t).type_;
    if ty != 0 {
        (*TOKEN_LOOKUP_TBL.as_ptr().add(d as usize) & ty) != 0
    } else {
        (*t).value == d
    }
}

#[inline]
unsafe fn fsm_of(conf: *mut TsConfig) -> *mut u8 {
    (conf as *mut u8).add(TS_CONFIG_SIZE)
}

#[inline]
unsafe fn tokens_of(fsm: *mut u8) -> *mut FsmToken {
    fsm.add(TS_FSM_SIZE) as *mut FsmToken
}

unsafe fn get_next_block(
    conf: *mut TsConfig,
    state: *mut TsState,
    v: &mut Search,
) -> bool {
    v.consumed = v.consumed.wrapping_add(v.block_idx);
    v.block_idx = 0;
    let mut data: *const u8 = core::ptr::null();
    let len = match (*conf).get_next_block {
        Some(f) => f(v.consumed, &mut data, conf, state),
        None => 0,
    };
    v.block_len = len;
    v.data = data;
    len != 0
}

unsafe fn end_of_data(conf: *mut TsConfig, state: *mut TsState, v: &mut Search) -> bool {
    if v.block_idx >= v.block_len {
        !get_next_block(conf, state, v)
    } else {
        false
    }
}

unsafe fn found_match(
    state: *mut TsState,
    v: &Search,
    match_start: c_uint,
) -> c_uint {
    (*state).offset = v.consumed.wrapping_add(v.block_idx);
    match_start
}

#[no_mangle]
pub unsafe extern "C" fn fsm_find(conf: *mut TsConfig, state: *mut TsState) -> c_uint {
    let fsm = fsm_of(conf);
    let tokens = tokens_of(fsm);
    let ntokens = *(fsm as *const c_uint);
    let mut v = Search {
        consumed: (*state).offset,
        block_idx: 0,
        block_len: 0,
        data: core::ptr::null(),
    };

    if end_of_data(conf, state, &mut v) {
        return UINT_MAX;
    }
    let strict = (*tokens.add(0)).recur != TS_FSM_HEAD_IGNORE;

    'search: loop {
        let mut match_start = v.consumed.wrapping_add(v.block_idx);
        let mut tok_idx: c_uint = 0;
        while tok_idx < ntokens {
            let cur = tokens.add(tok_idx as usize);
            let next = if tok_idx.wrapping_add(1) < ntokens {
                tokens.add(tok_idx.wrapping_add(1) as usize)
            } else {
                core::ptr::null_mut()
            };
            match (*cur).recur {
                TS_FSM_SINGLE => {
                    if end_of_data(conf, state, &mut v) {
                        return UINT_MAX;
                    }
                    let d = *v.data.add(v.block_idx as usize);
                    if !match_token(cur, d) {
                        if strict {
                            return UINT_MAX;
                        }
                        v.block_idx = v.block_idx.wrapping_add(1);
                        continue 'search;
                    }
                }
                TS_FSM_PERHAPS => {
                    let is_end = end_of_data(conf, state, &mut v);
                    let d = if is_end { 0 } else { *v.data.add(v.block_idx as usize) };
                    if is_end || !match_token(cur, d) {
                        tok_idx = tok_idx.wrapping_add(1);
                        continue;
                    }
                }
                TS_FSM_MULTI => {
                    if end_of_data(conf, state, &mut v) {
                        return UINT_MAX;
                    }
                    let d = *v.data.add(v.block_idx as usize);
                    if !match_token(cur, d) {
                        if strict {
                            return UINT_MAX;
                        }
                        v.block_idx = v.block_idx.wrapping_add(1);
                        continue 'search;
                    }
                    v.block_idx = v.block_idx.wrapping_add(1);
                    if next.is_null() {
                        return found_match(state, &v, match_start);
                    }
                    if end_of_data(conf, state, &mut v) {
                        tok_idx = tok_idx.wrapping_add(1);
                        continue;
                    }
                    let mut d2 = *v.data.add(v.block_idx as usize);
                    while !match_token(next, d2) {
                        if !match_token(cur, d2) {
                            if strict {
                                return UINT_MAX;
                            }
                            v.block_idx = v.block_idx.wrapping_add(1);
                            continue 'search;
                        }
                        v.block_idx = v.block_idx.wrapping_add(1);
                        if end_of_data(conf, state, &mut v) {
                            return UINT_MAX;
                        }
                        d2 = *v.data.add(v.block_idx as usize);
                    }
                    tok_idx = tok_idx.wrapping_add(1);
                    continue;
                }
                TS_FSM_ANY => {
                    if next.is_null() {
                        return found_match(state, &v, match_start);
                    }
                    if end_of_data(conf, state, &mut v) {
                        tok_idx = tok_idx.wrapping_add(1);
                        continue;
                    }
                    let mut d2 = *v.data.add(v.block_idx as usize);
                    while !match_token(next, d2) {
                        if !match_token(cur, d2) {
                            if strict {
                                return UINT_MAX;
                            }
                            v.block_idx = v.block_idx.wrapping_add(1);
                            continue 'search;
                        }
                        v.block_idx = v.block_idx.wrapping_add(1);
                        if end_of_data(conf, state, &mut v) {
                            return UINT_MAX;
                        }
                        d2 = *v.data.add(v.block_idx as usize);
                    }
                    tok_idx = tok_idx.wrapping_add(1);
                    continue;
                }
                TS_FSM_HEAD_IGNORE => {
                    if end_of_data(conf, state, &mut v) {
                        tok_idx = tok_idx.wrapping_add(1);
                        continue;
                    }
                    let mut d2 = *v.data.add(v.block_idx as usize);
                    while !match_token(next, d2) {
                        if !match_token(cur, d2) {
                            return UINT_MAX;
                        }
                        v.block_idx = v.block_idx.wrapping_add(1);
                        if end_of_data(conf, state, &mut v) {
                            return UINT_MAX;
                        }
                        d2 = *v.data.add(v.block_idx as usize);
                    }
                    match_start = v.consumed.wrapping_add(v.block_idx);
                    tok_idx = tok_idx.wrapping_add(1);
                    continue;
                }
                _ => {
                    return UINT_MAX;
                }
            }
            v.block_idx = v.block_idx.wrapping_add(1);
            tok_idx = tok_idx.wrapping_add(1);
        }
        if end_of_data(conf, state, &mut v) {
            return found_match(state, &v, match_start);
        }
        return UINT_MAX;
    }
}

#[no_mangle]
pub unsafe extern "C" fn fsm_init(
    pattern: *const c_void,
    len: c_uint,
    gfp_mask: c_uint,
    flags: c_int,
) -> *mut TsConfig {
    if len < TS_FSM_TOKEN_SIZE as c_uint || (len % TS_FSM_TOKEN_SIZE as c_uint) != 0 {
        return EINVAL as isize as *mut TsConfig;
    }
    if (flags & TS_IGNORECASE) != 0 {
        return EINVAL as isize as *mut TsConfig;
    }
    let ntokens = len / TS_FSM_TOKEN_SIZE as c_uint;
    if ntokens < 1 {
        return EINVAL as isize as *mut TsConfig;
    }
    let src = pattern as *const FsmToken;
    let mut i: c_uint = 0;
    while i < ntokens {
        let t = src.add(i as usize);
        if (*t).type_ > TS_FSM_TYPE_MAX || (*t).recur > TS_FSM_RECUR_MAX {
            return EINVAL as isize as *mut TsConfig;
        }
        if (*t).recur == TS_FSM_HEAD_IGNORE
            && (i != 0 || i == ntokens.wrapping_sub(1))
        {
            return EINVAL as isize as *mut TsConfig;
        }
        i = i.wrapping_add(1);
    }
    let total = TS_CONFIG_SIZE
        .wrapping_add(TS_FSM_SIZE)
        .wrapping_add(len as usize);
    let conf = __kmalloc_noprof(total, gfp_mask | __GFP_ZERO) as *mut TsConfig;
    if conf.is_null() {
        return ENOMEM as isize as *mut TsConfig;
    }
    (*conf).flags = flags;
    let fsm = fsm_of(conf);
    *(fsm as *mut c_uint) = ntokens;
    memcpy(tokens_of(fsm) as *mut c_void, pattern, len as usize);
    let mut i: c_uint = 0;
    while i < ntokens {
        let t = tokens_of(fsm).add(i as usize);
        (*t).type_ = *TOKEN_MAP.as_ptr().add((*t).type_ as usize);
        i = i.wrapping_add(1);
    }
    conf
}

#[no_mangle]
pub unsafe extern "C" fn fsm_get_pattern(conf: *mut TsConfig) -> *mut c_void {
    tokens_of(fsm_of(conf)) as *mut c_void
}

#[no_mangle]
pub unsafe extern "C" fn fsm_get_pattern_len(conf: *mut TsConfig) -> c_uint {
    let fsm = fsm_of(conf);
    (*(fsm as *const c_uint)).wrapping_mul(TS_FSM_TOKEN_SIZE as c_uint)
}

#[no_mangle]
pub unsafe extern "C" fn init_fsm() -> c_int {
    let ops = core::ptr::addr_of_mut!(FSM_OPS);
    (*ops).list.next = &mut (*ops).list;
    (*ops).list.prev = &mut (*ops).list;
    (*ops).init = Some(fsm_init);
    (*ops).find = Some(fsm_find);
    (*ops).get_pattern = Some(fsm_get_pattern);
    (*ops).get_pattern_len = Some(fsm_get_pattern_len);
    textsearch_register(ops)
}

#[no_mangle]
pub unsafe extern "C" fn exit_fsm() {
    textsearch_unregister(core::ptr::addr_of_mut!(FSM_OPS));
}

core::arch::global_asm!(
    ".pushsection .initcall6.init,\"a\"",
    ".balign 4",
    ".long init_fsm - .",
    ".popsection",
);

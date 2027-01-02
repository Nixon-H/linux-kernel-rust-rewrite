// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of lib/ts_bm.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(dead_code)]

use core::ffi::{c_char, c_int, c_uint, c_void};

const TS_IGNORECASE: c_int = 2;
const UINT_MAX: c_uint = u32::MAX;
const EINVAL: c_int = -22;
const ENOMEM: c_int = -12;
const __GFP_ZERO: c_uint = 0x100;
const ASIZE: usize = 256;
const TS_CONFIG_SIZE: usize = 32;
const TS_BM_SIZE: usize = 0x410;
const TS_BM_PATLEN_OFF: usize = 8;
const TS_BM_BAD_SHIFT_OFF: usize = 12;
const TS_BM_GOOD_SHIFT_OFF: usize = 0x40c;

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

extern "C" {
    fn __kmalloc_noprof(size: usize, flags: c_uint) -> *mut c_void;
    fn memcpy(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void;
    fn textsearch_register(ops: *mut TsOps) -> c_int;
    fn textsearch_unregister(ops: *mut TsOps);
    static _ctype: [u8; 0];
}

static mut BM_OPS: TsOps = TsOps {
    name: b"bm\0".as_ptr() as *const c_char,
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
unsafe fn toupper(c: u8) -> u8 {
    if (*_ctype.as_ptr().add(c as usize) & 0x02) != 0 {
        c.wrapping_sub(0x20)
    } else {
        c
    }
}

#[inline]
unsafe fn tolower(c: u8) -> u8 {
    if (*_ctype.as_ptr().add(c as usize) & 0x01) != 0 {
        c.wrapping_add(0x20)
    } else {
        c
    }
}

#[inline]
unsafe fn bm_of(conf: *mut TsConfig) -> *mut u8 {
    (conf as *mut u8).add(TS_CONFIG_SIZE)
}

#[inline]
unsafe fn patlen(bm: *mut u8) -> c_uint {
    *(bm.add(TS_BM_PATLEN_OFF) as *const c_uint)
}

#[inline]
unsafe fn pattern(bm: *mut u8) -> *mut u8 {
    *(bm as *const *mut u8)
}

#[inline]
unsafe fn bad_shift(bm: *mut u8) -> *mut c_uint {
    bm.add(TS_BM_BAD_SHIFT_OFF) as *mut c_uint
}

#[inline]
unsafe fn good_shift(bm: *mut u8) -> *mut c_uint {
    bm.add(TS_BM_GOOD_SHIFT_OFF) as *mut c_uint
}

unsafe fn matchpat(pattern: *const u8, patlen: c_uint, text: *const u8, icase: bool) -> c_uint {
    let mut i: c_uint = 0;
    while i < patlen {
        let mut t = *text.wrapping_sub(i as usize);
        if icase {
            t = toupper(t);
        }
        if t != *pattern.wrapping_sub(i as usize) {
            break;
        }
        i = i.wrapping_add(1);
    }
    i
}

#[no_mangle]
pub unsafe extern "C" fn bm_find(conf: *mut TsConfig, state: *mut TsState) -> c_uint {
    let bm = bm_of(conf);
    let plen = patlen(bm);
    let pat = pattern(bm);
    let bshift = bad_shift(bm);
    let gshift = good_shift(bm);
    let icase = ((*conf).flags & TS_IGNORECASE) != 0;
    let mut consumed: c_uint = (*state).offset;

    loop {
        let mut shift: c_int = plen.wrapping_sub(1) as c_int;
        let mut text: *const u8 = core::ptr::null();
        let text_len = match (*conf).get_next_block {
            Some(f) => f(consumed, &mut text, conf, state),
            None => 0,
        };
        if text_len == 0 {
            break;
        }
        while (shift as c_uint) < text_len {
            let i = matchpat(
                pat.add(plen.wrapping_sub(1) as usize),
                plen,
                text.add(shift as usize),
                icase,
            );
            if i == plen {
                return consumed
                    .wrapping_add((shift as c_uint).wrapping_sub(plen.wrapping_sub(1)));
            }
            let idx = (shift as c_uint).wrapping_sub(i);
            let bs = *bshift.add(*text.add(idx as usize) as usize) as c_int;
            let cand1 = shift.wrapping_sub(i as c_int).wrapping_add(bs);
            let cand2 = shift.wrapping_add(*gshift.add(i as usize) as c_int);
            shift = if cand1 > cand2 { cand1 } else { cand2 };
        }
        consumed = consumed.wrapping_add(text_len);
    }
    UINT_MAX
}

unsafe fn subpattern(pattern: *const u8, i: c_int, j: c_int, mut g: c_int) -> c_int {
    let mut x = i.wrapping_add(g).wrapping_sub(1);
    let mut y = j.wrapping_add(g).wrapping_sub(1);
    let mut ret: c_int = 0;
    loop {
        let px = *pattern.offset(x as isize);
        let py = *pattern.offset(y as isize);
        if px != py {
            break;
        }
        x = x.wrapping_sub(1);
        y = y.wrapping_sub(1);
        if y < 0 {
            ret = 1;
            break;
        }
        g = g.wrapping_sub(1);
        if g == 0 {
            ret = (*pattern.offset(i.wrapping_sub(1) as isize)
                != *pattern.offset(j.wrapping_sub(1) as isize)) as c_int;
            break;
        }
    }
    ret
}

unsafe fn compute_prefix_tbl(bm: *mut u8, flags: c_int) {
    let plen = patlen(bm);
    let pat = pattern(bm);
    let bshift = bad_shift(bm);
    let gshift = good_shift(bm);

    let mut i: usize = 0;
    while i < ASIZE {
        *bshift.add(i) = plen;
        i = i.wrapping_add(1);
    }
    let mut i: c_int = 0;
    while (i as c_uint).wrapping_add(1) < plen {
        let idx = *pat.add(i as usize);
        *bshift.add(idx as usize) = plen.wrapping_sub(1).wrapping_sub(i as c_uint);
        if (flags & TS_IGNORECASE) != 0 {
            *bshift.add(tolower(idx) as usize) =
                plen.wrapping_sub(1).wrapping_sub(i as c_uint);
        }
        i = i.wrapping_add(1);
    }

    *gshift = 1;
    let mut i: c_int = 1;
    while (i as c_uint) < plen {
        *gshift.add(i as usize) = plen;
        i = i.wrapping_add(1);
    }
    let mut i: c_int = plen.wrapping_sub(1) as c_int;
    let mut g: c_int = 1;
    while i > 0 {
        let mut j = i.wrapping_sub(1);
        while j >= 1i32.wrapping_sub(g) {
            if subpattern(pat, i, j, g) != 0 {
                *gshift.add(g as usize) = plen
                    .wrapping_sub(j as c_uint)
                    .wrapping_sub(g as c_uint);
                break;
            }
            j = j.wrapping_sub(1);
        }
        g = g.wrapping_add(1);
        i = i.wrapping_sub(1);
    }
}

#[no_mangle]
pub unsafe extern "C" fn bm_init(
    pattern_in: *const c_void,
    len: c_uint,
    gfp_mask: c_uint,
    flags: c_int,
) -> *mut TsConfig {
    if len == 0 {
        return EINVAL as isize as *mut TsConfig;
    }
    if len > 0x3fff_ffff {
        return EINVAL as isize as *mut TsConfig;
    }
    let good_shift_len = len.wrapping_mul(4);
    let total = TS_CONFIG_SIZE
        .wrapping_add(TS_BM_SIZE)
        .wrapping_add(len as usize)
        .wrapping_add(good_shift_len as usize);
    let conf = __kmalloc_noprof(total, gfp_mask | __GFP_ZERO) as *mut TsConfig;
    if conf.is_null() {
        return ENOMEM as isize as *mut TsConfig;
    }
    (*conf).flags = flags;
    let bm = bm_of(conf);
    *(bm.add(TS_BM_PATLEN_OFF) as *mut c_uint) = len;
    let pat = (good_shift(bm) as *mut u8).add(good_shift_len as usize);
    *(bm as *mut *mut u8) = pat;
    if (flags & TS_IGNORECASE) != 0 {
        let src = pattern_in as *const u8;
        let mut i: c_uint = 0;
        while i < len {
            *pat.add(i as usize) = toupper(*src.add(i as usize));
            i = i.wrapping_add(1);
        }
    } else {
        memcpy(pat as *mut c_void, pattern_in, len as usize);
    }
    compute_prefix_tbl(bm, flags);
    conf
}

#[no_mangle]
pub unsafe extern "C" fn bm_get_pattern(conf: *mut TsConfig) -> *mut c_void {
    pattern(bm_of(conf)) as *mut c_void
}

#[no_mangle]
pub unsafe extern "C" fn bm_get_pattern_len(conf: *mut TsConfig) -> c_uint {
    patlen(bm_of(conf))
}

#[no_mangle]
pub unsafe extern "C" fn init_bm() -> c_int {
    let ops = core::ptr::addr_of_mut!(BM_OPS);
    (*ops).list.next = &mut (*ops).list;
    (*ops).list.prev = &mut (*ops).list;
    (*ops).init = Some(bm_init);
    (*ops).find = Some(bm_find);
    (*ops).get_pattern = Some(bm_get_pattern);
    (*ops).get_pattern_len = Some(bm_get_pattern_len);
    textsearch_register(ops)
}

#[no_mangle]
pub unsafe extern "C" fn exit_bm() {
    textsearch_unregister(core::ptr::addr_of_mut!(BM_OPS));
}

core::arch::global_asm!(
    ".pushsection .initcall6.init,\"a\"",
    ".balign 4",
    ".long init_bm - .",
    ".popsection",
);

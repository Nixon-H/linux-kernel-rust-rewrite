// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of lib/ts_kmp.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(dead_code)]

use core::ffi::{c_char, c_int, c_uint, c_void};

const TS_IGNORECASE: c_int = 2;
const UINT_MAX: c_uint = u32::MAX;
const EINVAL: c_int = -22;
const ENOMEM: c_int = -12;
const __GFP_ZERO: c_uint = 0x100;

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

const TS_CONFIG_SIZE: usize = 32;
const TS_KMP_PATTERN_LEN_OFF: usize = 8;
const TS_KMP_PREFIX_OFF: usize = 12;

extern "C" {
    fn __kmalloc_noprof(size: usize, flags: c_uint) -> *mut c_void;
    fn memcpy(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void;
    fn textsearch_register(ops: *mut TsOps) -> c_int;
    fn textsearch_unregister(ops: *mut TsOps);
    static _ctype: [u8; 0];
}

static mut KMP_OPS: TsOps = TsOps {
    name: b"kmp\0".as_ptr() as *const c_char,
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
unsafe fn kmp_of(conf: *mut TsConfig) -> *mut u8 {
    (conf as *mut u8).add(TS_CONFIG_SIZE)
}

#[inline]
unsafe fn pattern_len(kmp: *mut u8) -> c_uint {
    *(kmp.add(TS_KMP_PATTERN_LEN_OFF) as *const c_uint)
}

#[inline]
unsafe fn prefix_tbl(kmp: *mut u8) -> *mut c_uint {
    kmp.add(TS_KMP_PREFIX_OFF) as *mut c_uint
}

#[inline]
unsafe fn pattern_ptr(kmp: *mut u8) -> *mut u8 {
    *(kmp as *const *mut u8)
}

unsafe fn compute_prefix_tbl(pattern: *const u8, len: c_uint, tbl: *mut c_uint, flags: c_int) {
    let icase = (flags & TS_IGNORECASE) != 0;
    let mut k: c_uint = 0;
    let mut q: c_uint = 1;
    while q < len {
        loop {
            if k == 0 {
                break;
            }
            let pk = if icase {
                toupper(*pattern.add(k as usize))
            } else {
                *pattern.add(k as usize)
            };
            let pq = if icase {
                toupper(*pattern.add(q as usize))
            } else {
                *pattern.add(q as usize)
            };
            if pk == pq {
                break;
            }
            k = *tbl.add(k.wrapping_sub(1) as usize);
        }
        let pk = if icase {
            toupper(*pattern.add(k as usize))
        } else {
            *pattern.add(k as usize)
        };
        let pq = if icase {
            toupper(*pattern.add(q as usize))
        } else {
            *pattern.add(q as usize)
        };
        if pk == pq {
            k = k.wrapping_add(1);
        }
        *tbl.add(q as usize) = k;
        q = q.wrapping_add(1);
    }
}

#[no_mangle]
pub unsafe extern "C" fn kmp_find(conf: *mut TsConfig, state: *mut TsState) -> c_uint {
    let kmp = kmp_of(conf);
    let plen = pattern_len(kmp);
    let pat = pattern_ptr(kmp);
    let tbl = prefix_tbl(kmp);
    let icase = ((*conf).flags & TS_IGNORECASE) != 0;
    let mut q: c_uint = 0;
    let mut consumed: c_uint = (*state).offset;

    loop {
        let mut text: *const u8 = core::ptr::null();
        let text_len = match (*conf).get_next_block {
            Some(f) => f(consumed, &mut text, conf, state),
            None => 0,
        };
        if text_len == 0 {
            break;
        }
        let mut i: c_uint = 0;
        while i < text_len {
            let ti = *text.add(i as usize);
            let tch = if icase { toupper(ti) } else { ti };
            while q > 0 && *pat.add(q as usize) != tch {
                q = *tbl.add(q.wrapping_sub(1) as usize);
            }
            if *pat.add(q as usize) == tch {
                q = q.wrapping_add(1);
            }
            if q == plen {
                (*state).offset = consumed.wrapping_add(i).wrapping_add(1);
                return (*state).offset.wrapping_sub(plen);
            }
            i = i.wrapping_add(1);
        }
        consumed = consumed.wrapping_add(text_len);
    }
    UINT_MAX
}

#[no_mangle]
pub unsafe extern "C" fn kmp_init(
    pattern: *const c_void,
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
    let prefix_tbl_len = len.wrapping_mul(4);
    let priv_size = 16usize
        .wrapping_add(len as usize)
        .wrapping_add(prefix_tbl_len as usize);
    let conf = __kmalloc_noprof(
        TS_CONFIG_SIZE.wrapping_add(priv_size),
        gfp_mask | __GFP_ZERO,
    ) as *mut TsConfig;
    if conf.is_null() {
        return ENOMEM as isize as *mut TsConfig;
    }
    (*conf).flags = flags;
    let kmp = kmp_of(conf);
    *(kmp.add(TS_KMP_PATTERN_LEN_OFF) as *mut c_uint) = len;
    compute_prefix_tbl(pattern as *const u8, len, prefix_tbl(kmp), flags);
    let pat = (prefix_tbl(kmp) as *mut u8).add(prefix_tbl_len as usize);
    *(kmp as *mut *mut u8) = pat;
    if (flags & TS_IGNORECASE) != 0 {
        let src = pattern as *const u8;
        let mut i: c_uint = 0;
        while i < len {
            *pat.add(i as usize) = toupper(*src.add(i as usize));
            i = i.wrapping_add(1);
        }
    } else {
        memcpy(pat as *mut c_void, pattern, len as usize);
    }
    conf
}

#[no_mangle]
pub unsafe extern "C" fn kmp_get_pattern(conf: *mut TsConfig) -> *mut c_void {
    pattern_ptr(kmp_of(conf)) as *mut c_void
}

#[no_mangle]
pub unsafe extern "C" fn kmp_get_pattern_len(conf: *mut TsConfig) -> c_uint {
    pattern_len(kmp_of(conf))
}

#[no_mangle]
pub unsafe extern "C" fn init_kmp() -> c_int {
    let ops = core::ptr::addr_of_mut!(KMP_OPS);
    (*ops).list.next = &mut (*ops).list;
    (*ops).list.prev = &mut (*ops).list;
    (*ops).init = Some(kmp_init);
    (*ops).find = Some(kmp_find);
    (*ops).get_pattern = Some(kmp_get_pattern);
    (*ops).get_pattern_len = Some(kmp_get_pattern_len);
    textsearch_register(ops)
}

#[no_mangle]
pub unsafe extern "C" fn exit_kmp() {
    textsearch_unregister(core::ptr::addr_of_mut!(KMP_OPS));
}

core::arch::global_asm!(
    ".pushsection .initcall6.init,\"a\"",
    ".balign 4",
    ".long init_kmp - .",
    ".popsection",
);

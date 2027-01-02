// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of lib/parser.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};

const EINVAL: c_int = -22;
const ERANGE: c_int = -34;
const MAX_OPT_ARGS: usize = 3;
const NUMBER_BUF_LEN: usize = 24;
const GFP_KERNEL: c_uint = 0xcc0;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Substring {
    pub from: *mut c_char,
    pub to: *mut c_char,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MatchToken {
    pub token: c_int,
    pub pattern: *const c_char,
}

extern "C" {
    fn strchr(s: *const c_char, c: c_int) -> *mut c_char;
    fn strcmp(s1: *const c_char, s2: *const c_char) -> c_int;
    fn strncmp(s1: *const c_char, s2: *const c_char, n: usize) -> c_int;
    fn strlen(s: *const c_char) -> usize;
    fn memcpy(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void;
    fn simple_strtoul(cp: *const c_char, endp: *mut *mut c_char, base: c_uint) -> c_ulong;
    fn simple_strtol(cp: *const c_char, endp: *mut *mut c_char, base: c_uint) -> c_long;
    fn kstrtoull(s: *const c_char, base: c_uint, res: *mut u64) -> c_int;
    fn kstrtouint(s: *const c_char, base: c_uint, res: *mut c_uint) -> c_int;
    fn kmemdup_nul(s: *const c_char, len: usize, gfp: c_uint) -> *mut c_char;
}

#[inline]
unsafe fn isdigit(c: c_char) -> bool {
    (c as u8) >= b'0' && (c as u8) <= b'9'
}

#[inline]
unsafe fn match_one(
    mut s: *mut c_char,
    mut p: *const c_char,
    args: *mut Substring,
) -> c_int {
    if p.is_null() {
        return 1;
    }
    let mut argc: usize = 0;
    loop {
        let mut len: c_int = -1;
        let meta = strchr(p, b'%' as c_int) as *const c_char;
        if meta.is_null() {
            return if strcmp(p, s) == 0 { 1 } else { 0 };
        }
        let diff = meta.offset_from(p) as usize;
        if strncmp(p, s, diff) != 0 {
            return 0;
        }
        s = s.wrapping_add(diff);
        p = meta.wrapping_add(1);

        if isdigit(*p) {
            let mut endp: *mut c_char = core::ptr::null_mut();
            len = simple_strtoul(p, &mut endp, 10) as c_int;
            p = endp;
        } else if *p as u8 == b'%' {
            let c = *s;
            s = s.wrapping_add(1);
            if c as u8 != b'%' {
                return 0;
            }
            p = p.wrapping_add(1);
            continue;
        }

        if argc >= MAX_OPT_ARGS {
            return 0;
        }
        let a = args.wrapping_add(argc);
        (*a).from = s;
        let spec = *p;
        p = p.wrapping_add(1);
        match spec as u8 {
            b's' => {
                let str_len = strlen(s);
                if str_len == 0 {
                    return 0;
                }
                if len == -1 || (len as usize) > str_len {
                    len = str_len as c_int;
                }
                (*a).to = s.wrapping_add(len as usize);
            }
            b'd' => {
                let mut endp: *mut c_char = core::ptr::null_mut();
                simple_strtol(s, &mut endp, 0);
                (*a).to = endp;
                if (*a).to == (*a).from {
                    return 0;
                }
            }
            b'u' => {
                let mut endp: *mut c_char = core::ptr::null_mut();
                simple_strtoul(s, &mut endp, 0);
                (*a).to = endp;
                if (*a).to == (*a).from {
                    return 0;
                }
            }
            b'o' => {
                let mut endp: *mut c_char = core::ptr::null_mut();
                simple_strtoul(s, &mut endp, 8);
                (*a).to = endp;
                if (*a).to == (*a).from {
                    return 0;
                }
            }
            b'x' => {
                let mut endp: *mut c_char = core::ptr::null_mut();
                simple_strtoul(s, &mut endp, 16);
                (*a).to = endp;
                if (*a).to == (*a).from {
                    return 0;
                }
            }
            _ => return 0,
        }
        s = (*a).to;
        argc = argc.wrapping_add(1);
    }
}

#[no_mangle]
pub unsafe extern "C" fn match_token(
    s: *mut c_char,
    table: *const MatchToken,
    args: *mut Substring,
) -> c_int {
    let mut p = table;
    while match_one(s, (*p).pattern, args) == 0 {
        p = p.wrapping_add(1);
    }
    (*p).token
}

unsafe fn match_number(s: *mut Substring, result: *mut c_int, base: c_int) -> c_int {
    let mut buf = [0 as c_char; NUMBER_BUF_LEN];
    if match_strlcpy(buf.as_mut_ptr(), s, NUMBER_BUF_LEN) >= NUMBER_BUF_LEN {
        return ERANGE;
    }
    let mut endp: *mut c_char = core::ptr::null_mut();
    let val = simple_strtol(buf.as_ptr(), &mut endp, base as c_uint);
    if endp == buf.as_mut_ptr() {
        EINVAL
    } else if val < (i32::MIN as c_long) || val > (i32::MAX as c_long) {
        ERANGE
    } else {
        *result = val as c_int;
        0
    }
}

unsafe fn match_u64int(s: *mut Substring, result: *mut u64, base: c_int) -> c_int {
    let mut buf = [0 as c_char; NUMBER_BUF_LEN];
    if match_strlcpy(buf.as_mut_ptr(), s, NUMBER_BUF_LEN) >= NUMBER_BUF_LEN {
        return ERANGE;
    }
    let mut val: u64 = 0;
    let ret = kstrtoull(buf.as_ptr(), base as c_uint, &mut val);
    if ret == 0 {
        *result = val;
    }
    ret
}

#[no_mangle]
pub unsafe extern "C" fn match_int(s: *mut Substring, result: *mut c_int) -> c_int {
    match_number(s, result, 0)
}

#[no_mangle]
pub unsafe extern "C" fn match_uint(s: *mut Substring, result: *mut c_uint) -> c_int {
    let mut buf = [0 as c_char; NUMBER_BUF_LEN];
    if match_strlcpy(buf.as_mut_ptr(), s, NUMBER_BUF_LEN) >= NUMBER_BUF_LEN {
        return ERANGE;
    }
    kstrtouint(buf.as_ptr(), 10, result)
}

#[no_mangle]
pub unsafe extern "C" fn match_u64(s: *mut Substring, result: *mut u64) -> c_int {
    match_u64int(s, result, 0)
}

#[no_mangle]
pub unsafe extern "C" fn match_octal(s: *mut Substring, result: *mut c_int) -> c_int {
    match_number(s, result, 8)
}

#[no_mangle]
pub unsafe extern "C" fn match_hex(s: *mut Substring, result: *mut c_int) -> c_int {
    match_number(s, result, 16)
}

#[no_mangle]
pub unsafe extern "C" fn match_wildcard(
    pattern: *const c_char,
    str_: *const c_char,
) -> bool {
    let mut str_base = str_;
    let mut s = str_;
    let mut p = pattern;
    let mut pat = pattern;
    let mut star = false;

    while *s != 0 {
        match *p as u8 {
            b'?' => {
                s = s.wrapping_add(1);
                p = p.wrapping_add(1);
            }
            b'*' => {
                star = true;
                str_base = s;
                p = p.wrapping_add(1);
                if *p == 0 {
                    return true;
                }
                pat = p;
            }
            _ => {
                if *s == *p {
                    s = s.wrapping_add(1);
                    p = p.wrapping_add(1);
                } else {
                    if !star {
                        return false;
                    }
                    str_base = str_base.wrapping_add(1);
                    s = str_base;
                    p = pat;
                }
            }
        }
    }
    while *p as u8 == b'*' {
        p = p.wrapping_add(1);
    }
    *p == 0
}

#[no_mangle]
pub unsafe extern "C" fn match_strlcpy(
    dest: *mut c_char,
    src: *const Substring,
    size: usize,
) -> usize {
    let ret = (*src).to.offset_from((*src).from) as usize;
    if size != 0 {
        let len = if ret >= size { size.wrapping_sub(1) } else { ret };
        memcpy(dest as *mut c_void, (*src).from as *const c_void, len);
        *dest.wrapping_add(len) = 0;
    }
    ret
}

#[no_mangle]
pub unsafe extern "C" fn match_strdup(s: *const Substring) -> *mut c_char {
    kmemdup_nul(
        (*s).from,
        (*s).to.offset_from((*s).from) as usize,
        GFP_KERNEL,
    )
}

kernel::export_c_symbol!(match_token);
kernel::export_c_symbol!(match_int);
kernel::export_c_symbol!(match_uint);
kernel::export_c_symbol!(match_u64);
kernel::export_c_symbol!(match_octal);
kernel::export_c_symbol!(match_hex);
kernel::export_c_symbol!(match_wildcard);
kernel::export_c_symbol!(match_strlcpy);
kernel::export_c_symbol!(match_strdup);

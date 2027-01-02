// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of lib/argv_split.c.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ptr;
use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_void};

const KMALLOC_MAX_SIZE_MINUS_1: usize = 0x3fffff;
const SPACE_MASK: u8 = 0x20;

#[inline(always)]
unsafe fn is_space(c: c_char) -> bool {
    let table = ptr::addr_of!(bindings::_ctype) as *const u8;
    (ptr::read(table.add(c as u8 as usize)) & SPACE_MASK) != 0
}

unsafe fn count_argc(mut s: *const c_char) -> c_int {
    let mut count: c_int = 0;
    let mut was_space = true;
    while *s != 0 {
        if is_space(*s) {
            was_space = true;
        } else if was_space {
            was_space = false;
            count = count.wrapping_add(1);
        }
        s = s.add(1);
    }
    count
}

#[no_mangle]
pub unsafe extern "C" fn argv_free(mut argv: *mut *mut c_char) {
    argv = argv.sub(1);
    bindings::kfree(*argv as *const c_void);
    bindings::kfree(argv as *const c_void);
}

#[no_mangle]
pub unsafe extern "C" fn argv_split(
    gfp: bindings::gfp_t,
    str_: *const c_char,
    argcp: *mut c_int,
) -> *mut *mut c_char {
    let argv_str = bindings::kstrndup(str_, KMALLOC_MAX_SIZE_MINUS_1, gfp);
    if argv_str.is_null() {
        return ptr::null_mut();
    }

    let argc = count_argc(argv_str);
    let count = (argc as usize).wrapping_add(2);
    let argv = bindings::__kmalloc_noprof(count.wrapping_mul(8), gfp) as *mut *mut c_char;
    if argv.is_null() {
        bindings::kfree(argv_str as *const c_void);
        return ptr::null_mut();
    }

    *argv = argv_str;
    let argv_ret = argv.add(1);
    let mut cur = argv_ret;
    let mut p = argv_str;
    let mut was_space = true;
    while *p != 0 {
        if is_space(*p) {
            was_space = true;
            *p = 0;
        } else if was_space {
            was_space = false;
            *cur = p;
            cur = cur.add(1);
        }
        p = p.add(1);
    }
    *cur = ptr::null_mut();

    if !argcp.is_null() {
        *argcp = argc;
    }
    argv_ret
}

kernel::export_c_symbol!(argv_free);
kernel::export_c_symbol!(argv_split);

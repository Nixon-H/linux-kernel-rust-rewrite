// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of lib/kasprintf.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_char, c_int, c_uint, c_void, VaList};

const NUMA_NO_NODE: c_int = -1;

extern "C" {
    fn vsnprintf(buf: *mut c_char, size: usize, fmt: *const c_char, ap: VaList<'_>) -> c_int;
    fn __kmalloc_node_track_caller_noprof(
        size: usize,
        flags: c_uint,
        node: c_int,
        caller: usize,
    ) -> *mut c_void;
    fn kstrdup_const(s: *const c_char, gfp: c_uint) -> *const c_char;
    fn strchr(s: *const c_char, c: c_int) -> *mut c_char;
    fn strcmp(s1: *const c_char, s2: *const c_char) -> c_int;
}

#[no_mangle]
pub unsafe extern "C" fn kvasprintf(
    gfp: c_uint,
    fmt: *const c_char,
    ap: VaList<'_>,
) -> *mut c_char {
    let aq = ap.clone();
    let first = vsnprintf(core::ptr::null_mut(), 0, fmt, aq) as c_uint;
    let size = first.wrapping_add(1) as usize;
    let p = __kmalloc_node_track_caller_noprof(size, gfp, NUMA_NO_NODE, 0) as *mut c_char;
    if p.is_null() {
        return core::ptr::null_mut();
    }
    let _second = vsnprintf(p, size, fmt, ap);
    p
}

#[no_mangle]
pub unsafe extern "C" fn kvasprintf_const(
    gfp: c_uint,
    fmt: *const c_char,
    mut ap: VaList<'_>,
) -> *const c_char {
    if strchr(fmt, b'%' as c_int).is_null() {
        return kstrdup_const(fmt, gfp);
    }
    let cmp = core::hint::black_box(strcmp as unsafe extern "C" fn(*const c_char, *const c_char) -> c_int);
    if cmp(fmt, b"%s\0".as_ptr() as *const c_char) == 0 {
        let s = ap.next_arg::<*const c_char>();
        return kstrdup_const(s, gfp);
    }
    kvasprintf(gfp, fmt, ap)
}

#[no_mangle]
pub unsafe extern "C" fn kasprintf(
    gfp: c_uint,
    fmt: *const c_char,
    args: ...,
) -> *mut c_char {
    kvasprintf(gfp, fmt, args)
}

kernel::export_c_symbol!(kvasprintf);
kernel::export_c_symbol!(kvasprintf_const);
kernel::export_c_symbol!(kasprintf);

// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of lib/memcat_p.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::c_void;
use kernel::ffi::{c_int, c_uint};

extern "C" {
    fn __kmalloc_noprof(size: usize, flags: c_uint) -> *mut c_void;
}

#[no_mangle]
pub unsafe extern "C" fn __memcat_p(a: *mut *mut c_void, b: *mut *mut c_void) -> *mut *mut c_void {
    let count_a = count_a(a);
    let count_b = count_b(b);
    let nr = count_a.wrapping_add(count_b);
    let total = nr.wrapping_add(1);
    if total < 0 {
        return core::ptr::null_mut();
    }
    let new = __kmalloc_noprof((total as usize) << 3, 0xcc0) as *mut *mut c_void;
    if new.is_null() {
        return core::ptr::null_mut();
    }
    let mut i: c_int = 0;
    while i < nr {
        let src = if i < count_a {
            a.offset(i as isize)
        } else {
            b.offset(i.wrapping_sub(count_a) as isize)
        };
        *new.offset(i as isize) = *src;
        i = i.wrapping_add(1);
    }
    *new.offset(nr as isize) = core::ptr::null_mut();
    new
}

unsafe fn count_a(mut p: *mut *mut c_void) -> c_int {
    let mut n: c_int = 0;
    while !(*p).is_null() {
        n = n.wrapping_add(1);
        p = p.offset(1);
    }
    n
}

unsafe fn count_b(mut p: *mut *mut c_void) -> c_int {
    let mut n: c_int = 0;
    while !(*p).is_null() {
        n = n.wrapping_add(1);
        p = p.offset(1);
    }
    n
}

kernel::export_c_symbol_gpl!(__memcat_p);

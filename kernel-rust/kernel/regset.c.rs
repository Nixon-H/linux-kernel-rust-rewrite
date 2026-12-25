// SPDX-License-Identifier: GPL-2.0-only
#![allow(improper_ctypes)]
//! kernel/regset.c — exact Rust transcription.
//!
//! The user_regset access helpers — ptrace/coredump register-note surface.
//!
//! Composition resolutions:
//! - kvzalloc/copy_to_user/kvfree all present in the shim/binding layer.
//! - membuf passed BY VALUE per user_regset_get2_fn typedef — the compound
//!   literal (struct membuf){.p = p, .left = size} transcribed as struct
//!   construction; identical ABI (small struct in registers per SysV).
//! - regset->regset_get is an Option fn pointer in bindgen — null check
//!   exact via is_none/some decomposition.
//! - size clamping arithmetic unsigned exact; `size - res` mixes unsigned
//!   and int in upstream — C usual arithmetic conversions: res converted to
//!   unsigned, result unsigned, then truncated to int on return. Rust
//!   transcription makes the conversions explicit and documents them.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};

const EOPNOTSUPP: c_int = 95;
const ENOMEM: c_int = 12;
const EFAULT: c_int = 14;

/// __regset_get — exact transcription.
unsafe fn __regset_get(
    target: *mut bindings::task_struct,
    regset: *const bindings::user_regset,
    mut size: c_uint,
    data: *mut *mut c_void,
) -> c_int {
    unsafe {
        let mut p = *data;
        let mut to_free: *mut c_void = core::ptr::null_mut();

        if (*regset).regset_get.is_none() {
            return -EOPNOTSUPP;
        }
        if size > (*regset).n.wrapping_mul((*regset).size) {
            size = (*regset).n.wrapping_mul((*regset).size);
        }
        if p.is_null() {
            p = bindings::kvzalloc(size as c_ulong, bindings::GFP_KERNEL);
            to_free = p;
            if p.is_null() {
                return -ENOMEM;
            }
        }
        let res = ((*regset).regset_get.expect("checked non-null above"))(
            target,
            regset,
            bindings::membuf {
                p: p as *mut c_void,
                left: size as usize,
            },
        );
        if res < 0 {
            bindings::kvfree(to_free);
            return res;
        }
        *data = p;
        // size - res: unsigned arithmetic then int truncation, exact per C
        // usual arithmetic conversions.
        (size.wrapping_sub(res as c_uint)) as c_int
    }
}

/// regset_get — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn regset_get(
    target: *mut bindings::task_struct,
    regset: *const bindings::user_regset,
    size: c_uint,
    mut data: *mut c_void,
) -> c_int {
    unsafe { __regset_get(target, regset, size, core::ptr::addr_of_mut!(data)) }
}
kernel::export_c_symbol!(regset_get);


/// regset_get_alloc — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn regset_get_alloc(
    target: *mut bindings::task_struct,
    regset: *const bindings::user_regset,
    size: c_uint,
    data: *mut *mut c_void,
) -> c_int {
    unsafe {
        *data = core::ptr::null_mut();
        __regset_get(target, regset, size, data)
    }
}
kernel::export_c_symbol!(regset_get_alloc);


/// copy_regset_to_user - fetch a thread's user_regset data into user memory.
/// Exact transcription. The __user annotation is noise in C — copy_to_user
/// performs the access validation.
#[no_mangle]
pub unsafe extern "C" fn copy_regset_to_user(
    target: *mut bindings::task_struct,
    view: *const bindings::user_regset_view,
    setno: c_uint,
    _offset: c_uint,
    size: c_uint,
    data: *mut c_void,
) -> c_int {
    unsafe {
        let regset = (*view).regsets.add(setno as usize);
        let mut buf: *mut c_void = core::ptr::null_mut();
        let mut ret = regset_get_alloc(target, regset, size, core::ptr::addr_of_mut!(buf));
        if ret > 0 {
            ret = if bindings::copy_to_user(data, buf as *const c_void, ret as c_ulong) != 0 {
                -EFAULT
            } else {
                0
            };
        }
        bindings::kvfree(buf);
        ret
    }
}

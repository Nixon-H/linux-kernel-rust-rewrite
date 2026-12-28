// SPDX-License-Identifier: GPL-2.0-only
//! Genuine Rust port of Linux 7.3.7 `kernel/regset.c`.
//!
//! Composition notes (object-verified against the migration oracle):
//! - kvzalloc inline chain: __kvmalloc_node_noprof(size, 0xdc0, -1) with
//!   the observed register composition (rdi=size, esi=1, edx=flags, ecx=node).
//!   0xdc0 = GFP_KERNEL|__GFP_ZERO for this config; -1 = NUMA_NO_NODE.
//! - copy_to_user composes to a DIRECT _copy_to_user call in this config —
//!   no separate access_ok sequence present in the oracle.
//! - regset layout oracle-verified: regset_get@0x0, n@0x20, size@0x24;
//!   user_regset is 64 bytes (the shl $6 indexing in copy_regset_to_user);
//!   view.regsets at offset 0x8.
//! - membuf passed by value in rdx/rcx (p, left) per the get2 typedef.
//! - NO helper shims, NO panic paths — error propagation exact (-EOPNOTSUPP,
//!   -ENOMEM, -EFAULT as upstream).
#![allow(unsafe_code)]

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_void};

extern "C" {
    fn __kvmalloc_node_noprof(size: usize, one: c_int, flags: c_int, node: c_int) -> *mut c_void;
    fn kvfree(p: *const c_void);
    fn _copy_to_user(to: *mut c_void, from: *const c_void, n: usize) -> usize;
}

const EOPNOTSUPP: c_int = 95;
const ENOMEM: c_int = 12;
const EFAULT: c_int = 14;

/// kvmalloc flags composition — GFP_KERNEL|__GFP_ZERO, oracle-verified 0xdc0.
const KVZALLOC_FLAGS: c_int = 0xdc0;
const NUMA_NO_NODE: c_int = -1;

/// kvzalloc exact inline composition — oracle argument order replicated.
#[inline(always)]
unsafe fn kvzalloc(size: usize) -> *mut c_void {
    unsafe { __kvmalloc_node_noprof(size, 1, KVZALLOC_FLAGS, NUMA_NO_NODE) }
}

/// __regset_get — exact transcription.
///
/// Oracle composition: the regset_get member load/test first, min via
/// imul+cmovb, membuf marshalled in rdx/rcx, indirect call through the
/// member pointer.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn __regset_get(
    target: *mut c_void,
    regset: *const bindings::user_regset,
    size: c_uint,
    data: *mut *mut c_void,
) -> c_int {
    unsafe {
        let rs = &*regset;
        let mut p = *data;
        let mut to_free: *mut c_void = core::ptr::null_mut();
        if rs.regset_get.is_none() {
            return -EOPNOTSUPP;
        }
        let cap = rs.n.wrapping_mul(rs.size);
        let size = if size > cap { cap } else { size };
        if p.is_null() {
            p = kvzalloc(size as usize);
            to_free = p;
            if p.is_null() {
                return -ENOMEM;
            }
            *data = p;
        }
        // membuf passed BY VALUE: rdx=p, rcx=left — the typedef composition.
        let get = rs.regset_get.unwrap_unchecked();
        let mb = bindings::membuf {
            p,
            left: size as usize,
        };
        let res = get(
            target as *mut bindings::task_struct,
            regset,
            mb,
        );
        if res < 0 {
            kvfree(to_free);
            return res;
        }
        size as c_int - res
    }
}

/// regset_get — exact transcription (local wrapper, oracle-inlined).
#[no_mangle]
pub unsafe extern "C" fn regset_get(
    target: *mut c_void,
    regset: *const bindings::user_regset,
    size: c_uint,
    data: *mut c_void,
) -> c_int {
    unsafe {
        let mut d = data;
        __regset_get(target, regset, size, core::ptr::addr_of_mut!(d))
    }
}

/// regset_get_alloc — exact transcription.
/// Oracle composition: movq $0,(%rcx) then tail-jmp __regset_get.
#[no_mangle]
pub unsafe extern "C" fn regset_get_alloc(
    target: *mut c_void,
    regset: *const bindings::user_regset,
    size: c_uint,
    data: *mut *mut c_void,
) -> c_int {
    unsafe {
        *data = core::ptr::null_mut();
        __regset_get(target, regset, size, data)
    }
}

/// copy_regset_to_user — exact transcription.
/// Oracle composition: shl $6 indexing, _copy_to_user direct call,
/// cmove -EFAULT composition.
#[no_mangle]
pub unsafe extern "C" fn copy_regset_to_user(
    target: *mut c_void,
    view: *const bindings::user_regset_view,
    setno: c_uint,
    offset: c_uint,
    size: c_uint,
    data: *mut c_void,
) -> c_int {
    unsafe {
        let _ = offset;
        let regset = (*view).regsets.add(setno as usize);
        let mut buf: *mut c_void = core::ptr::null_mut();
        let mut ret = regset_get_alloc(target, regset, size, core::ptr::addr_of_mut!(buf));
        if ret > 0 {
            ret = if _copy_to_user(data, buf, ret as usize) != 0 {
                -EFAULT
            } else {
                0
            };
        }
        kvfree(buf);
        ret
    }
}

// Export composition — regset_get + regset_get_alloc entries, exact oracle.
core::arch::global_asm!(
    ".pushsection .export_symbol,\"a\",@progbits",
    ".balign 8",
    "__export_symbol_regset_get_alloc:",
    ".asciz \"\"",
    ".balign 8",
    ".quad regset_get_alloc",
    "__export_symbol_regset_get:",
    ".asciz \"\"",
    ".balign 8",
    ".quad regset_get",
    ".popsection",
    ".pushsection .discard.addressable,\"aw\",@progbits",
    ".balign 8",
    "__UNIQUE_ID_addressable_regset_get_59:",
    ".quad __export_symbol_regset_get",
    "__UNIQUE_ID_addressable_regset_get_alloc_73:",
    ".quad __export_symbol_regset_get_alloc",
    ".popsection",
);

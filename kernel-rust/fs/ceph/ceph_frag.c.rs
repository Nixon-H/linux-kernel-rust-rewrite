// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of fs/ceph/ceph_frag.c.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(unsafe_op_in_unsafe_fn)]

use kernel::ffi::c_int;

#[inline(always)]
fn frag_value(f: u32) -> u32 {
    f & 0xffffff
}

#[inline(always)]
fn frag_bits(f: u32) -> u32 {
    f >> 24
}

#[no_mangle]
pub unsafe extern "C" fn ceph_frag_compare(a: u32, b: u32) -> c_int {
    let va = frag_value(a);
    let vb = frag_value(b);
    if va < vb {
        return -1;
    }
    if va > vb {
        return 1;
    }
    let va = frag_bits(a);
    let vb = frag_bits(b);
    if va < vb {
        return -1;
    }
    if va > vb {
        return 1;
    }
    0
}

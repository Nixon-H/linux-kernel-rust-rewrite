// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of kernel/bpf/bpf_lsm_proto.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_int, c_ulong, c_void};

#[no_mangle]
pub unsafe extern "C" fn bpf_lsm_mmap_file(
    _file: *mut c_void,
    _reqprot: c_ulong,
    _prot: c_ulong,
    _flags: c_ulong,
) -> c_int {
    0
}

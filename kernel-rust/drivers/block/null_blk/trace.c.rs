// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of drivers/block/null_blk/trace.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::c_char;

#[repr(C)]
struct SeqBuf {
    buffer: *mut c_char,
    size: usize,
    len: usize,
}

#[repr(C)]
pub struct TraceSeq {
    seq: SeqBuf,
    readpos: usize,
    full: i32,
    buffer: [c_char; 0],
}

#[inline]
unsafe fn seq_buf_used(s: *const SeqBuf) -> u32 {
    if (*s).len < (*s).size {
        (*s).len as u32
    } else {
        (*s).size as u32
    }
}

#[inline]
unsafe fn trace_seq_buffer_ptr(s: *mut TraceSeq) -> *mut c_char {
    (*s).buffer.as_mut_ptr().add(seq_buf_used(&(*s).seq) as usize)
}

#[no_mangle]
pub unsafe extern "C" fn nullb_trace_disk_name(
    p: *mut TraceSeq,
    name: *mut c_char,
) -> *const c_char {
    let ret = trace_seq_buffer_ptr(p);
    if !name.is_null() && *name != 0 {
    }
    ret
}

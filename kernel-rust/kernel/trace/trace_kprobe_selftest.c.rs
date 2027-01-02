// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of kernel/trace/trace_kprobe_selftest.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

#[no_mangle]
pub unsafe extern "C" fn kprobe_trace_selftest_target(
    a1: i32,
    a2: i32,
    a3: i32,
    a4: i32,
    a5: i32,
    a6: i32,
) -> i32 {
    a1.wrapping_add(a2)
        .wrapping_add(a3)
        .wrapping_add(a4)
        .wrapping_add(a5)
        .wrapping_add(a6)
}

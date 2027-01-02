// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of kernel/trace/trace_selftest_dynamic.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

#[inline(never)]
#[no_mangle]
pub unsafe extern "C" fn trace_selftest_dynamic_test_func() -> i32 {
    0
}

#[inline(never)]
#[no_mangle]
pub unsafe extern "C" fn trace_selftest_dynamic_test_func2() -> i32 {
    0
}

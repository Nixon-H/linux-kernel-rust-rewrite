// SPDX-License-Identifier: GPL-2.0
#![allow(improper_ctypes)]
//! kernel/static_call.c — exact Rust transcription.
//!
//! The static-call return-zero trampolines. The bulk of static-call
//! machinery lives in static_call_inline.c (separate future batch).

use kernel::ffi::c_long;

/// Return-zero trampoline target for static-call sites.
#[no_mangle]
pub extern "C" fn __static_call_return0() -> c_long {
    0
}

kernel::export_c_symbol_gpl!(__static_call_return0);

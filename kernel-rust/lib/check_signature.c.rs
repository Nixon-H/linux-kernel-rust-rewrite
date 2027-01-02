// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of lib/check_signature.c.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_int, c_void};

/// Upstream `int check_signature(...)`.
///
/// # Safety
///
/// `io_addr` must point to a readable MMIO region of at least `length` bytes,
/// and `signature` must point to a readable `length`-byte buffer. The function
/// performs volatile byte reads through `io_addr` and unchecked pointer
/// arithmetic, matching the upstream MMIO signature check.
#[no_mangle]
pub unsafe extern "C" fn check_signature(
    io_addr: *const c_void,
    signature: *const u8,
    length: c_int,
) -> c_int {
    let mut addr = io_addr as *const u8;
    let mut sig = signature;
    let mut len = length;
    loop {
        let old = len;
        len = len.wrapping_sub(1);
        if old == 0 {
            break;
        }
        if core::ptr::read_volatile(addr) != *sig {
            return 0;
        }
        addr = addr.add(1);
        sig = sig.add(1);
    }
    1
}

kernel::export_c_symbol!(check_signature);

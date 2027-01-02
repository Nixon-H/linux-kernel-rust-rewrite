// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of lib/crypto/mpi/mpih-cmp.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use kernel::ffi::c_int;

#[no_mangle]
pub unsafe extern "C" fn mpihelp_cmp(
    op1_ptr: *const u64,
    op2_ptr: *const u64,
    size: c_int,
) -> c_int {
    let mut i: c_int = size.wrapping_sub(1);
    while i >= 0 {
        let op1_word = *op1_ptr.offset(i as isize);
        let op2_word = *op2_ptr.offset(i as isize);
        if op1_word != op2_word {
            return if op1_word > op2_word { 1 } else { -1 };
        }
        i = i.wrapping_sub(1);
    }
    0
}

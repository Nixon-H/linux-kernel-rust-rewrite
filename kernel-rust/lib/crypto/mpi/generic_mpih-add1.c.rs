// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of lib/crypto/mpi/generic_mpih-add1.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use kernel::ffi::c_int;

#[no_mangle]
pub unsafe extern "C" fn mpihelp_add_n(
    res_ptr: *mut u64,
    s1_ptr: *const u64,
    s2_ptr: *const u64,
    size: c_int,
) -> u64 {
    let mut j: c_int = size.wrapping_neg();
    let r = res_ptr.offset(size.wrapping_neg() as isize);
    let s1 = s1_ptr.offset(size.wrapping_neg() as isize);
    let s2 = s2_ptr.offset(size.wrapping_neg() as isize);
    let mut cy: u64 = 0;
    loop {
        let mut y = *s2.offset(j as isize);
        let x = *s1.offset(j as isize);
        y = y.wrapping_add(cy);
        cy = (y < cy) as u64;
        y = y.wrapping_add(x);
        cy = cy.wrapping_add((y < x) as u64);
        *r.offset(j as isize) = y;
        j = j.wrapping_add(1);
        if j == 0 {
            break;
        }
    }
    cy
}

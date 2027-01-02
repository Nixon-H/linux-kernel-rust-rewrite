// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of lib/crypto/mpi/generic_mpih-mul3.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use kernel::ffi::c_int;

#[no_mangle]
pub unsafe extern "C" fn mpihelp_submul_1(
    res_ptr: *mut u64,
    s1_ptr: *const u64,
    s1_size: c_int,
    s2_limb: u64,
) -> u64 {
    let mut j: c_int = s1_size.wrapping_neg();
    let r = res_ptr.offset(s1_size.wrapping_neg() as isize);
    let s1 = s1_ptr.offset(s1_size.wrapping_neg() as isize);
    let mut cy_limb: u64 = 0;
    loop {
        let product = (*s1.offset(j as isize) as u128).wrapping_mul(s2_limb as u128);
        let mut prod_low = product as u64;
        let prod_high = (product >> 64) as u64;
        prod_low = prod_low.wrapping_add(cy_limb);
        cy_limb = prod_high.wrapping_add((prod_low < cy_limb) as u64);
        let x = *r.offset(j as isize);
        prod_low = x.wrapping_sub(prod_low);
        cy_limb = cy_limb.wrapping_add((prod_low > x) as u64);
        *r.offset(j as isize) = prod_low;
        j = j.wrapping_add(1);
        if j == 0 {
            break;
        }
    }
    cy_limb
}

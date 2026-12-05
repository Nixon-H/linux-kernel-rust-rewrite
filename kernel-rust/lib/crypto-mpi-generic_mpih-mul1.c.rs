// SPDX-License-Identifier: GPL-2.0-or-later
//! Strict pure-Rust migration of `lib/crypto/mpi/generic_mpih-mul1.c`.

use kernel::prelude::*;
use kernel::ffi::{c_int,c_ulong};

/// Multiply a limb vector by one limb, returning the high carry limb.
///
/// # Safety
/// `res_ptr` and `s1_ptr` must satisfy the upstream limb-array contract; `size`/`s1_size` must be positive.
#[no_mangle]
pub unsafe extern "C" fn mpihelp_mul_1(res_ptr: *mut c_ulong, s1_ptr: *mut c_ulong, s1_size: c_int, s2_limb: c_ulong) -> c_ulong {
    let mut cy = 0 as c_ulong;
    let mut i = 0usize;
    loop {
        unsafe {
            let x = *s1_ptr.add(i);
            let product = (x as u128) * (s2_limb as u128);
            let high = (product >> c_ulong::BITS) as c_ulong;
            let mut low = product as c_ulong;
            low = low.wrapping_add(cy);
            cy = (low < cy) as c_ulong;
            cy = cy.wrapping_add(high);
            *res_ptr.add(i) = low;
        }
        i += 1;
        if i >= s1_size as usize { break; }
    }
    cy
}

#[kunit_tests(mpihelp_mul1_rust)]
mod tests {
 use super::*;
 #[test]
 fn mul_1_carry_and_high_bits() {
  let a=[usize::MAX,usize::MAX,2];
  let mut out=[0usize;3];
  let cy=unsafe{mpihelp_mul_1(out.as_mut_ptr(),a.as_ptr() as *mut usize,3,2)};
  assert_eq!(out,[usize::MAX-1,usize::MAX,5]);
  assert_eq!(cy,0);
 }
}

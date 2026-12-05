// SPDX-License-Identifier: GPL-2.0-or-later
//! Strict pure-Rust migration of `lib/crypto/mpi/generic_mpih-sub1.c`.

use kernel::prelude::*;
use kernel::ffi::{c_int,c_ulong};

/// Subtract `size` limbs, returning the final borrow.
///
/// # Safety
/// All three pointers must satisfy the upstream limb-array contract; `size`/`s1_size` must be positive.
#[no_mangle]
pub unsafe extern "C" fn mpihelp_sub_n(res_ptr: *mut c_ulong, s1_ptr: *mut c_ulong, s2_ptr: *mut c_ulong, size: c_int) -> c_ulong {
    let mut cy = 0 as c_ulong;
    let mut i = 0usize;
    loop {
        unsafe {
            let x = *s1_ptr.add(i);
            let mut y = *s2_ptr.add(i);
            y = y.wrapping_add(cy);
            cy = (y < cy) as c_ulong;
            y = x.wrapping_sub(y);
            cy = cy.wrapping_add((y > x) as c_ulong);
            *res_ptr.add(i) = y;
        }
        i += 1;
        if i >= size as usize { break; }
    }
    cy
}

#[kunit_tests(mpihelp_sub1_rust)]
mod tests {
 use super::*;
 #[test]
 fn sub_n_borrow_semantics() {
  let a=[0usize,0,1];
  let b=[1usize,0,0];
  let mut out=[0usize;3];
  let cy=unsafe{mpihelp_sub_n(out.as_mut_ptr(),a.as_ptr() as *mut usize,b.as_ptr() as *mut usize,3)};
  assert_eq!(cy,0);
  assert_eq!(out,[usize::MAX,usize::MAX,0]);
  let cy=unsafe{mpihelp_sub_n(out.as_mut_ptr(),b.as_ptr() as *mut usize,a.as_ptr() as *mut usize,3)};
  assert_eq!(cy,1);
 }
}

// SPDX-License-Identifier: GPL-2.0-or-later
//! Strict pure-Rust migration of `lib/crypto/mpi/generic_mpih-add1.c`.

use kernel::prelude::*;
use kernel::ffi::{c_int,c_ulong};

/// Add `size` limbs, returning the final carry.
///
/// # Safety
/// All three pointers must reference valid limb arrays as upstream requires.
/// The upstream loop evaluates one limb even when `size` is zero; callers must
/// uphold that exact contract.
#[no_mangle]
pub unsafe extern "C" fn mpihelp_add_n(res_ptr: *mut c_ulong, s1_ptr: *mut c_ulong, s2_ptr: *mut c_ulong, size: c_int) -> c_ulong {
    let mut cy = 0 as c_ulong;
    let mut i = 0usize;
    loop {
        unsafe {
            let x = *s1_ptr.add(i);
            let mut y = *s2_ptr.add(i);
            y = y.wrapping_add(cy);
            cy = (y < cy) as c_ulong;
            y = y.wrapping_add(x);
            cy = cy.wrapping_add((y < x) as c_ulong);
            *res_ptr.add(i) = y;
        }
        i += 1;
        if i >= size as usize { break; }
    }
    cy
}

#[kunit_tests(mpihelp_add1_rust)]
mod tests {
 use super::*;
 #[test]
 fn add_n_carry_semantics() {
  let a=[usize::MAX,1,usize::MAX];
  let b=[1usize,usize::MAX,usize::MAX];
  let mut out=[0usize;3];
  let cy=unsafe{mpihelp_add_n(out.as_mut_ptr(),a.as_ptr() as *mut usize,b.as_ptr() as *mut usize,3)};
  assert_eq!(cy,1);
  assert_eq!(out,[0,1,usize::MAX]);
 }
}

// SPDX-License-Identifier: GPL-2.0-or-later
//! Strict pure-Rust migration of `lib/crypto/mpi/mpih-cmp.c`.

use kernel::prelude::*;
use kernel::ffi::{c_int,c_ulong};

/// Compare two same-sized limb vectors from most-significant to least.
///
/// # Safety
/// Both pointers must reference valid arrays of at least `size` limbs when
/// `size` is positive; zero is also accepted exactly as upstream.
#[no_mangle]
pub unsafe extern "C" fn mpihelp_cmp(op1_ptr: *mut c_ulong, op2_ptr: *mut c_ulong, size: c_int) -> c_int {
    let mut i = size - 1;
    while i >= 0 {
        let a = unsafe { *op1_ptr.add(i as usize) };
        let b = unsafe { *op2_ptr.add(i as usize) };
        if a != b {
            return if a > b { 1 } else { -1 };
        }
        i -= 1;
    }
    0
}

#[kunit_tests(mpih_cmp_rust)]
mod tests {
 use super::*;
 #[test]
 fn compares_most_significant_first() {
  let a=[usize::MAX,0,2];let b=[0,usize::MAX,2];let c=[usize::MAX,0,3];
  unsafe{
   assert_eq!(mpihelp_cmp(a.as_ptr() as *mut usize,b.as_ptr() as *mut usize,3),-1);
   assert_eq!(mpihelp_cmp(b.as_ptr() as *mut usize,a.as_ptr() as *mut usize,3),1);
   assert_eq!(mpihelp_cmp(a.as_ptr() as *mut usize,c.as_ptr() as *mut usize,3),-1);
   assert_eq!(mpihelp_cmp(a.as_ptr() as *mut usize,a.as_ptr() as *mut usize,3),0);
   assert_eq!(mpihelp_cmp(a.as_ptr() as *mut usize,c.as_ptr() as *mut usize,0),0);
  }
 }
}

// SPDX-License-Identifier: GPL-2.0-or-later
//! Strict pure-Rust migration of `lib/crypto/mpi/mpi-mod.c`.

use kernel::prelude::*;
use kernel::ffi::c_int;
use kernel::bindings;

/// Reduce `dividend` modulo `divisor` into `rem` using the upstream MPI
/// floor-division remainder operation.
///
/// # Safety
/// All arguments must be valid MPI objects as required by upstream.
#[no_mangle]
pub unsafe extern "C" fn mpi_mod(rem: bindings::MPI, dividend: bindings::MPI, divisor: bindings::MPI) -> c_int {
    unsafe { bindings::mpi_fdiv_r(rem, dividend, divisor) }
}

#[kunit_tests(mpi_mod_rust)]
mod tests {
 use super::*;
 unsafe fn make_value(v:c_ulong)->bindings::MPI {
  unsafe{
   let x=bindings::mpi_alloc(2);
   assert!(!x.is_null());
   *(*x).d=v;
   (*x).nlimbs=if v==0{0}else{1};
   (*x).sign=0;
   x
  }
 }
 #[test]
 fn delegates_positive_modulo() {
  unsafe{
   let a=make_value(17);let m=make_value(5);let r=make_value(0);
   assert_eq!(mpi_mod(r,a,m),0);
   assert_eq!(*(*r).d,2);
   assert_eq!((*r).nlimbs,1);
   bindings::mpi_free(a);bindings::mpi_free(m);bindings::mpi_free(r);
  }
 }
}

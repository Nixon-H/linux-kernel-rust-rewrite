// SPDX-License-Identifier: GPL-2.0-or-later
//! Strict pure-Rust migration of `lib/crypto/mpi/mpi-cmp.c`.

use kernel::prelude::*;
use kernel::ffi::{c_int,c_ulong};
use kernel::bindings;

unsafe extern "C" {
    fn mpihelp_cmp(op1: *mut c_ulong, op2: *mut c_ulong, size: c_int) -> c_int;
}

/// Compare an MPI with an unsigned long.
///
/// # Safety
/// `u` must be a valid MPI object as upstream requires.
#[export]
pub unsafe extern "C" fn mpi_cmp_ui(u: bindings::MPI, v: c_ulong) -> c_int {
    unsafe {
        bindings::mpi_normalize(u);
        if (*u).nlimbs == 0 {
            return if v == 0 { 0 } else { -1 };
        }
        if (*u).sign != 0 { return -1; }
        if (*u).nlimbs > 1 { return 1; }
        let limb = *(*u).d;
        if limb == v { 0 } else if limb > v { 1 } else { -1 }
    }
}
kernel::export_c_symbol_gpl!(mpi_cmp_ui);

/// Compare two MPI values.
///
/// # Safety
/// Both arguments must be valid MPI objects as upstream requires.
#[export]
pub unsafe extern "C" fn mpi_cmp(u: bindings::MPI, v: bindings::MPI) -> c_int {
    unsafe {
        bindings::mpi_normalize(u);
        bindings::mpi_normalize(v);
        let usize_ = (*u).nlimbs;
        let vsize = (*v).nlimbs;
        let usign = (*u).sign != 0;
        let vsign = (*v).sign != 0;
        if !usign && vsign { return 1; }
        if usign && !vsign { return -1; }
        if usize_ != vsize && !usign && !vsign { return usize_.wrapping_sub(vsize); }
        if usize_ != vsize && usign && vsign { return vsize.wrapping_sub(usize_); }
        if usize_ == 0 { return 0; }
        let cmp = mpihelp_cmp((*u).d, (*v).d, usize_);
        if usign { -cmp } else { cmp }
    }
}
kernel::export_c_symbol_gpl!(mpi_cmp);

#[kunit_tests(mpi_cmp_rust)]
mod tests {
 use super::*;
 fn make_mpi(d:*mut c_ulong,nlimbs:c_int,sign:c_int)->bindings::gcry_mpi {
  bindings::gcry_mpi{alloced:nlimbs,nlimbs,nbits:0,sign,flags:0,d}
 }
 #[test]
 fn compares_zero_sign_and_magnitude() {
  let mut zero=[]; let mut one=[1usize]; let mut big=[0usize,1];
  unsafe{
   let mut z=make_mpi(zero.as_mut_ptr(),0,0);
   assert_eq!(mpi_cmp_ui(core::ptr::addr_of_mut!(z),0),0);
   assert_eq!(mpi_cmp_ui(core::ptr::addr_of_mut!(z),1),-1);
   let mut o=make_mpi(one.as_mut_ptr(),1,0);
   let mut b=make_mpi(big.as_mut_ptr(),2,0);
   assert_eq!(mpi_cmp(core::ptr::addr_of_mut!(b),core::ptr::addr_of_mut!(o)),1);
   assert_eq!(mpi_cmp(core::ptr::addr_of_mut!(o),core::ptr::addr_of_mut!(b)),-1);
   assert_eq!(mpi_cmp(core::ptr::addr_of_mut!(o),core::ptr::addr_of_mut!(o)),0);
   o.sign=1;
   assert_eq!(mpi_cmp(core::ptr::addr_of_mut!(o),core::ptr::addr_of_mut!(b)),-1);
  }
 }
}

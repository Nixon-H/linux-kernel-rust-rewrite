// SPDX-License-Identifier: GPL-2.0-or-later
//! Strict pure-Rust migration of `lib/crypto/mpi/generic_mpih-mul2.c`.
use kernel::prelude::*;
use kernel::ffi::{c_int,c_ulong};

/// Multiply-and-add one limb across a vector, returning the final carry.
/// # Safety
/// `res_ptr` must be writable and `s1_ptr` readable for `s1_size` positive limbs.
#[no_mangle]
pub unsafe extern "C" fn mpihelp_addmul_1(res_ptr: *mut c_ulong, s1_ptr: *mut c_ulong, s1_size: c_int, s2_limb: c_ulong) -> c_ulong {
    let mut cy=0 as c_ulong;let mut i=0usize;
    loop{
        unsafe{
            let product=(*s1_ptr.add(i) as u128)*(s2_limb as u128);
            let high=(product>>c_ulong::BITS) as c_ulong;
            let mut low=(product as c_ulong).wrapping_add(cy);
            cy=(low<cy)as c_ulong;cy=cy.wrapping_add(high);
            let x=*res_ptr.add(i);
            low=x.wrapping_add(low);
            cy=cy.wrapping_add((low<x)as c_ulong);
            *res_ptr.add(i)=low;
        }
        i+=1;if i>=s1_size as usize{break}
    }
    cy
}
#[kunit_tests(mpihelp_mul2_rust)]
mod tests{use super::*;#[test]
fn addmul_accumulates_and_carries(){let a=[2usize,1];let mut r=[10usize,10];let c=unsafe{mpihelp_addmul_1(r.as_mut_ptr(),a.as_ptr() as *mut usize,2,2)};assert_eq!(r,[14,12]);assert_eq!(c,0);}}

// SPDX-License-Identifier: GPL-2.0-or-later
//! Strict pure-Rust migration of `lib/crypto/mpi/generic_mpih-lshift.c`.
use kernel::prelude::*;
use kernel::ffi::{c_int,c_ulong,c_uint};

/// Shift a limb vector left, returning bits shifted out of the top limb.
/// # Safety
/// `up` must reference `usize` valid limbs, `wp` must be writable for that many
/// limbs, `usize >= 1`, and `0 < cnt < c_ulong::BITS`. Overlap must satisfy the
/// upstream `wp >= up` constraint.
#[no_mangle]
pub unsafe extern "C" fn mpihelp_lshift(wp: *mut c_ulong, up: *mut c_ulong, usize_: c_int, cnt: c_uint) -> c_ulong {
    let sh1=cnt;let sh2=c_ulong::BITS-sh1;
    let mut i=usize_-1;
    let mut low=unsafe{*up.add(i as usize)};
    let retval=low>>sh2;
    let mut high=low;
    while i>0 {
        i-=1;
        low=unsafe{*up.add(i as usize)};
        unsafe{*wp.add(i as usize+1)=(high<<sh1)|(low>>sh2)};
        high=low;
    }
    unsafe{*wp=high<<sh1};
    retval
}
#[kunit_tests(mpihelp_lshift_rust)]
mod tests{use super::*;#[test]
fn shifts_and_returns_high_bits(){let a=[1usize,2,3];let mut o=[0usize;3];let r=unsafe{mpihelp_lshift(o.as_mut_ptr(),a.as_ptr() as *mut usize,3,1)};assert_eq!(r,0);assert_eq!(o,[2,4,6]);}}

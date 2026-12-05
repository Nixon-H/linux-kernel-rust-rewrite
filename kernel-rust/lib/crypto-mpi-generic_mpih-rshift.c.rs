// SPDX-License-Identifier: GPL-2.0-or-later
//! Strict pure-Rust migration of `lib/crypto/mpi/generic_mpih-rshift.c`.
use kernel::prelude::*;
use kernel::ffi::{c_int,c_ulong,c_uint};

/// Shift a limb vector right, returning bits shifted out of the bottom limb.
/// # Safety
/// `up` must reference `usize` valid limbs, `wp` must be writable for that many
/// limbs, `usize >= 1`, and `0 < cnt < c_ulong::BITS`. Overlap must satisfy the
/// upstream `wp <= up` constraint.
#[no_mangle]
pub unsafe extern "C" fn mpihelp_rshift(wp: *mut c_ulong, up: *mut c_ulong, usize_: c_int, cnt: c_uint) -> c_ulong {
    let sh1=cnt;let sh2=c_ulong::BITS-sh1;
    let mut high=unsafe{*up};
    let retval=high.wrapping_shl(sh2);
    let mut low=high;
    let mut i:c_int=1;
    while i<usize_ {
        high=unsafe{*up.add(i as usize)};
        unsafe{*wp.add((i-1) as usize)=(low>>sh1)|(high.wrapping_shl(sh2))};
        low=high;i+=1;
    }
    unsafe{*wp.add((usize_-1) as usize)=low>>sh1};
    retval
}
#[kunit_tests(mpihelp_rshift_rust)]
mod tests{use super::*;#[test]
fn shifts_and_returns_low_bits(){let mut a=[6usize,2,2];let mut o=[0usize;3];let r=unsafe{mpihelp_rshift(o.as_mut_ptr(),a.as_mut_ptr(),3,1)};assert_eq!(r,0);assert_eq!(o,[3,1,1]);}}

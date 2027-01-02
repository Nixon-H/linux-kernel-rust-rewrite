// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of lib/crypto/mpi/generic_mpih-rshift.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use kernel::ffi::{c_int, c_uint};

#[no_mangle]
pub unsafe extern "C" fn mpihelp_rshift(
    wp: *mut u64,
    up: *const u64,
    usize_: c_int,
    cnt: c_uint,
) -> u64 {
    let sh_1 = cnt as u32;
    let wp = wp.offset(-1);
    let sh_2 = 64u32.wrapping_sub(sh_1);
    let mut high_limb = *up;
    let retval = high_limb.wrapping_shl(sh_2);
    let mut low_limb = high_limb;
    let mut i: c_int = 1;
    while i < usize_ {
        high_limb = *up.offset(i as isize);
        *wp.offset(i as isize) = (low_limb.wrapping_shr(sh_1)) | (high_limb.wrapping_shl(sh_2));
        low_limb = high_limb;
        i = i.wrapping_add(1);
    }
    *wp.offset(i as isize) = low_limb.wrapping_shr(sh_1);
    retval
}

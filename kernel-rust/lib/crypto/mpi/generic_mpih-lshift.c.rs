// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of lib/crypto/mpi/generic_mpih-lshift.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use kernel::ffi::{c_int, c_uint};

#[no_mangle]
pub unsafe extern "C" fn mpihelp_lshift(
    wp: *mut u64,
    up: *const u64,
    usize_: c_int,
    cnt: c_uint,
) -> u64 {
    let sh_1 = cnt as u32;
    let wp = wp.offset(1);
    let sh_2 = 64u32.wrapping_sub(sh_1);
    let mut i: c_int = usize_.wrapping_sub(1);
    let mut low_limb = *up.offset(i as isize);
    let retval = low_limb.wrapping_shr(sh_2);
    let mut high_limb = low_limb;
    loop {
        i = i.wrapping_sub(1);
        if i < 0 {
            break;
        }
        low_limb = *up.offset(i as isize);
        *wp.offset(i as isize) = (high_limb.wrapping_shl(sh_1)) | (low_limb.wrapping_shr(sh_2));
        high_limb = low_limb;
    }
    *wp.offset(i as isize) = high_limb.wrapping_shl(sh_1);
    retval
}

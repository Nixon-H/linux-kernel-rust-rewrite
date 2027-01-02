// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of lib/math/int_sqrt.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use kernel::ffi::c_ulong;

#[no_mangle]
pub unsafe extern "C" fn int_sqrt(mut x: c_ulong) -> c_ulong {
    let mut y: c_ulong = 0;
    if x <= 1 {
        return x;
    }
    let fls: c_ulong = (63 - x.leading_zeros() as c_ulong) & !1;
    let mut m: c_ulong = (1 as c_ulong).wrapping_shl(fls as u32);
    while m != 0 {
        let b = y.wrapping_add(m);
        y >>= 1;
        if x >= b {
            x = x.wrapping_sub(b);
            y = y.wrapping_add(m);
        }
        m >>= 2;
    }
    y
}

kernel::export_c_symbol!(int_sqrt);

// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of lib/math/rational.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use kernel::ffi::c_ulong;

#[inline]
fn div_u64(a: c_ulong, b: c_ulong) -> c_ulong {
    match a.checked_div(b) {
        Some(v) => v,
        None => unsafe { core::hint::unreachable_unchecked() },
    }
}

#[inline]
fn rem_u64(a: c_ulong, b: c_ulong) -> c_ulong {
    match a.checked_rem(b) {
        Some(v) => v,
        None => unsafe { core::hint::unreachable_unchecked() },
    }
}

#[no_mangle]
pub unsafe extern "C" fn rational_best_approximation(
    given_numerator: c_ulong,
    given_denominator: c_ulong,
    max_numerator: c_ulong,
    max_denominator: c_ulong,
    best_numerator: *mut c_ulong,
    best_denominator: *mut c_ulong,
) {
    let mut n = given_numerator;
    let mut d = given_denominator;
    let mut n0: c_ulong = 0;
    let mut d0: c_ulong = 1;
    let mut n1: c_ulong = 1;
    let mut d1: c_ulong = 0;
    loop {
        if d == 0 {
            break;
        }
        let dp = d;
        let a = div_u64(n, d);
        d = rem_u64(n, d);
        n = dp;
        let n2 = n0.wrapping_add(a.wrapping_mul(n1));
        let d2 = d0.wrapping_add(a.wrapping_mul(d1));
        if n2 > max_numerator || d2 > max_denominator {
            let mut t = c_ulong::MAX;
            if d1 != 0 {
                t = div_u64(max_denominator.wrapping_sub(d0), d1);
            }
            if n1 != 0 {
                let v = div_u64(max_numerator.wrapping_sub(n0), n1);
                if v < t {
                    t = v;
                }
            }
            if d1 == 0
                || (2 as c_ulong).wrapping_mul(t) > a
                || ((2 as c_ulong).wrapping_mul(t) == a && d0.wrapping_mul(dp) > d1.wrapping_mul(d))
            {
                n1 = n0.wrapping_add(t.wrapping_mul(n1));
                d1 = d0.wrapping_add(t.wrapping_mul(d1));
            }
            break;
        }
        n0 = n1;
        n1 = n2;
        d0 = d1;
        d1 = d2;
    }
    *best_numerator = n1;
    *best_denominator = d1;
}

kernel::export_c_symbol!(rational_best_approximation);

// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of lib/math/lcm.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

extern "C" {
    fn gcd(a: core::ffi::c_ulong, b: core::ffi::c_ulong) -> core::ffi::c_ulong;
}

#[no_mangle]
pub unsafe extern "C" fn lcm(a: core::ffi::c_ulong, b: core::ffi::c_ulong) -> core::ffi::c_ulong {
    if a != 0 && b != 0 {
        let g = gcd(a, b);
        let q = match a.checked_div(g) {
            Some(q) => q,
            None => core::hint::unreachable_unchecked(),
        };
        q.wrapping_mul(b)
    } else {
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn lcm_not_zero(
    a: core::ffi::c_ulong,
    b: core::ffi::c_ulong,
) -> core::ffi::c_ulong {
    let l = lcm(a, b);
    if l != 0 {
        l
    } else if b != 0 {
        b
    } else {
        a
    }
}

kernel::export_c_symbol_gpl!(lcm);
kernel::export_c_symbol_gpl!(lcm_not_zero);

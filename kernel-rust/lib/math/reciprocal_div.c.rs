// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of lib/math/reciprocal_div.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use kernel::ffi::{c_uchar, c_uint};

#[repr(C)]
pub struct ReciprocalValue {
    m: c_uint,
    sh1: c_uchar,
    sh2: c_uchar,
}

#[repr(C)]
pub struct ReciprocalValueAdv {
    m: c_uint,
    sh: c_uchar,
    exp: c_uchar,
    is_wide_m: bool,
}

#[inline]
fn div_u64_by_u32(v: u64, d: c_uint) -> u64 {
    match v.checked_div(d as u64) {
        Some(q) => q,
        None => unsafe { core::hint::unreachable_unchecked() },
    }
}

#[no_mangle]
pub extern "C" fn reciprocal_value(d: c_uint) -> ReciprocalValue {
    let l: i32 = (32u32.wrapping_sub(d.wrapping_sub(1).leading_zeros())) as i32;
    let mut m: u64 = (1u64 << 32)
        .wrapping_mul((1u64.wrapping_shl(l as u32)).wrapping_sub(d as u64));
    m = div_u64_by_u32(m, d);
    m = m.wrapping_add(1);
    let sh1 = if l < 1 { l as u8 } else { 1u8 };
    let sh2 = if l - 1 > 0 { (l - 1) as u8 } else { 0u8 };
    ReciprocalValue {
        m: m as c_uint,
        sh1,
        sh2,
    }
}

#[no_mangle]
pub extern "C" fn reciprocal_value_adv(d: c_uint, prec: c_uchar) -> ReciprocalValueAdv {
    let l: u32 = 32u32.wrapping_sub(d.wrapping_sub(1).leading_zeros());
    let mut post_shift: u32 = l;
    let mut mlow: u64 = div_u64_by_u32(1u64.wrapping_shl(32u32.wrapping_add(l)), d);
    let mut mhigh: u64 = div_u64_by_u32(
        (1u64.wrapping_shl(32u32.wrapping_add(l)))
            .wrapping_add(1u64.wrapping_shl(
                32u32.wrapping_add(l).wrapping_sub(prec as u32),
            )),
        d,
    );
    while post_shift > 0 {
        let lo = mlow >> 1;
        let hi = mhigh >> 1;
        if lo >= hi {
            break;
        }
        mlow = lo;
        mhigh = hi;
        post_shift = post_shift.wrapping_sub(1);
    }
    ReciprocalValueAdv {
        m: mhigh as c_uint,
        sh: post_shift as c_uchar,
        exp: l as c_uchar,
        is_wide_m: mhigh > u32::MAX as u64,
    }
}

kernel::export_c_symbol!(reciprocal_value);
kernel::export_c_symbol!(reciprocal_value_adv);

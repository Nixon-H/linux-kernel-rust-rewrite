// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of lib/crypto/arc4.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use kernel::ffi::{c_int, c_uint};

#[repr(C)]
pub struct Arc4Ctx {
    s: [u32; 256],
    x: u32,
    y: u32,
}

#[no_mangle]
pub unsafe extern "C" fn arc4_setkey(
    ctx: *mut Arc4Ctx,
    in_key: *const u8,
    key_len: c_uint,
) -> c_int {
    let s = (*ctx).s.as_mut_ptr();
    let mut j: i32 = 0;
    let mut k: c_uint = 0;
    (*ctx).x = 1;
    (*ctx).y = 0;
    let mut i: c_int = 0;
    while i < 256 {
        *s.offset(i as isize) = i as u32;
        i += 1;
    }
    i = 0;
    while i < 256 {
        let a = *s.offset(i as isize);
        j = (j
            .wrapping_add(*in_key.add(k as usize) as i32)
            .wrapping_add(a as i32))
            & 0xff;
        *s.offset(i as isize) = *s.offset(j as isize);
        *s.offset(j as isize) = a;
        k = k.wrapping_add(1);
        if k >= key_len {
            k = 0;
        }
        i += 1;
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn arc4_crypt(
    ctx: *mut Arc4Ctx,
    mut out: *mut u8,
    mut inp: *const u8,
    mut len: c_uint,
) {
    if len == 0 {
        return;
    }
    let s = (*ctx).s.as_mut_ptr();
    let mut x = (*ctx).x;
    let mut y = (*ctx).y;
    let mut a = *s.add(x as usize);
    y = y.wrapping_add(a) & 0xff;
    let mut b = *s.add(y as usize);
    loop {
        *s.add(y as usize) = a;
        a = a.wrapping_add(b) & 0xff;
        *s.add(x as usize) = b;
        x = x.wrapping_add(1) & 0xff;
        let ta = *s.add(x as usize);
        let ty = y.wrapping_add(ta) & 0xff;
        let tb = *s.add(ty as usize);
        *out = *inp ^ *s.add(a as usize) as u8;
        out = out.offset(1);
        inp = inp.offset(1);
        len = len.wrapping_sub(1);
        if len == 0 {
            break;
        }
        y = ty;
        a = ta;
        b = tb;
    }
    (*ctx).x = x;
    (*ctx).y = y;
}

kernel::export_c_symbol!(arc4_setkey);
kernel::export_c_symbol!(arc4_crypt);

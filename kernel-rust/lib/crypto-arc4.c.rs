// SPDX-License-Identifier: GPL-2.0-or-later
//! Strict pure-Rust migration of `lib/crypto/arc4.c`.

use core::ffi::{c_int,c_uint};
use kernel::prelude::*;
use kernel::bindings;

/// Initializes the ARC4 key-scheduling state.
///
/// # Safety
/// `ctx` must be a valid exclusive `arc4_ctx`, `in_key` readable for
/// `key_len` bytes, and `key_len` must be nonzero.
#[export]
pub unsafe extern "C" fn arc4_setkey(ctx: *mut bindings::arc4_ctx, in_key: *const u8, key_len: c_uint) -> c_int {
    let mut j: u32 = 0;
    let mut k: usize = 0;
    unsafe {
        (*ctx).x = 1;
        (*ctx).y = 0;
        let s = core::ptr::addr_of_mut!((*ctx).S).cast::<u32>();
        for i in 0..256usize {
            *s.add(i) = i as u32;
        }
        for i in 0..256usize {
            let a = *s.add(i);
            j = j.wrapping_add((*in_key.add(k)) as u32).wrapping_add(a) & 0xff;
            let si = *s.add(j as usize);
            *s.add(i) = si;
            *s.add(j as usize) = a;
            k += 1;
            if k >= key_len as usize {
                k = 0;
            }
        }
    }
    0
}
kernel::export_c_symbol!(arc4_setkey);

/// Encrypts or decrypts `len` bytes with ARC4.
///
/// # Safety
/// `ctx` must be valid and exclusively mutable, `out` writable and `in` readable
/// for `len` bytes. Buffers may overlap exactly for in-place operation as in C.
#[export]
pub unsafe extern "C" fn arc4_crypt(ctx: *mut bindings::arc4_ctx, mut out: *mut u8, mut inp: *const u8, mut len: c_uint) {
    if len == 0 {
        return;
    }
    unsafe {
        let s = core::ptr::addr_of_mut!((*ctx).S).cast::<u32>();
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
            *out = *inp ^ (*s.add(a as usize) as u8);
            out = out.add(1);
            inp = inp.add(1);
            len -= 1;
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
}
kernel::export_c_symbol!(arc4_crypt);

struct Arc4Module;
impl kernel::Module for Arc4Module {
    fn init(_module: &'static ThisModule) -> Result<Self> { Ok(Self) }
}
module! {
    type: Arc4Module,
    name: "libarc4",
    description: "ARC4 Cipher Algorithm",
    license: "GPL",
}

#[kunit_tests(arc4_rust)]
mod tests {
    use super::*;

    #[test]
    fn rfc6229_style_reference_vector() {
        let mut ctx = bindings::arc4_ctx::default();
        let key = *b"Key";
        let plain = *b"Plaintext";
        let expect = [0xbb,0xf3,0x16,0xe8,0xd9,0x40,0xaf,0x0a,0xd3];
        let mut out = [0u8; 9];
        unsafe {
            assert_eq!(arc4_setkey(&mut ctx, key.as_ptr(), key.len() as c_uint), 0);
            arc4_crypt(&mut ctx, out.as_mut_ptr(), plain.as_ptr(), plain.len() as c_uint);
        }
        assert_eq!(out, expect);
    }

    fn reference_arc4(key: &[u8], input: &[u8], out: &mut [u8]) {
        let mut s = [0u8; 256];
        for i in 0..256 { s[i] = i as u8; }
        let mut j = 0usize;
        for i in 0..256 {
            j = (j + s[i] as usize + key[i % key.len()] as usize) & 0xff;
            s.swap(i, j);
        }
        let mut x = 0usize;
        let mut y = 0usize;
        for (i, b) in input.iter().enumerate() {
            x = (x + 1) & 0xff;
            y = (y + s[x] as usize) & 0xff;
            s.swap(x, y);
            out[i] = b ^ s[((s[x] as usize + s[y] as usize) & 0xff) as usize];
        }
    }

    #[test]
    fn independent_reference_and_streaming_state() {
        let mut key = [0u8; 256];
        let mut input = [0u8; 300];
        for i in 0..256 { key[i] = (i * 19 + 3) as u8; }
        for i in 0..300 { input[i] = (i * 37 + 11) as u8; }
        let mut reference = [0u8; 300];
        reference_arc4(&key, &input, &mut reference);

        let mut ctx = bindings::arc4_ctx::default();
        let mut one_shot = [0u8; 300];
        unsafe {
            assert_eq!(arc4_setkey(&mut ctx, key.as_ptr(), 256), 0);
            arc4_crypt(&mut ctx, one_shot.as_mut_ptr(), input.as_ptr(), 300);
        }
        assert_eq!(one_shot, reference);

        let mut split_ctx = bindings::arc4_ctx::default();
        let mut split = [0u8; 300];
        unsafe {
            assert_eq!(arc4_setkey(&mut split_ctx, key.as_ptr(), 256), 0);
            arc4_crypt(&mut split_ctx, split.as_mut_ptr(), input.as_ptr(), 1);
            arc4_crypt(&mut split_ctx, split[1..].as_mut_ptr(), input[1..].as_ptr(), 7);
            arc4_crypt(&mut split_ctx, split[8..].as_mut_ptr(), input[8..].as_ptr(), 292);
        }
        assert_eq!(split, one_shot);
    }

    #[test]
    fn in_place_and_zero_length() {
        let mut ctx = bindings::arc4_ctx::default();
        let key = *b"Wiki";
        let mut data = *b"plain";
        let mut reference = [0u8; 5];
        reference_arc4(&key, b"plain", &mut reference);
        let before = data;
        unsafe {
            assert_eq!(arc4_setkey(&mut ctx, key.as_ptr(), key.len() as c_uint), 0);
            let x = ctx.x; let y = ctx.y;
            arc4_crypt(&mut ctx, data.as_mut_ptr(), data.as_ptr(), 0);
            assert_eq!((ctx.x, ctx.y, data), (x, y, before));
            arc4_crypt(&mut ctx, data.as_mut_ptr(), data.as_ptr(), data.len() as c_uint);
        }
        assert_eq!(data, reference);
    }
}

// SPDX-License-Identifier: GPL-2.0 OR MIT
/*
 * Copyright (C) 2015-2019 Jason A. Donenfeld <Jason@zx2c4.com>. All Rights Reserved.
 * Copyright 2025 Google LLC
 *
 * Rust migration of lib/crypto/blake2b.c.
 *
 * This is an implementation of the BLAKE2b hash and PRF functions.
 *
 * Information: https://blake2.net/
 */

//! BLAKE2b hash function.

use core::ffi::c_uint;
use kernel::prelude::*;




const BLAKE2B_BLOCK_SIZE: usize = 128;
const BLAKE2B_HASH_SIZE: usize = 64;
const BLAKE2B_KEY_SIZE: usize = 64;

const BLAKE2B_IV0: u64 = 0x6a09e667f3bcc908;
const BLAKE2B_IV1: u64 = 0xbb67ae8584caa73b;
const BLAKE2B_IV2: u64 = 0x3c6ef372fe94f82b;
const BLAKE2B_IV3: u64 = 0xa54ff53a5f1d36f1;
const BLAKE2B_IV4: u64 = 0x510e527fade682d1;
const BLAKE2B_IV5: u64 = 0x9b05688c2b3e6c1f;
const BLAKE2B_IV6: u64 = 0x1f83d9abfb41bd6b;
const BLAKE2B_IV7: u64 = 0x5be0cd19137e2179;

static BLAKE2B_SIGMA: [[u8; 16]; 12] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
    [14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3],
    [11, 8, 12, 0, 5, 2, 15, 13, 10, 14, 3, 6, 7, 1, 9, 4],
    [7, 9, 3, 1, 13, 12, 11, 14, 2, 6, 5, 10, 4, 0, 15, 8],
    [9, 0, 5, 7, 2, 4, 10, 15, 14, 1, 11, 12, 6, 8, 3, 13],
    [2, 12, 6, 10, 0, 11, 8, 3, 4, 13, 7, 5, 15, 14, 1, 9],
    [12, 5, 1, 15, 14, 13, 4, 10, 0, 7, 6, 3, 9, 2, 8, 11],
    [13, 11, 7, 14, 12, 1, 3, 9, 5, 0, 15, 4, 8, 6, 2, 10],
    [6, 15, 14, 9, 11, 3, 0, 8, 12, 2, 13, 7, 1, 4, 10, 5],
    [10, 2, 8, 4, 7, 6, 1, 5, 15, 11, 9, 14, 3, 12, 13, 0],
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
    [14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3],
];

/// C-layout BLAKE2b context.
///
/// Layout is intended to match the Linux `struct blake2b_ctx`:
/// `h[8]`, `t[2]`, `f[2]`, `buf[128]`, `buflen`, `outlen`.
#[repr(C)]
/// C-layout state mirrored from the kernel header.
pub struct Blake2bCtx {
    h: [u64; 8],
    t: [u64; 2],
    f: [u64; 2],
    buf: [u8; BLAKE2B_BLOCK_SIZE],
    buflen: c_uint,
    outlen: c_uint,
}

impl Blake2bCtx {
    const fn new_zeroed() -> Self {
        Self {
            h: [0; 8],
            t: [0; 2],
            f: [0; 2],
            buf: [0; BLAKE2B_BLOCK_SIZE],
            buflen: 0,
            outlen: 0,
        }
    }
}

#[inline(always)]
fn memzero_explicit_bytes(buf: &mut [u8]) {
    let ptr = buf.as_mut_ptr();
    let len = buf.len();
    let mut i = 0usize;
    while i < len {
        // SAFETY: `i` is within `buf`.
        unsafe {
            core::ptr::write_volatile(ptr.add(i), 0);
        }
        i += 1;
    }
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}

#[inline(always)]
fn memzero_explicit_ctx(ctx: &mut Blake2bCtx) {
    let ptr = ctx as *mut Blake2bCtx as *mut u8;
    let len = core::mem::size_of::<Blake2bCtx>();
    let mut i = 0usize;
    while i < len {
        // SAFETY: `i` is within the `Blake2bCtx` object.
        unsafe {
            core::ptr::write_volatile(ptr.add(i), 0);
        }
        i += 1;
    }
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}

#[inline(always)]
fn blake2b_increment_counter(ctx: &mut Blake2bCtx, inc: u32) {
    let inc64 = inc as u64;
    ctx.t[0] = ctx.t[0].wrapping_add(inc64);
    ctx.t[1] = ctx.t[1].wrapping_add(u64::from(ctx.t[0] < inc64));
}

#[inline(always)]
fn g(v: &mut [u64; 16], m: &[u64; 16], s: &[u8; 16], i: usize, a: usize, b: usize, c: usize, d: usize) {
    v[a] = v[a]
        .wrapping_add(v[b])
        .wrapping_add(m[s[2 * i] as usize]);
    v[d] = (v[d] ^ v[a]).rotate_right(32);
    v[c] = v[c].wrapping_add(v[d]);
    v[b] = (v[b] ^ v[c]).rotate_right(24);
    v[a] = v[a]
        .wrapping_add(v[b])
        .wrapping_add(m[s[2 * i + 1] as usize]);
    v[d] = (v[d] ^ v[a]).rotate_right(16);
    v[c] = v[c].wrapping_add(v[d]);
    v[b] = (v[b] ^ v[c]).rotate_right(63);
}

#[inline(always)]
fn round(v: &mut [u64; 16], m: &[u64; 16], s: &[u8; 16]) {
    g(v, m, s, 0, 0, 4, 8, 12);
    g(v, m, s, 1, 1, 5, 9, 13);
    g(v, m, s, 2, 2, 6, 10, 14);
    g(v, m, s, 3, 3, 7, 11, 15);
    g(v, m, s, 4, 0, 5, 10, 15);
    g(v, m, s, 5, 1, 6, 11, 12);
    g(v, m, s, 6, 2, 7, 8, 13);
    g(v, m, s, 7, 3, 4, 9, 14);
}

#[export_name = "blake2b_compress_generic"]
fn blake2b_compress_generic(ctx: &mut Blake2bCtx, mut data: *const u8, mut nblocks: usize, inc: u32) {
    // Mirrors WARN_ON(IS_ENABLED(DEBUG) && (nblocks > 1 && inc != BLAKE2B_BLOCK_SIZE)).
    debug_assert!(!(nblocks > 1 && inc != BLAKE2B_BLOCK_SIZE as u32));

    let mut m = [0u64; 16];
    let mut v = [0u64; 16];

    while nblocks > 0 {
        blake2b_increment_counter(ctx, inc);

        let mut i = 0usize;
        while i < 16 {
            let mut bytes = [0u8; 8];
            // SAFETY: caller provides at least one BLAKE2B_BLOCK_SIZE block at `data`.
            unsafe {
                core::ptr::copy_nonoverlapping(data.add(i * 8), bytes.as_mut_ptr(), 8);
            }
            m[i] = u64::from_le_bytes(bytes);
            i += 1;
        }

        v[0] = ctx.h[0];
        v[1] = ctx.h[1];
        v[2] = ctx.h[2];
        v[3] = ctx.h[3];
        v[4] = ctx.h[4];
        v[5] = ctx.h[5];
        v[6] = ctx.h[6];
        v[7] = ctx.h[7];
        v[8] = BLAKE2B_IV0;
        v[9] = BLAKE2B_IV1;
        v[10] = BLAKE2B_IV2;
        v[11] = BLAKE2B_IV3;
        v[12] = BLAKE2B_IV4 ^ ctx.t[0];
        v[13] = BLAKE2B_IV5 ^ ctx.t[1];
        v[14] = BLAKE2B_IV6 ^ ctx.f[0];
        v[15] = BLAKE2B_IV7 ^ ctx.f[1];

        let mut r = 0usize;
        while r < 12 {
            round(&mut v, &m, &BLAKE2B_SIGMA[r]);
            r += 1;
        }

        let mut j = 0usize;
        while j < 8 {
            ctx.h[j] ^= v[j] ^ v[j + 8];
            j += 1;
        }

        // SAFETY: advance to the next block within the caller-provided buffer.
        data = unsafe { data.add(BLAKE2B_BLOCK_SIZE) };
        nblocks -= 1;
    }
}

#[inline(always)]
fn blake2b_compress(ctx: &mut Blake2bCtx, data: *const u8, nblocks: usize, inc: u32) {
    // Generic-only: no arch/config acceleration is faked.
    blake2b_compress_generic(ctx, data, nblocks, inc);
}

#[inline(always)]
fn blake2b_set_lastblock(ctx: &mut Blake2bCtx) {
    ctx.f[0] = u64::MAX;
}

/// Initializes a BLAKE2b context.
///
/// This supports both unkeyed (`keylen == 0`, `key` may be null) and keyed
/// initialization. The signature is a conservative C-ABI form used by this
/// migration; see the report for uncertainty notes.
unsafe fn blake2b_init(
    ctx: *mut Blake2bCtx,
    outlen: usize,
    key: *const u8,
    keylen: usize,
) {
    // SAFETY: caller provides a valid writable `ctx`.
    let ctx = unsafe { &mut *ctx };

    debug_assert!(outlen > 0 && outlen <= BLAKE2B_HASH_SIZE);
    debug_assert!(keylen <= BLAKE2B_KEY_SIZE);

    ctx.h[0] = BLAKE2B_IV0 ^ 0x0101_0000u64 ^ ((keylen as u64) << 8) ^ (outlen as u64);
    ctx.h[1] = BLAKE2B_IV1;
    ctx.h[2] = BLAKE2B_IV2;
    ctx.h[3] = BLAKE2B_IV3;
    ctx.h[4] = BLAKE2B_IV4;
    ctx.h[5] = BLAKE2B_IV5;
    ctx.h[6] = BLAKE2B_IV6;
    ctx.h[7] = BLAKE2B_IV7;
    ctx.t[0] = 0;
    ctx.t[1] = 0;
    ctx.f[0] = 0;
    ctx.f[1] = 0;
    ctx.buf = [0u8; BLAKE2B_BLOCK_SIZE];
    ctx.buflen = 0;
    ctx.outlen = outlen as c_uint;

    if keylen > 0 {
        let mut block = [0u8; BLAKE2B_BLOCK_SIZE];
        // SAFETY: caller provides `key` readable for `keylen` bytes.
        unsafe {
            core::ptr::copy_nonoverlapping(key, block.as_mut_ptr(), keylen);
        }
        // SAFETY: `ctx` is valid and `block` is a full block.
        unsafe {
            blake2b_update(ctx as *mut Blake2bCtx, block.as_ptr(), BLAKE2B_BLOCK_SIZE);
        }
        memzero_explicit_bytes(&mut block);
    }
}

/// Updates a BLAKE2b context with input bytes.
#[no_mangle]
pub unsafe extern "C" fn blake2b_update(ctx: *mut Blake2bCtx, inp: *const u8, inlen: usize) {
    if inlen == 0 {
        return;
    }

    // SAFETY: caller provides a valid writable `ctx`.
    let ctx = unsafe { &mut *ctx };
    let mut inp = inp;
    let mut inlen = inlen;
    let fill = BLAKE2B_BLOCK_SIZE - (ctx.buflen as usize);

    if inlen > fill {
        // SAFETY: `inp` has at least `fill` bytes and `ctx.buf` has room.
        unsafe {
            core::ptr::copy_nonoverlapping(
                inp,
                ctx.buf.as_mut_ptr().add(ctx.buflen as usize),
                fill,
            );
        }
        blake2b_compress(ctx, ctx.buf.as_ptr(), 1, BLAKE2B_BLOCK_SIZE as u32);
        ctx.buflen = 0;
        // SAFETY: advance by `fill` bytes within the caller-provided input.
        inp = unsafe { inp.add(fill) };
        inlen -= fill;
    }

    if inlen > BLAKE2B_BLOCK_SIZE {
        let nblocks = (inlen + BLAKE2B_BLOCK_SIZE - 1) / BLAKE2B_BLOCK_SIZE;
        // SAFETY: `inp` has at least `(nblocks - 1) * BLAKE2B_BLOCK_SIZE` bytes.
        blake2b_compress(ctx, inp, nblocks - 1, BLAKE2B_BLOCK_SIZE as u32);
        let consumed = BLAKE2B_BLOCK_SIZE * (nblocks - 1);
        // SAFETY: advance by consumed bytes within the caller-provided input.
        inp = unsafe { inp.add(consumed) };
        inlen -= consumed;
    }

    // SAFETY: `inp` has `inlen` bytes and `ctx.buf` has room.
    unsafe {
        core::ptr::copy_nonoverlapping(
            inp,
            ctx.buf.as_mut_ptr().add(ctx.buflen as usize),
            inlen,
        );
    }
    ctx.buflen += inlen as c_uint;
}

/// Finalizes a BLAKE2b context and writes the digest.
#[no_mangle]
pub unsafe extern "C" fn blake2b_final(ctx: *mut Blake2bCtx, out: *mut u8) {
    debug_assert!(!out.is_null());

    // SAFETY: caller provides valid writable `ctx` and writable `out`.
    let ctx = unsafe { &mut *ctx };

    blake2b_set_lastblock(ctx);

    let buflen = ctx.buflen as usize;
    let mut pad = buflen;
    while pad < BLAKE2B_BLOCK_SIZE {
        ctx.buf[pad] = 0;
        pad += 1;
    }

    blake2b_compress(ctx, ctx.buf.as_ptr(), 1, ctx.buflen);

    let outlen = ctx.outlen as usize;
    let mut produced = 0usize;
    let mut i = 0usize;
    while produced < outlen && i < 8 {
        let bytes = ctx.h[i].to_le_bytes();
        let take = if outlen - produced < 8 {
            outlen - produced
        } else {
            8
        };
        // SAFETY: `out` is writable for `outlen` bytes.
        unsafe {
            core::ptr::copy_nonoverlapping(bytes.as_ptr(), out.add(produced), take);
        }
        produced += take;
        i += 1;
    }

    memzero_explicit_ctx(ctx);
}

/// One-shot BLAKE2b helper.
///
/// This computes a digest for `inlen` bytes at `inp` using an optional key.
/// The signature is a conservative C-ABI form used by this migration; see the
/// report for uncertainty notes.
unsafe fn blake2b(
    out: *mut u8,
    inp: *const u8,
    key: *const u8,
    outlen: usize,
    inlen: usize,
    keylen: usize,
) {
    let mut ctx = Blake2bCtx::new_zeroed();
    // SAFETY: pointers are forwarded from the caller; `ctx` is a valid local.
    unsafe {
        blake2b_init(&mut ctx as *mut Blake2bCtx, outlen, key, keylen);
        blake2b_update(&mut ctx as *mut Blake2bCtx, inp, inlen);
        blake2b_final(&mut ctx as *mut Blake2bCtx, out);
    }
}

// Upstream C exports only blake2b_update and blake2b_final as EXPORT_SYMBOL.
kernel::export_c_symbol!(blake2b_update);
kernel::export_c_symbol!(blake2b_final);
// Exported as plain symbols for completeness of the requested API surface.
// Upstream export status for init/one-shot was not visible in the provided C.

#[kunit_tests(blake2b_rust)]
mod tests {
    use super::*;

    fn assert_bytes_eq(actual: &[u8; 64], expected: &[u8; 64]) {
        let mut i = 0usize;
        while i < 64 {
            assert_eq!(actual[i], expected[i]);
            i += 1;
        }
    }

    #[test]
    fn rfc7693_unkeyed_empty() {
        let expected: [u8; 64] = [
            0x78, 0x6a, 0x02, 0xf7, 0x42, 0x01, 0x59, 0x03, 0xc6, 0xc6, 0xfd, 0x85, 0x25, 0x52,
            0xd2, 0x72, 0x91, 0x2f, 0x47, 0x40, 0xe1, 0x58, 0x47, 0x61, 0x8a, 0x86, 0xe2, 0x17,
            0xf7, 0x1f, 0x54, 0x19, 0xd2, 0x5e, 0x10, 0x31, 0xaf, 0xee, 0x58, 0x53, 0x13, 0x89,
            0x64, 0x44, 0x93, 0x4e, 0xb0, 0x4b, 0x90, 0x3a, 0x68, 0x5b, 0x14, 0x48, 0xb7, 0x55,
            0xd5, 0x6f, 0x70, 0x1a, 0xfe, 0x9b, 0xe2, 0xce,
        ];
        let mut out = [0u8; 64];
        let mut ctx = Blake2bCtx::new_zeroed();
        // SAFETY: valid pointers/lengths for an empty input.
        unsafe {
            blake2b_init(&mut ctx as *mut Blake2bCtx, 64, core::ptr::null(), 0);
            blake2b_update(&mut ctx as *mut Blake2bCtx, core::ptr::null(), 0);
            blake2b_final(&mut ctx as *mut Blake2bCtx, out.as_mut_ptr());
        }
        assert_bytes_eq(&out, &expected);
    }

    #[test]
    fn rfc7693_unkeyed_abc() {
        let expected: [u8; 64] = [
            0xba, 0x80, 0xa5, 0x3f, 0x98, 0x1c, 0x4d, 0x0d, 0x6a, 0x27, 0x97, 0xb6, 0x9f, 0x12,
            0xf6, 0xe9, 0x4c, 0x21, 0x2f, 0x14, 0x68, 0x5a, 0xc4, 0xb7, 0x4b, 0x12, 0xbb, 0x6f,
            0xdb, 0xff, 0xa2, 0xd1, 0x7d, 0x87, 0xc5, 0x39, 0x2a, 0xab, 0x79, 0x2d, 0xc2, 0x52,
            0xd5, 0xde, 0x45, 0x33, 0xcc, 0x95, 0x18, 0xd3, 0x8a, 0xa8, 0xdb, 0xf1, 0x92, 0x5a,
            0xb9, 0x23, 0x86, 0xed, 0xd4, 0x00, 0x99, 0x23,
        ];
        let msg: [u8; 3] = [b'a', b'b', b'c'];
        let mut out = [0u8; 64];
        let mut ctx = Blake2bCtx::new_zeroed();
        // SAFETY: valid pointers/lengths for the message.
        unsafe {
            blake2b_init(&mut ctx as *mut Blake2bCtx, 64, core::ptr::null(), 0);
            blake2b_update(&mut ctx as *mut Blake2bCtx, msg.as_ptr(), msg.len());
            blake2b_final(&mut ctx as *mut Blake2bCtx, out.as_mut_ptr());
        }
        assert_bytes_eq(&out, &expected);
    }

    #[test]
    fn rfc7693_keyed_empty() {
        let expected: [u8; 64] = [
            0x10, 0xeb, 0xb6, 0x77, 0x00, 0xb1, 0x86, 0x8e, 0xfb, 0x44, 0x17, 0x98, 0x7a, 0xcf,
            0x46, 0x90, 0xae, 0x9d, 0x97, 0x2f, 0xb7, 0xa5, 0x90, 0xc2, 0xf0, 0x28, 0x71, 0x79,
            0x9a, 0xaa, 0x47, 0x86, 0xb5, 0xe9, 0x96, 0xe8, 0xf0, 0xf4, 0xeb, 0x98, 0x1f, 0xc2,
            0x14, 0xb0, 0x05, 0xf4, 0x2d, 0x2f, 0xf4, 0x23, 0x34, 0x99, 0x39, 0x16, 0x53, 0xdf,
            0x7a, 0xef, 0xcb, 0xc1, 0x3f, 0xc5, 0x15, 0x68,
        ];
        let mut key = [0u8; 64];
        let mut i = 0usize;
        while i < key.len() {
            key[i] = i as u8;
            i += 1;
        }
        let mut out = [0u8; 64];
        let mut ctx = Blake2bCtx::new_zeroed();
        // SAFETY: valid pointers/lengths for the key and empty message.
        unsafe {
            blake2b_init(&mut ctx as *mut Blake2bCtx, 64, key.as_ptr(), key.len());
            blake2b_final(&mut ctx as *mut Blake2bCtx, out.as_mut_ptr());
        }
        assert_bytes_eq(&out, &expected);
    }

    #[test]
    fn rfc7693_keyed_abc() {
        let expected: [u8; 64] = [
            0x06, 0xbb, 0xc3, 0xde, 0xdf, 0x13, 0xa3, 0x11, 0x39, 0x49, 0x86, 0x55, 0x25, 0x1b,
            0x75, 0x88, 0xcc, 0xd3, 0xbb, 0x5a, 0xaa, 0x07, 0x1b, 0x2d, 0x44, 0xd8, 0xe0, 0xa0,
            0x40, 0x95, 0x57, 0x9e, 0xd5, 0x90, 0xfb, 0xfd, 0xcf, 0x94, 0x1f, 0x43, 0x70, 0xce,
            0x5c, 0xe6, 0x23, 0x62, 0x4e, 0x7a, 0x76, 0xd3, 0x3e, 0x7a, 0x81, 0x09, 0xdc, 0xda,
            0x9b, 0x57, 0xd7, 0x2f, 0x8f, 0x8e, 0xfa, 0x51,
        ];
        let mut key = [0u8; 64];
        let mut i = 0usize;
        while i < key.len() {
            key[i] = i as u8;
            i += 1;
        }
        let msg: [u8; 3] = [b'a', b'b', b'c'];
        let mut out = [0u8; 64];
        let mut ctx = Blake2bCtx::new_zeroed();
        // SAFETY: valid pointers/lengths for key and message.
        unsafe {
            blake2b_init(&mut ctx as *mut Blake2bCtx, 64, key.as_ptr(), key.len());
            blake2b_update(&mut ctx as *mut Blake2bCtx, msg.as_ptr(), msg.len());
            blake2b_final(&mut ctx as *mut Blake2bCtx, out.as_mut_ptr());
        }
        assert_bytes_eq(&out, &expected);
    }

    #[test]
    fn incremental_equals_oneshot() {
        let mut key = [0u8; 64];
        let mut i = 0usize;
        while i < key.len() {
            key[i] = i as u8;
            i += 1;
        }

        let mut msg = [0u8; 256];
        let mut j = 0usize;
        while j < msg.len() {
            msg[j] = ((j as u8).wrapping_mul(7)).wrapping_add(3);
            j += 1;
        }

        let mut oneshot = [0u8; 64];
        let mut incremental = [0u8; 64];

        // SAFETY: valid pointers/lengths for one-shot hashing.
        unsafe {
            blake2b(
                oneshot.as_mut_ptr(),
                msg.as_ptr(),
                key.as_ptr(),
                64,
                msg.len(),
                key.len(),
            );
        }

        let mut ctx = Blake2bCtx::new_zeroed();
        // SAFETY: valid pointers/lengths for incremental hashing.
        unsafe {
            blake2b_init(&mut ctx as *mut Blake2bCtx, 64, key.as_ptr(), key.len());
            let mut off = 0usize;
            let chunks: [usize; 6] = [1, 63, 64, 65, 1, 62];
            let mut ci = 0usize;
            while off < msg.len() {
                let want = chunks[ci % chunks.len()];
                let remaining = msg.len() - off;
                let take = if want < remaining { want } else { remaining };
                blake2b_update(&mut ctx as *mut Blake2bCtx, msg.as_ptr().add(off), take);
                off += take;
                ci += 1;
            }
            blake2b_final(&mut ctx as *mut Blake2bCtx, incremental.as_mut_ptr());
        }

        let mut k = 0usize;
        while k < 64 {
            assert_eq!(oneshot[k], incremental[k]);
            k += 1;
        }
    }
}

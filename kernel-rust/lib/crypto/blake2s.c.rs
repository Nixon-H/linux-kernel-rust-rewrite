// SPDX-License-Identifier: GPL-2.0 OR MIT
/*
 * Copyright (C) 2015-2019 Jason A. Donenfeld <Jason@zx2c4.com>. All Rights Reserved.
 *
 * BLAKE2s hash and PRF functions.
 * Pure-Rust migration of lib/crypto/blake2s.c.
 */

//! BLAKE2s hash and PRF functions.

use core::ffi::c_uint;
use core::sync::atomic::{compiler_fence, Ordering};
use kernel::prelude::*;

const BLAKE2S_BLOCK_SIZE: usize = 64;
const BLAKE2S_HASH_SIZE: usize = 32;
const BLAKE2S_KEY_SIZE: usize = 32;

const BLAKE2S_IV0: u32 = 0x6A09_E667;
const BLAKE2S_IV1: u32 = 0xBB67_AE85;
const BLAKE2S_IV2: u32 = 0x3C6E_F372;
const BLAKE2S_IV3: u32 = 0xA54F_F53A;
const BLAKE2S_IV4: u32 = 0x510E_527F;
const BLAKE2S_IV5: u32 = 0x9B05_688C;
const BLAKE2S_IV6: u32 = 0x1F83_D9AB;
const BLAKE2S_IV7: u32 = 0x5BE0_CD19;

static BLAKE2S_SIGMA: [[u8; 16]; 10] = [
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
];

/// BLAKE2s hash state shared with the C API.
#[allow(non_camel_case_types)]
#[repr(C)]
pub struct blake2s_ctx {
    h: [u32; 8],
    t: [u32; 2],
    f: [u32; 2],
    buf: [u8; BLAKE2S_BLOCK_SIZE],
    buflen: c_uint,
    outlen: c_uint,
}

#[inline(always)]
fn div_round_up(n: usize, d: usize) -> usize {
    (n + d - 1) / d
}

#[inline(always)]
fn g(
    v: &mut [u32; 16],
    m: &[u32; 16],
    r: usize,
    i: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
) {
    v[a] = v[a]
        .wrapping_add(v[b])
        .wrapping_add(m[BLAKE2S_SIGMA[r][2 * i] as usize]);
    v[d] = (v[d] ^ v[a]).rotate_right(16);
    v[c] = v[c].wrapping_add(v[d]);
    v[b] = (v[b] ^ v[c]).rotate_right(12);
    v[a] = v[a]
        .wrapping_add(v[b])
        .wrapping_add(m[BLAKE2S_SIGMA[r][2 * i + 1] as usize]);
    v[d] = (v[d] ^ v[a]).rotate_right(8);
    v[c] = v[c].wrapping_add(v[d]);
    v[b] = (v[b] ^ v[c]).rotate_right(7);
}

#[inline(always)]
unsafe fn blake2s_increment_counter(ctx: *mut blake2s_ctx, inc: u32) {
    // SAFETY: caller guarantees `ctx` is a valid writable blake2s_ctx.
    unsafe {
        (*ctx).t[0] = (*ctx).t[0].wrapping_add(inc);
        let carry = u32::from((*ctx).t[0] < inc);
        (*ctx).t[1] = (*ctx).t[1].wrapping_add(carry);
    }
}

unsafe fn memzero_explicit_u8(ptr: *mut u8, len: usize) {
    // SAFETY: caller guarantees `ptr` is valid for `len` bytes.
    unsafe {
        let mut i: usize = 0;
        while i < len {
            core::ptr::write_volatile(ptr.add(i), 0u8);
            i += 1;
        }
    }
    compiler_fence(Ordering::SeqCst);
}

unsafe fn blake2s_compress_generic(
    ctx: *mut blake2s_ctx,
    mut data: *const u8,
    mut nblocks: usize,
    inc: u32,
) {
    // Upstream: WARN_ON(IS_ENABLED(DEBUG) && (nblocks > 1 && inc != BLAKE2S_BLOCK_SIZE));
    // Debug-only diagnostic is intentionally not wired to kernel WARN_ON machinery here.

    let mut m = [0u32; 16];
    let mut v = [0u32; 16];

    while nblocks > 0 {
        // SAFETY: caller guarantees `ctx` is valid.
        unsafe {
            blake2s_increment_counter(ctx, inc);
        }

        // memcpy(m, data, BLAKE2S_BLOCK_SIZE); le32_to_cpu_array(m, ARRAY_SIZE(m));
        // SAFETY: caller guarantees `data` points to at least BLAKE2S_BLOCK_SIZE bytes.
        unsafe {
            let mut buf = [0u8; BLAKE2S_BLOCK_SIZE];
            core::ptr::copy_nonoverlapping(data, buf.as_mut_ptr(), BLAKE2S_BLOCK_SIZE);
            let mut i: usize = 0;
            while i < 16 {
                let off = i * 4;
                m[i] = u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]]);
                i += 1;
            }
        }

        // memcpy(v, ctx->h, 32);
        // SAFETY: `ctx` is valid and `v` has 8 u32 elements.
        unsafe {
            core::ptr::copy_nonoverlapping((*ctx).h.as_ptr(), v.as_mut_ptr(), 8);
        }
        v[8] = BLAKE2S_IV0;
        v[9] = BLAKE2S_IV1;
        v[10] = BLAKE2S_IV2;
        v[11] = BLAKE2S_IV3;
        // SAFETY: `ctx` is valid.
        unsafe {
            v[12] = BLAKE2S_IV4 ^ (*ctx).t[0];
            v[13] = BLAKE2S_IV5 ^ (*ctx).t[1];
            v[14] = BLAKE2S_IV6 ^ (*ctx).f[0];
            v[15] = BLAKE2S_IV7 ^ (*ctx).f[1];
        }

        // Unrolled rounds (semantic equivalent of unrolled_full for r in 0..10).
        let mut r: usize = 0;
        while r < 10 {
            g(&mut v, &m, r, 0, 0, 4, 8, 12);
            g(&mut v, &m, r, 1, 1, 5, 9, 13);
            g(&mut v, &m, r, 2, 2, 6, 10, 14);
            g(&mut v, &m, r, 3, 3, 7, 11, 15);
            g(&mut v, &m, r, 4, 0, 5, 10, 15);
            g(&mut v, &m, r, 5, 1, 6, 11, 12);
            g(&mut v, &m, r, 6, 2, 7, 8, 13);
            g(&mut v, &m, r, 7, 3, 4, 9, 14);
            r += 1;
        }

        // for (i = 0; i < 8; ++i) ctx->h[i] ^= v[i] ^ v[i + 8];
        // SAFETY: `ctx` is valid.
        unsafe {
            let mut i: usize = 0;
            while i < 8 {
                (*ctx).h[i] ^= v[i] ^ v[i + 8];
                i += 1;
            }
        }

        // SAFETY: caller guarantees `data` has nblocks * BLAKE2S_BLOCK_SIZE bytes.
        unsafe {
            data = data.add(BLAKE2S_BLOCK_SIZE);
        }
        nblocks -= 1;
    }
}

unsafe fn __blake2s_init(ctx: *mut blake2s_ctx, outlen: usize, key: *const u8, keylen: usize) {
    // SAFETY: caller guarantees `ctx` is valid and writable.
    unsafe {
        (*ctx).h[0] = BLAKE2S_IV0 ^ (0x0101_0000u32 | ((keylen as u32) << 8) | (outlen as u32));
        (*ctx).h[1] = BLAKE2S_IV1;
        (*ctx).h[2] = BLAKE2S_IV2;
        (*ctx).h[3] = BLAKE2S_IV3;
        (*ctx).h[4] = BLAKE2S_IV4;
        (*ctx).h[5] = BLAKE2S_IV5;
        (*ctx).h[6] = BLAKE2S_IV6;
        (*ctx).h[7] = BLAKE2S_IV7;
        (*ctx).t[0] = 0;
        (*ctx).t[1] = 0;
        (*ctx).f[0] = 0;
        (*ctx).f[1] = 0;
        (*ctx).buflen = 0;
        (*ctx).outlen = outlen as c_uint;
    }

    if keylen > 0 {
        // Upstream:
        //   memcpy(state->buf, key, keylen);
        //   memset(&state->buf[keylen], 0, BLAKE2S_BLOCK_SIZE - keylen);
        //   blake2s_update(state, state->buf, BLAKE2S_BLOCK_SIZE);
        // The net effect is: buf contains the zero-padded key and
        // buflen == BLAKE2S_BLOCK_SIZE. Stage that directly to avoid the
        // upstream self-copy through blake2s_update.
        // SAFETY: caller guarantees `key` is valid for `keylen` bytes and `ctx` is valid.
        unsafe {
            core::ptr::copy_nonoverlapping(key, (*ctx).buf.as_mut_ptr(), keylen);
            core::ptr::write_bytes((*ctx).buf.as_mut_ptr().add(keylen), 0, BLAKE2S_BLOCK_SIZE - keylen);
            (*ctx).buflen = BLAKE2S_BLOCK_SIZE as c_uint;
        }
    }
}

/// # Safety
///
/// `ctx` must point to a valid writable `blake2s_ctx`.
#[no_mangle]
pub unsafe extern "C" fn blake2s_init(ctx: *mut blake2s_ctx, outlen: usize) {
    // Upstream debug checks (WARN_ON) are not wired here.
    // SAFETY: caller guarantees `ctx` is valid.
    unsafe {
        __blake2s_init(ctx, outlen, core::ptr::null(), 0);
    }
}

/// # Safety
///
/// `ctx` must point to a valid writable `blake2s_ctx`.
/// If `keylen > 0`, `key` must point to at least `keylen` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn blake2s_init_key(
    ctx: *mut blake2s_ctx,
    outlen: usize,
    key: *const u8,
    keylen: usize,
) {
    // Upstream debug checks (WARN_ON) are not wired here.
    // SAFETY: caller guarantees pointers/lengths are valid.
    unsafe {
        __blake2s_init(ctx, outlen, key, keylen);
    }
}

/// # Safety
///
/// `ctx` must point to a valid initialized `blake2s_ctx`.
/// If `inlen > 0`, `in_` must point to at least `inlen` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn blake2s_update(ctx: *mut blake2s_ctx, mut in_: *const u8, mut inlen: usize) {
    if inlen == 0 {
        return;
    }

    // SAFETY: caller guarantees `ctx` is valid.
    let buflen = unsafe { (*ctx).buflen as usize };
    let fill = BLAKE2S_BLOCK_SIZE - buflen;

    if inlen > fill {
        // SAFETY: caller guarantees `in_` readable for `fill` and `ctx->buf` writable.
        unsafe {
            core::ptr::copy_nonoverlapping(in_, (*ctx).buf.as_mut_ptr().add(buflen), fill);
        }
        // SAFETY: `ctx` and its buffer are valid.
        unsafe {
            let buf_ptr = (*ctx).buf.as_ptr();
            blake2s_compress_generic(ctx, buf_ptr, 1, BLAKE2S_BLOCK_SIZE as u32);
            (*ctx).buflen = 0;
        }
        // SAFETY: caller guarantees `in_` has at least `fill` bytes.
        unsafe {
            in_ = in_.add(fill);
        }
        inlen -= fill;
    }

    if inlen > BLAKE2S_BLOCK_SIZE {
        let nblocks = div_round_up(inlen, BLAKE2S_BLOCK_SIZE);
        // SAFETY: `in_` has enough bytes for (nblocks - 1) blocks.
        unsafe {
            blake2s_compress_generic(ctx, in_, nblocks - 1, BLAKE2S_BLOCK_SIZE as u32);
            in_ = in_.add(BLAKE2S_BLOCK_SIZE * (nblocks - 1));
        }
        inlen -= BLAKE2S_BLOCK_SIZE * (nblocks - 1);
    }

    // SAFETY: `ctx` is valid; `in_` readable for `inlen`; destination is within buf.
    unsafe {
        let buflen2 = (*ctx).buflen as usize;
        core::ptr::copy(in_, (*ctx).buf.as_mut_ptr().add(buflen2), inlen);
        (*ctx).buflen = (buflen2 + inlen) as c_uint;
    }
}

/// # Safety
///
/// `ctx` must point to a valid initialized `blake2s_ctx`.
/// `out` must point to at least `ctx->outlen` writable bytes.
#[no_mangle]
pub unsafe extern "C" fn blake2s_final(ctx: *mut blake2s_ctx, out: *mut u8) {
    // Upstream: WARN_ON(IS_ENABLED(DEBUG) && !out);
    // Debug-only diagnostic is intentionally not wired here.

    // blake2s_set_lastblock(ctx): ctx->f[0] = -1;
    // SAFETY: caller guarantees `ctx` is valid.
    unsafe {
        (*ctx).f[0] = u32::MAX;
    }

    // memset(ctx->buf + ctx->buflen, 0, BLAKE2S_BLOCK_SIZE - ctx->buflen);
    // SAFETY: `ctx` is valid.
    let buflen = unsafe { (*ctx).buflen as usize };
    // SAFETY: destination is within `ctx->buf`.
    unsafe {
        core::ptr::write_bytes((*ctx).buf.as_mut_ptr().add(buflen), 0, BLAKE2S_BLOCK_SIZE - buflen);
    }

    // blake2s_compress(ctx, ctx->buf, 1, ctx->buflen);
    // SAFETY: `ctx` and its buffer are valid.
    unsafe {
        let buf_ptr = (*ctx).buf.as_ptr();
        blake2s_compress_generic(ctx, buf_ptr, 1, buflen as u32);
    }

    // cpu_to_le32_array(ctx->h, ARRAY_SIZE(ctx->h));
    // SAFETY: `ctx` is valid.
    unsafe {
        let mut i: usize = 0;
        while i < 8 {
            (*ctx).h[i] = (*ctx).h[i].to_le();
            i += 1;
        }
    }

    // memcpy(out, ctx->h, ctx->outlen);
    // SAFETY: `ctx` is valid; `out` is valid for `outlen` bytes.
    let outlen = unsafe { (*ctx).outlen as usize };
    // SAFETY: source and destination are valid for `outlen` bytes and do not overlap.
    unsafe {
        core::ptr::copy_nonoverlapping((*ctx).h.as_ptr().cast::<u8>(), out, outlen);
    }

    // memzero_explicit(ctx, sizeof(*ctx));
    // SAFETY: `ctx` points to a valid `blake2s_ctx`.
    unsafe {
        memzero_explicit_u8(ctx.cast::<u8>(), core::mem::size_of::<blake2s_ctx>());
    }
}

/// # Safety
///
/// `out` must point to at least `outlen` writable bytes.
/// If `inlen > 0`, `in_` must point to at least `inlen` readable bytes.
/// If `keylen > 0`, `key` must point to at least `keylen` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn blake2s(
    out: *mut u8,
    in_: *const u8,
    key: *const u8,
    outlen: usize,
    inlen: usize,
    keylen: usize,
) {
    // Upstream debug checks (WARN_ON) are not wired here.
    let mut state = blake2s_ctx {
        h: [0u32; 8],
        t: [0u32; 2],
        f: [0u32; 2],
        buf: [0u8; BLAKE2S_BLOCK_SIZE],
        buflen: 0,
        outlen: 0,
    };
    let state_ptr: *mut blake2s_ctx = &mut state as *mut blake2s_ctx;

    // SAFETY: `state_ptr` is valid; key/in/out pointers are caller-provided as required.
    unsafe {
        __blake2s_init(state_ptr, outlen, key, keylen);
        blake2s_update(state_ptr, in_, inlen);
        blake2s_final(state_ptr, out);
    }
}

kernel::export_c_symbol!(blake2s_update);
kernel::export_c_symbol!(blake2s_final);
kernel::export_c_symbol!(blake2s_init);
kernel::export_c_symbol!(blake2s_init_key);
kernel::export_c_symbol!(blake2s);

#[kunit_tests(blake2s_rust)]
mod tests {
    use super::*;

    fn new_ctx() -> blake2s_ctx {
        blake2s_ctx {
            h: [0u32; 8],
            t: [0u32; 2],
            f: [0u32; 2],
            buf: [0u8; BLAKE2S_BLOCK_SIZE],
            buflen: 0,
            outlen: 0,
        }
    }

    fn assert_bytes_eq(actual: &[u8], expected: &[u8]) {
        assert_eq!(actual.len(), expected.len());
        let mut i: usize = 0;
        while i < actual.len() {
            assert_eq!(actual[i], expected[i]);
            i += 1;
        }
    }

    #[test]
    fn test_unkeyed_empty() {
        let mut out = [0u8; BLAKE2S_HASH_SIZE];
        let expected: [u8; BLAKE2S_HASH_SIZE] = [
            0x69, 0x21, 0x7a, 0x30, 0x79, 0x90, 0x80, 0x94, 0xe1, 0x11, 0x21, 0xd0, 0x42, 0x35,
            0x4a, 0x7c, 0x1f, 0x55, 0xb6, 0x48, 0x2c, 0xa1, 0xa5, 0x1e, 0x1b, 0x25, 0x0d, 0xfd,
            0x1e, 0xd0, 0xee, 0xf9,
        ];
        // SAFETY: output buffer is valid for BLAKE2S_HASH_SIZE bytes; inlen/keylen are 0.
        unsafe {
            blake2s(
                out.as_mut_ptr(),
                core::ptr::null(),
                core::ptr::null(),
                BLAKE2S_HASH_SIZE,
                0,
                0,
            );
        }
        assert_bytes_eq(&out, &expected);
    }

    #[test]
    fn test_unkeyed_abc() {
        let mut out = [0u8; BLAKE2S_HASH_SIZE];
        let input: [u8; 3] = [b'a', b'b', b'c'];
        let expected: [u8; BLAKE2S_HASH_SIZE] = [
            0x50, 0x8c, 0x5e, 0x8c, 0x32, 0x7c, 0x14, 0xe2, 0xe1, 0xa7, 0x2b, 0xa3, 0x4e, 0xeb,
            0x45, 0x2f, 0x37, 0x45, 0x8b, 0x20, 0x9e, 0xd6, 0x3a, 0x29, 0x4d, 0x99, 0x9b, 0x4c,
            0x86, 0x67, 0x59, 0x82,
        ];
        // SAFETY: input/output buffers are valid for the provided lengths.
        unsafe {
            blake2s(
                out.as_mut_ptr(),
                input.as_ptr(),
                core::ptr::null(),
                BLAKE2S_HASH_SIZE,
                input.len(),
                0,
            );
        }
        assert_bytes_eq(&out, &expected);
    }

    #[test]
    fn test_keyed_empty_rfc_vector() {
        let mut key = [0u8; BLAKE2S_KEY_SIZE];
        let mut i: usize = 0;
        while i < BLAKE2S_KEY_SIZE {
            key[i] = i as u8;
            i += 1;
        }

        let mut out = [0u8; BLAKE2S_HASH_SIZE];
        let expected: [u8; BLAKE2S_HASH_SIZE] = [
            0x48, 0xa8, 0x99, 0x7d, 0xa4, 0x07, 0x87, 0x6b, 0x3d, 0x79, 0xc0, 0xd9, 0x23, 0x25,
            0xad, 0x3b, 0x89, 0xcb, 0xb7, 0x54, 0xd8, 0x6a, 0xb7, 0x1a, 0xee, 0x04, 0x7a, 0xd3,
            0x45, 0xfd, 0x2c, 0x49,
        ];
        // SAFETY: key/output buffers are valid; inlen is 0.
        unsafe {
            blake2s(
                out.as_mut_ptr(),
                core::ptr::null(),
                key.as_ptr(),
                BLAKE2S_HASH_SIZE,
                0,
                key.len(),
            );
        }
        assert_bytes_eq(&out, &expected);
    }

    #[test]
    fn test_keyed_block_vector() {
        let mut key = [0u8; BLAKE2S_KEY_SIZE];
        let mut input = [0u8; BLAKE2S_BLOCK_SIZE];
        let mut i: usize = 0;
        while i < BLAKE2S_KEY_SIZE {
            key[i] = i as u8;
            i += 1;
        }
        i = 0;
        while i < BLAKE2S_BLOCK_SIZE {
            input[i] = i as u8;
            i += 1;
        }

        let mut out = [0u8; BLAKE2S_HASH_SIZE];
        let expected: [u8; BLAKE2S_HASH_SIZE] = [
            0x89, 0x75, 0xb0, 0x57, 0x7f, 0xd3, 0x55, 0x66, 0xd7, 0x50, 0xb3, 0x62, 0xb0, 0x89,
            0x7a, 0x26, 0xc3, 0x99, 0x13, 0x6d, 0xf0, 0x7b, 0xab, 0xab, 0xbd, 0xe6, 0x20, 0x3f,
            0xf2, 0x95, 0x4e, 0xd4,
        ];
        // SAFETY: key/input/output buffers are valid for the provided lengths.
        unsafe {
            blake2s(
                out.as_mut_ptr(),
                input.as_ptr(),
                key.as_ptr(),
                BLAKE2S_HASH_SIZE,
                input.len(),
                key.len(),
            );
        }
        assert_bytes_eq(&out, &expected);
    }

    #[test]
    fn test_incremental_equals_oneshot() {
        let mut input = [0u8; 256];
        let mut i: usize = 0;
        while i < input.len() {
            input[i] = i as u8;
            i += 1;
        }

        let mut oneshot = [0u8; BLAKE2S_HASH_SIZE];
        // SAFETY: buffers are valid for the provided lengths.
        unsafe {
            blake2s(
                oneshot.as_mut_ptr(),
                input.as_ptr(),
                core::ptr::null(),
                BLAKE2S_HASH_SIZE,
                input.len(),
                0,
            );
        }

        let mut state = new_ctx();
        // SAFETY: `state` is a valid writable context.
        unsafe {
            blake2s_init(&mut state as *mut blake2s_ctx, BLAKE2S_HASH_SIZE);
        }

        let chunks: [usize; 5] = [1, 63, 64, 65, 63];
        let mut off: usize = 0;
        let mut c: usize = 0;
        while c < chunks.len() {
            let n = chunks[c];
            // SAFETY: `state` is initialized; input slice at `off` is valid for `n`.
            unsafe {
                blake2s_update(&mut state as *mut blake2s_ctx, input.as_ptr().add(off), n);
            }
            off += n;
            c += 1;
        }

        let mut incremental = [0u8; BLAKE2S_HASH_SIZE];
        // SAFETY: `state` is initialized; output buffer is valid.
        unsafe {
            blake2s_final(&mut state as *mut blake2s_ctx, incremental.as_mut_ptr());
        }
        assert_bytes_eq(&incremental, &oneshot);
    }

    #[test]
    fn test_keyed_incremental_equals_oneshot() {
        let mut key = [0u8; BLAKE2S_KEY_SIZE];
        let mut input = [0u8; 200];
        let mut i: usize = 0;
        while i < key.len() {
            key[i] = (i as u8).wrapping_mul(3).wrapping_add(1);
            i += 1;
        }
        i = 0;
        while i < input.len() {
            input[i] = (i as u8).wrapping_mul(7).wrapping_add(2);
            i += 1;
        }

        let mut oneshot = [0u8; BLAKE2S_HASH_SIZE];
        // SAFETY: buffers are valid for the provided lengths.
        unsafe {
            blake2s(
                oneshot.as_mut_ptr(),
                input.as_ptr(),
                key.as_ptr(),
                BLAKE2S_HASH_SIZE,
                input.len(),
                key.len(),
            );
        }

        let mut state = new_ctx();
        // SAFETY: `state` is valid; key buffer is valid.
        unsafe {
            blake2s_init_key(
                &mut state as *mut blake2s_ctx,
                BLAKE2S_HASH_SIZE,
                key.as_ptr(),
                key.len(),
            );
        }

        let chunks: [usize; 4] = [13, 51, 64, 72];
        let mut off: usize = 0;
        let mut c: usize = 0;
        while c < chunks.len() {
            let n = chunks[c];
            // SAFETY: `state` is initialized; input slice at `off` is valid for `n`.
            unsafe {
                blake2s_update(&mut state as *mut blake2s_ctx, input.as_ptr().add(off), n);
            }
            off += n;
            c += 1;
        }

        let mut incremental = [0u8; BLAKE2S_HASH_SIZE];
        // SAFETY: `state` is initialized; output buffer is valid.
        unsafe {
            blake2s_final(&mut state as *mut blake2s_ctx, incremental.as_mut_ptr());
        }
        assert_bytes_eq(&incremental, &oneshot);
    }
}

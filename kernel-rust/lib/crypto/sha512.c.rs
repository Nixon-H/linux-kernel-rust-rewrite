// SPDX-License-Identifier: GPL-2.0-or-later
/*
 * SHA-384, SHA-512, HMAC-SHA384, and HMAC-SHA512 library functions
 *
 * Transcription from lib/crypto/sha512.c.
 *
 * Copyright (c) Jean-Luc Cooke <jlcooke@certainkey.com>
 * Copyright (c) Andrew McDonald <andrew@mcdonald.org.uk>
 * Copyright (c) 2003 Kyle McMartin <kyle@debian.org>
 * Copyright 2025 Google LLC
 */

//! Generic software implementation only.
//! Architecture-accelerated `sha512_blocks` is not claimed or wired here.
//! Module init/exit FIPS self-test hook from the C file is omitted because this
//! translation provides the library functions only and no module init/exit is
//! required for the target integrated-object configuration.

use kernel::prelude::*;

const SHA384_DIGEST_SIZE: usize = 48;
const SHA512_DIGEST_SIZE: usize = 64;
const SHA512_BLOCK_SIZE: usize = 128;

const HMAC_IPAD_VALUE: u8 = 0x36;
const HMAC_OPAD_VALUE: u8 = 0x5c;

#[repr(C)]
#[derive(Copy, Clone)]
/// SHA-512 compression state words exactly matching the upstream block-state layout.
pub struct Sha512BlockState {
    /// Eight 64-bit compression state words.
    pub h: [u64; 8],
}

#[repr(C)]
#[derive(Copy, Clone)]
/// Internal streaming SHA-384/SHA-512 context matching `struct __sha512_ctx`.
pub struct Sha512CtxInner {
    /// Compression state copied from the initial state or chaining value.
    pub state: Sha512BlockState,
    /// Low 64 bits of the unpadding byte count.
    pub bytecount_lo: u64,
    /// Number of carries out of `bytecount_lo`.
    pub bytecount_hi: u64,
    /// Pending partial-block bytes.
    pub buf: [u8; SHA512_BLOCK_SIZE],
}

#[repr(C)]
#[derive(Copy, Clone)]
/// Public SHA-384 context wrapper matching upstream ABI layout.
pub struct Sha384Ctx {
    /// Wrapped internal SHA-384 context.
    pub ctx: Sha512CtxInner,
}

#[repr(C)]
#[derive(Copy, Clone)]
/// Public SHA-512 context wrapper matching upstream ABI layout.
pub struct Sha512Ctx {
    /// Wrapped internal SHA-512 context.
    pub ctx: Sha512CtxInner,
}

#[repr(C)]
#[derive(Copy, Clone)]
/// Prepared inner and outer hash states for HMAC-SHA-512.
pub struct HmacSha512KeyInner {
    /// Compression state after processing the inner padded key block.
    pub istate: Sha512BlockState,
    /// Compression state after processing the outer padded key block.
    pub ostate: Sha512BlockState,
}

#[repr(C)]
#[derive(Copy, Clone)]
/// Streaming HMAC-SHA-512 context matching `struct __hmac_sha512_ctx`.
pub struct HmacSha512CtxInner {
    /// Inner streaming hash context.
    pub sha_ctx: Sha512CtxInner,
    /// Outer compression state used for the final block.
    pub ostate: Sha512BlockState,
}

#[repr(C)]
#[derive(Copy, Clone)]
/// Prepared HMAC-SHA-384 key wrapper matching upstream ABI layout.
pub struct HmacSha384Key {
    /// Wrapped prepared HMAC key.
    pub key: HmacSha512KeyInner,
}

#[repr(C)]
#[derive(Copy, Clone)]
/// Streaming HMAC-SHA-384 context wrapper matching upstream ABI layout.
pub struct HmacSha384Ctx {
    /// Wrapped internal HMAC context.
    pub ctx: HmacSha512CtxInner,
}

#[repr(C)]
#[derive(Copy, Clone)]
/// Prepared HMAC-SHA-512 key wrapper matching upstream ABI layout.
pub struct HmacSha512Key {
    /// Wrapped prepared HMAC key.
    pub key: HmacSha512KeyInner,
}

#[repr(C)]
#[derive(Copy, Clone)]
/// Streaming HMAC-SHA-512 context wrapper matching upstream ABI layout.
pub struct HmacSha512Ctx {
    /// Wrapped internal HMAC context.
    pub ctx: HmacSha512CtxInner,
}

#[repr(C)]
union DerivedKey {
    b: [u8; SHA512_BLOCK_SIZE],
    w: [core::ffi::c_ulong; SHA512_BLOCK_SIZE / core::mem::size_of::<core::ffi::c_ulong>()],
}

const _: () = assert!(core::mem::size_of::<Sha512BlockState>() == 64);
const _: () = assert!(core::mem::align_of::<Sha512BlockState>() == 8);
const _: () = assert!(core::mem::size_of::<Sha512CtxInner>() == 208);
const _: () = assert!(core::mem::align_of::<Sha512CtxInner>() == 8);
const _: () = assert!(core::mem::offset_of!(Sha512CtxInner, buf) == 80);
const _: () = assert!(core::mem::size_of::<Sha384Ctx>() == 208);
const _: () = assert!(core::mem::size_of::<Sha512Ctx>() == 208);
const _: () = assert!(core::mem::size_of::<HmacSha512KeyInner>() == 128);
const _: () = assert!(core::mem::size_of::<HmacSha512CtxInner>() == 272);
const _: () = assert!(core::mem::size_of::<HmacSha384Key>() == 128);
const _: () = assert!(core::mem::size_of::<HmacSha384Ctx>() == 272);
const _: () = assert!(core::mem::size_of::<HmacSha512Key>() == 128);
const _: () = assert!(core::mem::size_of::<HmacSha512Ctx>() == 272);
const _: () = assert!(core::mem::size_of::<DerivedKey>() == 128);

const SHA384_H0: u64 = 0xcbbb9d5dc1059ed8;
const SHA384_H1: u64 = 0x629a292a367cd507;
const SHA384_H2: u64 = 0x9159015a3070dd17;
const SHA384_H3: u64 = 0x152fecd8f70e5939;
const SHA384_H4: u64 = 0x67332667ffc00b31;
const SHA384_H5: u64 = 0x8eb44a8768581511;
const SHA384_H6: u64 = 0xdb0c2e0d64f98fa7;
const SHA384_H7: u64 = 0x47b5481dbefa4fa4;

const SHA512_H0: u64 = 0x6a09e667f3bcc908;
const SHA512_H1: u64 = 0xbb67ae8584caa73b;
const SHA512_H2: u64 = 0x3c6ef372fe94f82b;
const SHA512_H3: u64 = 0xa54ff53a5f1d36f1;
const SHA512_H4: u64 = 0x510e527fade682d1;
const SHA512_H5: u64 = 0x9b05688c2b3e6c1f;
const SHA512_H6: u64 = 0x1f83d9abfb41bd6b;
const SHA512_H7: u64 = 0x5be0cd19137e2179;

static SHA384_IV: Sha512BlockState = Sha512BlockState {
    h: [
        SHA384_H0, SHA384_H1, SHA384_H2, SHA384_H3, SHA384_H4, SHA384_H5, SHA384_H6, SHA384_H7,
    ],
};

static SHA512_IV: Sha512BlockState = Sha512BlockState {
    h: [
        SHA512_H0, SHA512_H1, SHA512_H2, SHA512_H3, SHA512_H4, SHA512_H5, SHA512_H6, SHA512_H7,
    ],
};

static SHA512_K: [u64; 80] = [
    0x428a2f98d728ae22,
    0x7137449123ef65cd,
    0xb5c0fbcfec4d3b2f,
    0xe9b5dba58189dbbc,
    0x3956c25bf348b538,
    0x59f111f1b605d019,
    0x923f82a4af194f9b,
    0xab1c5ed5da6d8118,
    0xd807aa98a3030242,
    0x12835b0145706fbe,
    0x243185be4ee4b28c,
    0x550c7dc3d5ffb4e2,
    0x72be5d74f27b896f,
    0x80deb1fe3b1696b1,
    0x9bdc06a725c71235,
    0xc19bf174cf692694,
    0xe49b69c19ef14ad2,
    0xefbe4786384f25e3,
    0x0fc19dc68b8cd5b5,
    0x240ca1cc77ac9c65,
    0x2de92c6f592b0275,
    0x4a7484aa6ea6e483,
    0x5cb0a9dcbd41fbd4,
    0x76f988da831153b5,
    0x983e5152ee66dfab,
    0xa831c66d2db43210,
    0xb00327c898fb213f,
    0xbf597fc7beef0ee4,
    0xc6e00bf33da88fc2,
    0xd5a79147930aa725,
    0x06ca6351e003826f,
    0x142929670a0e6e70,
    0x27b70a8546d22ffc,
    0x2e1b21385c26c926,
    0x4d2c6dfc5ac42aed,
    0x53380d139d95b3df,
    0x650a73548baf63de,
    0x766a0abb3c77b2a8,
    0x81c2c92e47edaee6,
    0x92722c851482353b,
    0xa2bfe8a14cf10364,
    0xa81a664bbc423001,
    0xc24b8b70d0f89791,
    0xc76c51a30654be30,
    0xd192e819d6ef5218,
    0xd69906245565a910,
    0xf40e35855771202a,
    0x106aa07032bbd1b8,
    0x19a4c116b8d2d0c8,
    0x1e376c085141ab53,
    0x2748774cdf8eeb99,
    0x34b0bcb5e19b48a8,
    0x391c0cb3c5c95a63,
    0x4ed8aa4ae3418acb,
    0x5b9cca4f7763e373,
    0x682e6ff3d6b2b8a3,
    0x748f82ee5defb2fc,
    0x78a5636f43172f60,
    0x84c87814a1f0ab72,
    0x8cc702081a6439ec,
    0x90befffa23631e28,
    0xa4506cebde82bde9,
    0xbef9a3f7b2c67915,
    0xc67178f2e372532b,
    0xca273eceea26619c,
    0xd186b8c721c0c207,
    0xeada7dd6cde0eb1e,
    0xf57d4f7fee6ed178,
    0x06f067aa72176fba,
    0x0a637dc5a2c898a6,
    0x113f9804bef90dae,
    0x1b710b35131c471b,
    0x28db77f523047d84,
    0x32caab7b40c72493,
    0x3c9ebe0a15c9bebc,
    0x431d67c49c100d4c,
    0x4cc5d4becb3e42b6,
    0x597f299cfc657e2a,
    0x5fcb6fab3ad6faec,
    0x6c44198c4a475817,
];

#[inline(always)]
fn ch(x: u64, y: u64, z: u64) -> u64 {
    z ^ (x & (y ^ z))
}

#[inline(always)]
fn maj(x: u64, y: u64, z: u64) -> u64 {
    (x & y) | (z & (x | y))
}

#[inline(always)]
fn e0(x: u64) -> u64 {
    x.rotate_right(28) ^ x.rotate_right(34) ^ x.rotate_right(39)
}

#[inline(always)]
fn e1(x: u64) -> u64 {
    x.rotate_right(14) ^ x.rotate_right(18) ^ x.rotate_right(41)
}

#[inline(always)]
fn s0(x: u64) -> u64 {
    x.rotate_right(1) ^ x.rotate_right(8) ^ (x >> 7)
}

#[inline(always)]
fn s1(x: u64) -> u64 {
    x.rotate_right(19) ^ x.rotate_right(61) ^ (x >> 6)
}

#[inline(always)]
unsafe fn get_unaligned_be64(ptr: *const u8) -> u64 {
    unsafe {
    let mut tmp = [0u8; 8];
    core::ptr::copy_nonoverlapping(ptr, tmp.as_mut_ptr(), 8);
    u64::from_be_bytes(tmp)

    }
}

#[inline(always)]
unsafe fn put_unaligned_be64(val: u64, ptr: *mut u8) {
    unsafe {
    let tmp = val.to_be_bytes();
    core::ptr::copy_nonoverlapping(tmp.as_ptr(), ptr, 8);

    }
}

#[inline(always)]
unsafe fn put_unaligned_be32(val: u32, ptr: *mut u8) {
    unsafe {
    let tmp = val.to_be_bytes();
    core::ptr::copy_nonoverlapping(tmp.as_ptr(), ptr, 4);

    }
}

#[inline(always)]
unsafe fn memzero_explicit(ptr: *mut u8, len: usize) {
    unsafe {
    let mut i = 0usize;
    while i < len {
        core::ptr::write_volatile(ptr.add(i), 0u8);
        i += 1;
    }
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);

    }
}

#[inline(always)]
fn repeat_byte(byte: u8) -> core::ffi::c_ulong {
    let mut v: core::ffi::c_ulong = 0;
    let mut i = 0usize;
    while i < core::mem::size_of::<core::ffi::c_ulong>() {
        v |= (byte as core::ffi::c_ulong) << (i * 8);
        i += 1;
    }
    v
}

unsafe fn sha512_block_generic(state: &mut Sha512BlockState, data: *const u8) {
    unsafe {
    let mut a = state.h[0];
    let mut b = state.h[1];
    let mut c = state.h[2];
    let mut d = state.h[3];
    let mut e = state.h[4];
    let mut f = state.h[5];
    let mut g = state.h[6];
    let mut h = state.h[7];
    let mut w = [0u64; 16];

    let mut j: usize = 0;
    while j < 16 {
        w[j] = get_unaligned_be64(data.add(j * core::mem::size_of::<u64>()));
        j += 1;
    }

    let mut i: usize = 0;
    while i < 80 {
        if (i & 15) == 0 && i != 0 {
            let mut jj: usize = 0;
            while jj < 16 {
                let w15 = w[(jj.wrapping_sub(15)) & 15];
                let w2 = w[(jj.wrapping_sub(2)) & 15];
                let w7 = w[(jj.wrapping_sub(7)) & 15];
                w[jj & 15] = w[jj & 15]
                    .wrapping_add(s1(w2))
                    .wrapping_add(w7)
                    .wrapping_add(s0(w15));
                jj += 1;
            }
        }

        let mut t1 = h
            .wrapping_add(e1(e))
            .wrapping_add(ch(e, f, g))
            .wrapping_add(SHA512_K[i])
            .wrapping_add(w[i & 15]);
        let mut t2 = e0(a).wrapping_add(maj(a, b, c));
        d = d.wrapping_add(t1);
        h = t1.wrapping_add(t2);

        t1 = g
            .wrapping_add(e1(d))
            .wrapping_add(ch(d, e, f))
            .wrapping_add(SHA512_K[i + 1])
            .wrapping_add(w[(i & 15) + 1]);
        t2 = e0(h).wrapping_add(maj(h, a, b));
        c = c.wrapping_add(t1);
        g = t1.wrapping_add(t2);

        t1 = f
            .wrapping_add(e1(c))
            .wrapping_add(ch(c, d, e))
            .wrapping_add(SHA512_K[i + 2])
            .wrapping_add(w[(i & 15) + 2]);
        t2 = e0(g).wrapping_add(maj(g, h, a));
        b = b.wrapping_add(t1);
        f = t1.wrapping_add(t2);

        t1 = e
            .wrapping_add(e1(b))
            .wrapping_add(ch(b, c, d))
            .wrapping_add(SHA512_K[i + 3])
            .wrapping_add(w[(i & 15) + 3]);
        t2 = e0(f).wrapping_add(maj(f, g, h));
        a = a.wrapping_add(t1);
        e = t1.wrapping_add(t2);

        t1 = d
            .wrapping_add(e1(a))
            .wrapping_add(ch(a, b, c))
            .wrapping_add(SHA512_K[i + 4])
            .wrapping_add(w[(i & 15) + 4]);
        t2 = e0(e).wrapping_add(maj(e, f, g));
        h = h.wrapping_add(t1);
        d = t1.wrapping_add(t2);

        t1 = c
            .wrapping_add(e1(h))
            .wrapping_add(ch(h, a, b))
            .wrapping_add(SHA512_K[i + 5])
            .wrapping_add(w[(i & 15) + 5]);
        t2 = e0(d).wrapping_add(maj(d, e, f));
        g = g.wrapping_add(t1);
        c = t1.wrapping_add(t2);

        t1 = b
            .wrapping_add(e1(g))
            .wrapping_add(ch(g, h, a))
            .wrapping_add(SHA512_K[i + 6])
            .wrapping_add(w[(i & 15) + 6]);
        t2 = e0(c).wrapping_add(maj(c, d, e));
        f = f.wrapping_add(t1);
        b = t1.wrapping_add(t2);

        t1 = a
            .wrapping_add(e1(f))
            .wrapping_add(ch(f, g, h))
            .wrapping_add(SHA512_K[i + 7])
            .wrapping_add(w[(i & 15) + 7]);
        t2 = e0(b).wrapping_add(maj(b, c, d));
        e = e.wrapping_add(t1);
        a = t1.wrapping_add(t2);

        i += 8;
    }

    state.h[0] = state.h[0].wrapping_add(a);
    state.h[1] = state.h[1].wrapping_add(b);
    state.h[2] = state.h[2].wrapping_add(c);
    state.h[3] = state.h[3].wrapping_add(d);
    state.h[4] = state.h[4].wrapping_add(e);
    state.h[5] = state.h[5].wrapping_add(f);
    state.h[6] = state.h[6].wrapping_add(g);
    state.h[7] = state.h[7].wrapping_add(h);

    }
}

unsafe fn sha512_blocks_generic(state: &mut Sha512BlockState, mut data: *const u8, mut nblocks: usize) {
    unsafe {
    loop {
        sha512_block_generic(state, data);
        data = data.add(SHA512_BLOCK_SIZE);
        nblocks -= 1;
        if nblocks == 0 {
            break;
        }
    }

    }
}

/// Generic software path only; architecture-accelerated sha512_blocks is not claimed.
#[inline(always)]
unsafe fn sha512_blocks(state: &mut Sha512BlockState, data: *const u8, nblocks: usize) {
    unsafe {
    sha512_blocks_generic(state, data, nblocks);

    }
}

unsafe fn __sha512_init(ctx: &mut Sha512CtxInner, iv: &Sha512BlockState, initial_bytecount: u64) {
    ctx.state = *iv;
    ctx.bytecount_lo = initial_bytecount;
    ctx.bytecount_hi = 0;
}

#[no_mangle]
/// Initialize a streaming SHA-384 context.
pub unsafe extern "C" fn sha384_init(ctx: *mut Sha384Ctx) {
    unsafe {
    __sha512_init(&mut (*ctx).ctx, &SHA384_IV, 0);

    }
}
kernel::export_c_symbol_gpl!(sha384_init);

#[no_mangle]
/// Initialize a streaming SHA-512 context.
pub unsafe extern "C" fn sha512_init(ctx: *mut Sha512Ctx) {
    unsafe {
    __sha512_init(&mut (*ctx).ctx, &SHA512_IV, 0);

    }
}
kernel::export_c_symbol_gpl!(sha512_init);

#[no_mangle]
/// Consume bytes into an internal SHA-512-family context.
pub unsafe extern "C" fn __sha512_update(ctx: *mut Sha512CtxInner, mut data: *const u8, mut len: usize) {
    unsafe {
    let ctx = &mut *ctx;
    let mut partial = (ctx.bytecount_lo % SHA512_BLOCK_SIZE as u64) as usize;

    let (sum, overflow) = ctx.bytecount_lo.overflowing_add(len as u64);
    ctx.bytecount_lo = sum;
    if overflow {
        ctx.bytecount_hi = ctx.bytecount_hi.wrapping_add(1);
    }

    if partial + len >= SHA512_BLOCK_SIZE {
        let nblocks: usize;

        if partial != 0 {
            let l = SHA512_BLOCK_SIZE - partial;
            core::ptr::copy_nonoverlapping(data, ctx.buf.as_mut_ptr().add(partial), l);
            data = data.add(l);
            len -= l;

            sha512_blocks(&mut ctx.state, ctx.buf.as_ptr(), 1);
        }

        nblocks = len / SHA512_BLOCK_SIZE;
        len %= SHA512_BLOCK_SIZE;

        if nblocks != 0 {
            sha512_blocks(&mut ctx.state, data, nblocks);
            data = data.add(nblocks * SHA512_BLOCK_SIZE);
        }
        partial = 0;
    }
    if len != 0 {
        core::ptr::copy_nonoverlapping(data, ctx.buf.as_mut_ptr().add(partial), len);
    }

    }
}
kernel::export_c_symbol_gpl!(__sha512_update);

unsafe fn __sha512_final(ctx: *mut Sha512CtxInner, out: *mut u8, digest_size: usize) {
    unsafe {
        let bitcount_hi = ((*ctx).bytecount_hi << 3) | ((*ctx).bytecount_lo >> 61);
        let bitcount_lo = (*ctx).bytecount_lo << 3;
        let mut partial = ((*ctx).bytecount_lo % SHA512_BLOCK_SIZE as u64) as usize;

        (*ctx).buf[partial] = 0x80;
        partial += 1;
        if partial > SHA512_BLOCK_SIZE - 16 {
            core::ptr::write_bytes(
                (*ctx).buf.as_mut_ptr().add(partial),
                0,
                SHA512_BLOCK_SIZE - partial,
            );
            sha512_blocks(
                &mut (*ctx).state,
                (*ctx).buf.as_ptr(),
                1,
            );
            partial = 0;
        }
        core::ptr::write_bytes(
            (*ctx).buf.as_mut_ptr().add(partial),
            0,
            SHA512_BLOCK_SIZE - 16 - partial,
        );
        put_unaligned_be64(
            bitcount_hi,
            (*ctx).buf.as_mut_ptr().add(SHA512_BLOCK_SIZE - 16),
        );
        put_unaligned_be64(
            bitcount_lo,
            (*ctx).buf.as_mut_ptr().add(SHA512_BLOCK_SIZE - 8),
        );
        sha512_blocks(
            &mut (*ctx).state,
            (*ctx).buf.as_ptr(),
            1,
        );

        let mut i: usize = 0;
        while i < digest_size {
            put_unaligned_be64((*ctx).state.h[i / 8], out.add(i));
            i += 8;
        }
    }
}

#[no_mangle]
/// Finalize SHA-384, write its digest, and zero the context.
pub unsafe extern "C" fn sha384_final(ctx: *mut Sha384Ctx, out: *mut u8) {
    unsafe {
    __sha512_final(core::ptr::addr_of_mut!((*ctx).ctx), out, SHA384_DIGEST_SIZE);
    memzero_explicit(ctx as *mut u8, core::mem::size_of::<Sha384Ctx>());

    }
}
kernel::export_c_symbol_gpl!(sha384_final);

#[no_mangle]
/// Finalize SHA-512, write its digest, and zero the context.
pub unsafe extern "C" fn sha512_final(ctx: *mut Sha512Ctx, out: *mut u8) {
    unsafe {
    __sha512_final(core::ptr::addr_of_mut!((*ctx).ctx), out, SHA512_DIGEST_SIZE);
    memzero_explicit(ctx as *mut u8, core::mem::size_of::<Sha512Ctx>());

    }
}
kernel::export_c_symbol_gpl!(sha512_final);

#[inline(always)]
unsafe fn sha384_update(ctx: *mut Sha384Ctx, data: *const u8, len: usize) {
    unsafe {
    __sha512_update(&mut (*ctx).ctx, data, len);

    }
}

#[inline(always)]
unsafe fn sha512_update(ctx: *mut Sha512Ctx, data: *const u8, len: usize) {
    unsafe {
    __sha512_update(&mut (*ctx).ctx, data, len);

    }
}

#[no_mangle]
/// Compute a one-shot SHA-384 digest.
pub unsafe extern "C" fn sha384(data: *const u8, len: usize, out: *mut u8) {
    unsafe {
    let mut ctx: Sha384Ctx = core::mem::zeroed();
    sha384_init(&mut ctx);
    sha384_update(&mut ctx, data, len);
    sha384_final(&mut ctx, out);

    }
}
kernel::export_c_symbol_gpl!(sha384);

#[no_mangle]
/// Compute a one-shot SHA-512 digest.
pub unsafe extern "C" fn sha512(data: *const u8, len: usize, out: *mut u8) {
    unsafe {
    let mut ctx: Sha512Ctx = core::mem::zeroed();
    sha512_init(&mut ctx);
    sha512_update(&mut ctx, data, len);
    sha512_final(&mut ctx, out);

    }
}
kernel::export_c_symbol_gpl!(sha512);

unsafe fn __hmac_sha512_preparekey(
    istate: *mut Sha512BlockState,
    ostate: *mut Sha512BlockState,
    raw_key: *const u8,
    raw_key_len: usize,
    iv: &Sha512BlockState,
) {
    unsafe {
    let mut derived_key = DerivedKey {
        b: [0u8; SHA512_BLOCK_SIZE],
    };

    if raw_key_len > SHA512_BLOCK_SIZE {
        if core::ptr::eq(iv as *const Sha512BlockState, &SHA384_IV as *const Sha512BlockState) {
            sha384(raw_key, raw_key_len, derived_key.b.as_mut_ptr());
        } else {
            sha512(raw_key, raw_key_len, derived_key.b.as_mut_ptr());
        }
    } else if raw_key_len != 0 {
        core::ptr::copy_nonoverlapping(raw_key, derived_key.b.as_mut_ptr(), raw_key_len);
    }

    let nwords = SHA512_BLOCK_SIZE / core::mem::size_of::<core::ffi::c_ulong>();
    let ipad = repeat_byte(HMAC_IPAD_VALUE);
    let opad_xor = repeat_byte(HMAC_OPAD_VALUE ^ HMAC_IPAD_VALUE);

    let mut i: usize = 0;
    while i < nwords {
        derived_key.w[i] ^= ipad;
        i += 1;
    }
    *istate = *iv;
    sha512_blocks(&mut *istate, derived_key.b.as_ptr(), 1);

    i = 0;
    while i < nwords {
        derived_key.w[i] ^= opad_xor;
        i += 1;
    }
    *ostate = *iv;
    sha512_blocks(&mut *ostate, derived_key.b.as_ptr(), 1);

    memzero_explicit(
        &mut derived_key as *mut DerivedKey as *mut u8,
        core::mem::size_of::<DerivedKey>(),
    );

    }
}

#[no_mangle]
/// Prepare a reusable HMAC-SHA-384 key.
pub unsafe extern "C" fn hmac_sha384_preparekey(
    key: *mut HmacSha384Key,
    raw_key: *const u8,
    raw_key_len: usize,
) {
    unsafe {
    __hmac_sha512_preparekey(
        &mut (*key).key.istate,
        &mut (*key).key.ostate,
        raw_key,
        raw_key_len,
        &SHA384_IV,
    );

    }
}
kernel::export_c_symbol_gpl!(hmac_sha384_preparekey);

#[no_mangle]
/// Prepare a reusable HMAC-SHA-512 key.
pub unsafe extern "C" fn hmac_sha512_preparekey(
    key: *mut HmacSha512Key,
    raw_key: *const u8,
    raw_key_len: usize,
) {
    unsafe {
    __hmac_sha512_preparekey(
        &mut (*key).key.istate,
        &mut (*key).key.ostate,
        raw_key,
        raw_key_len,
        &SHA512_IV,
    );

    }
}
kernel::export_c_symbol_gpl!(hmac_sha512_preparekey);

#[no_mangle]
/// Initialize an internal HMAC-SHA-512 context from a prepared key.
pub unsafe extern "C" fn __hmac_sha512_init(ctx: *mut HmacSha512CtxInner, key: *const HmacSha512KeyInner) {
    unsafe {
    __sha512_init(&mut (*ctx).sha_ctx, &(*key).istate, SHA512_BLOCK_SIZE as u64);
    (*ctx).ostate = (*key).ostate;

    }
}
kernel::export_c_symbol_gpl!(__hmac_sha512_init);

#[no_mangle]
/// Initialize HMAC-SHA-384 directly from a raw key.
pub unsafe extern "C" fn hmac_sha384_init_usingrawkey(
    ctx: *mut HmacSha384Ctx,
    raw_key: *const u8,
    raw_key_len: usize,
) {
    unsafe {
    __hmac_sha512_preparekey(
        &mut (*ctx).ctx.sha_ctx.state,
        &mut (*ctx).ctx.ostate,
        raw_key,
        raw_key_len,
        &SHA384_IV,
    );
    (*ctx).ctx.sha_ctx.bytecount_lo = SHA512_BLOCK_SIZE as u64;
    (*ctx).ctx.sha_ctx.bytecount_hi = 0;

    }
}
kernel::export_c_symbol_gpl!(hmac_sha384_init_usingrawkey);

#[no_mangle]
/// Initialize HMAC-SHA-512 directly from a raw key.
pub unsafe extern "C" fn hmac_sha512_init_usingrawkey(
    ctx: *mut HmacSha512Ctx,
    raw_key: *const u8,
    raw_key_len: usize,
) {
    unsafe {
    __hmac_sha512_preparekey(
        &mut (*ctx).ctx.sha_ctx.state,
        &mut (*ctx).ctx.ostate,
        raw_key,
        raw_key_len,
        &SHA512_IV,
    );
    (*ctx).ctx.sha_ctx.bytecount_lo = SHA512_BLOCK_SIZE as u64;
    (*ctx).ctx.sha_ctx.bytecount_hi = 0;

    }
}
kernel::export_c_symbol_gpl!(hmac_sha512_init_usingrawkey);

unsafe fn __hmac_sha512_final(ctx: *mut HmacSha512CtxInner, out: *mut u8, digest_size: usize) {
    unsafe {
        // Generate the padded input for the outer hash in ctx->sha_ctx.buf.
        let sha_ctx = core::ptr::addr_of_mut!((*ctx).sha_ctx);
        __sha512_final(sha_ctx, (*sha_ctx).buf.as_mut_ptr(), digest_size);
        core::ptr::write_bytes(
            (*sha_ctx).buf.as_mut_ptr().add(digest_size),
            0,
            SHA512_BLOCK_SIZE - digest_size,
        );
        (*sha_ctx).buf[digest_size] = 0x80;
        put_unaligned_be32(
            (8 * (SHA512_BLOCK_SIZE + digest_size)) as u32,
            (*sha_ctx).buf.as_mut_ptr().add(SHA512_BLOCK_SIZE - 4),
        );

        // Compute the outer hash, which gives the HMAC value.
        sha512_blocks(
            &mut (*ctx).ostate,
            (*sha_ctx).buf.as_ptr(),
            1,
        );
        let mut i: usize = 0;
        while i < digest_size {
            put_unaligned_be64((*ctx).ostate.h[i / 8], out.add(i));
            i += 8;
        }

        memzero_explicit(
            ctx.cast::<u8>(),
            core::mem::size_of::<HmacSha512CtxInner>(),
        );
    }
}

#[no_mangle]
/// Finalize HMAC-SHA-384, write its authentication code, and zero the context.
pub unsafe extern "C" fn hmac_sha384_final(ctx: *mut HmacSha384Ctx, out: *mut u8) {
    unsafe {
    __hmac_sha512_final(core::ptr::addr_of_mut!((*ctx).ctx), out, SHA384_DIGEST_SIZE);

    }
}
kernel::export_c_symbol_gpl!(hmac_sha384_final);

#[no_mangle]
/// Finalize HMAC-SHA-512, write its authentication code, and zero the context.
pub unsafe extern "C" fn hmac_sha512_final(ctx: *mut HmacSha512Ctx, out: *mut u8) {
    unsafe {
    __hmac_sha512_final(core::ptr::addr_of_mut!((*ctx).ctx), out, SHA512_DIGEST_SIZE);

    }
}
kernel::export_c_symbol_gpl!(hmac_sha512_final);

#[inline(always)]
unsafe fn hmac_sha384_init(ctx: *mut HmacSha384Ctx, key: *const HmacSha384Key) {
    unsafe {
    __hmac_sha512_init(&mut (*ctx).ctx, &(*key).key);

    }
}

#[inline(always)]
unsafe fn hmac_sha384_update(ctx: *mut HmacSha384Ctx, data: *const u8, data_len: usize) {
    unsafe {
    __sha512_update(&mut (*ctx).ctx.sha_ctx, data, data_len);

    }
}

#[inline(always)]
unsafe fn hmac_sha512_init(ctx: *mut HmacSha512Ctx, key: *const HmacSha512Key) {
    unsafe {
    __hmac_sha512_init(&mut (*ctx).ctx, &(*key).key);

    }
}

#[inline(always)]
unsafe fn hmac_sha512_update(ctx: *mut HmacSha512Ctx, data: *const u8, data_len: usize) {
    unsafe {
    __sha512_update(&mut (*ctx).ctx.sha_ctx, data, data_len);

    }
}

#[no_mangle]
/// Compute one-shot HMAC-SHA-384 using a prepared key.
pub unsafe extern "C" fn hmac_sha384(
    key: *const HmacSha384Key,
    data: *const u8,
    data_len: usize,
    out: *mut u8,
) {
    unsafe {
    let mut ctx: HmacSha384Ctx = core::mem::zeroed();
    hmac_sha384_init(&mut ctx, key);
    hmac_sha384_update(&mut ctx, data, data_len);
    hmac_sha384_final(&mut ctx, out);

    }
}
kernel::export_c_symbol_gpl!(hmac_sha384);

#[no_mangle]
/// Compute one-shot HMAC-SHA-512 using a prepared key.
pub unsafe extern "C" fn hmac_sha512(
    key: *const HmacSha512Key,
    data: *const u8,
    data_len: usize,
    out: *mut u8,
) {
    unsafe {
    let mut ctx: HmacSha512Ctx = core::mem::zeroed();
    hmac_sha512_init(&mut ctx, key);
    hmac_sha512_update(&mut ctx, data, data_len);
    hmac_sha512_final(&mut ctx, out);

    }
}
kernel::export_c_symbol_gpl!(hmac_sha512);

#[no_mangle]
/// Compute one-shot HMAC-SHA-384 directly from a raw key.
pub unsafe extern "C" fn hmac_sha384_usingrawkey(
    raw_key: *const u8,
    raw_key_len: usize,
    data: *const u8,
    data_len: usize,
    out: *mut u8,
) {
    unsafe {
    let mut ctx: HmacSha384Ctx = core::mem::zeroed();
    hmac_sha384_init_usingrawkey(&mut ctx, raw_key, raw_key_len);
    hmac_sha384_update(&mut ctx, data, data_len);
    hmac_sha384_final(&mut ctx, out);

    }
}
kernel::export_c_symbol_gpl!(hmac_sha384_usingrawkey);

#[no_mangle]
/// Compute one-shot HMAC-SHA-512 directly from a raw key.
pub unsafe extern "C" fn hmac_sha512_usingrawkey(
    raw_key: *const u8,
    raw_key_len: usize,
    data: *const u8,
    data_len: usize,
    out: *mut u8,
) {
    unsafe {
    let mut ctx: HmacSha512Ctx = core::mem::zeroed();
    hmac_sha512_init_usingrawkey(&mut ctx, raw_key, raw_key_len);
    hmac_sha512_update(&mut ctx, data, data_len);
    hmac_sha512_final(&mut ctx, out);

    }
}
kernel::export_c_symbol_gpl!(hmac_sha512_usingrawkey);

#[kunit_tests(rust_sha512)]
mod tests {
    use super::*;

    fn bytes_eq(a: &[u8], b: &[u8]) -> bool {
        if a.len() != b.len() {
            return false;
        }
        let mut i = 0usize;
        while i < a.len() {
            if a[i] != b[i] {
                return false;
            }
            i += 1;
        }
        true
    }

    #[test]
    fn sha512_empty() {
        let expected: [u8; 64] = [
            0xcf, 0x83, 0xe1, 0x35, 0x7e, 0xef, 0xb8, 0xbd, 0xf1, 0x54, 0x28, 0x50, 0xd6, 0x6d,
            0x80, 0x07, 0xd6, 0x20, 0xe4, 0x05, 0x0b, 0x57, 0x15, 0xdc, 0x83, 0xf4, 0xa9, 0x21,
            0xd3, 0x6c, 0xe9, 0xce, 0x47, 0xd0, 0xd1, 0x3c, 0x5d, 0x85, 0xf2, 0xb0, 0xff, 0x83,
            0x18, 0xd2, 0x87, 0x7e, 0xec, 0x2f, 0x63, 0xb9, 0x31, 0xbd, 0x47, 0x41, 0x7a, 0x81,
            0xa5, 0x38, 0x32, 0x7a, 0xf9, 0x27, 0xda, 0x3e,
        ];
        let mut out = [0u8; 64];
        unsafe {
            sha512(core::ptr::null(), 0, out.as_mut_ptr());
        }
        assert!(bytes_eq(&out, &expected));
    }

    #[test]
    fn sha512_abc() {
        let msg = b"abc";
        let expected: [u8; 64] = [
            0xdd, 0xaf, 0x35, 0xa1, 0x93, 0x61, 0x7a, 0xba, 0xcc, 0x41, 0x73, 0x49, 0xae, 0x20,
            0x41, 0x31, 0x12, 0xe6, 0xfa, 0x4e, 0x89, 0xa9, 0x7e, 0xa2, 0x0a, 0x9e, 0xee, 0xe6,
            0x4b, 0x55, 0xd3, 0x9a, 0x21, 0x92, 0x99, 0x2a, 0x27, 0x4f, 0xc1, 0xa8, 0x36, 0xba,
            0x3c, 0x23, 0xa3, 0xfe, 0xeb, 0xbd, 0x45, 0x4d, 0x44, 0x23, 0x64, 0x3c, 0xe8, 0x0e,
            0x2a, 0x9a, 0xc9, 0x4f, 0xa5, 0x4c, 0xa4, 0x9f,
        ];
        let mut out = [0u8; 64];
        unsafe {
            sha512(msg.as_ptr(), msg.len(), out.as_mut_ptr());
        }
        assert!(bytes_eq(&out, &expected));
    }

    #[test]
    fn sha384_abc() {
        let msg = b"abc";
        let expected: [u8; 48] = [
            0xcb, 0x00, 0x75, 0x3f, 0x45, 0xa3, 0x5e, 0x8b, 0xb5, 0xa0, 0x3d, 0x69, 0x9a, 0xc6,
            0x50, 0x07, 0x27, 0x2c, 0x32, 0xab, 0x0e, 0xde, 0xd1, 0x63, 0x1a, 0x8b, 0x60, 0x5a,
            0x43, 0xff, 0x5b, 0xed, 0x80, 0x86, 0x07, 0x2b, 0xa1, 0xe7, 0xcc, 0x23, 0x58, 0xba,
            0xec, 0xa1, 0x34, 0xc8, 0x25, 0xa7,
        ];
        let mut out = [0u8; 48];
        unsafe {
            sha384(msg.as_ptr(), msg.len(), out.as_mut_ptr());
        }
        assert!(bytes_eq(&out, &expected));
    }

    #[test]
    fn sha512_long_vector_incremental() {
        // NIST vector: "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
        let msg = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        let expected: [u8; 64] = [
            0x20, 0x4a, 0x8f, 0xc6, 0xdd, 0xa8, 0x2f, 0x0a, 0x0c, 0xed, 0x7b, 0xeb, 0x8e, 0x08,
            0xa4, 0x16, 0x57, 0xc1, 0x6e, 0xf4, 0x68, 0xb2, 0x28, 0xa8, 0x27, 0x9b, 0xe3, 0x31,
            0xa7, 0x03, 0xc3, 0x35, 0x96, 0xfd, 0x15, 0xc1, 0x3b, 0x1b, 0x07, 0xf9, 0xaa, 0x1d,
            0x3b, 0xea, 0x57, 0x78, 0x9c, 0xa0, 0x31, 0xad, 0x85, 0xc7, 0xa7, 0x1d, 0xd7, 0x03,
            0x54, 0xec, 0x63, 0x12, 0x38, 0xca, 0x34, 0x45,
        ];

        let mut one_shot = [0u8; 64];
        unsafe {
            sha512(msg.as_ptr(), msg.len(), one_shot.as_mut_ptr());
        }
        assert!(bytes_eq(&one_shot, &expected));

        let mut ctx: Sha512Ctx = unsafe { core::mem::zeroed() };
        let mut incremental = [0u8; 64];
        unsafe {
            sha512_init(&mut ctx);
            sha512_update(&mut ctx, msg.as_ptr(), 1);
            sha512_update(&mut ctx, msg.as_ptr().add(1), 7);
            sha512_update(&mut ctx, msg.as_ptr().add(8), 23);
            sha512_update(&mut ctx, msg.as_ptr().add(31), msg.len() - 31);
            sha512_final(&mut ctx, incremental.as_mut_ptr());
        }
        assert!(bytes_eq(&incremental, &expected));
    }

    #[test]
    fn hmac_sha512_rfc4231_case1() {
        let key = [0x0bu8; 20];
        let data = b"Hi There";
        let expected: [u8; 64] = [
            0x87, 0xaa, 0x7c, 0xde, 0xa5, 0xef, 0x61, 0x9d, 0x4f, 0xf0, 0xb4, 0x24, 0x1a, 0x1d,
            0x6c, 0xb0, 0x23, 0x79, 0xf4, 0xe2, 0xce, 0x4e, 0xc2, 0x78, 0x7a, 0xd0, 0xb3, 0x05,
            0x45, 0xe1, 0x7c, 0xde, 0xda, 0xa8, 0x33, 0xb7, 0xd6, 0xb8, 0xa7, 0x02, 0x03, 0x8b,
            0x27, 0x4e, 0xae, 0xa3, 0xf4, 0xe4, 0xbe, 0x9d, 0x91, 0x4e, 0xeb, 0x61, 0xf1, 0x70,
            0x2e, 0x69, 0x6c, 0x20, 0x3a, 0x12, 0x68, 0x54,
        ];
        let mut out = [0u8; 64];
        unsafe {
            hmac_sha512_usingrawkey(key.as_ptr(), key.len(), data.as_ptr(), data.len(), out.as_mut_ptr());
        }
        assert!(bytes_eq(&out, &expected));
    }

    #[test]
    fn hmac_sha384_rfc4231_case1() {
        let key = [0x0bu8; 20];
        let data = b"Hi There";
        let expected: [u8; 48] = [
            0xaf, 0xd0, 0x39, 0x44, 0xd8, 0x48, 0x95, 0x62, 0x6b, 0x08, 0x25, 0xf4, 0xab, 0x46,
            0x90, 0x7f, 0x15, 0xf9, 0xda, 0xdb, 0xe4, 0x10, 0x1e, 0xc6, 0x82, 0xaa, 0x03, 0x4c,
            0x7c, 0xeb, 0xc5, 0x9c, 0xfa, 0xea, 0x9e, 0xa9, 0x07, 0x6e, 0xde, 0x7f, 0x4a, 0xf1,
            0x52, 0xe8, 0xb2, 0xfa, 0x9c, 0xb6,
        ];
        let mut out = [0u8; 48];
        unsafe {
            hmac_sha384_usingrawkey(key.as_ptr(), key.len(), data.as_ptr(), data.len(), out.as_mut_ptr());
        }
        assert!(bytes_eq(&out, &expected));
    }

    #[test]
    fn hmac_sha512_prepared_key_incremental() {
        let key_bytes = [0x0bu8; 20];
        let data = b"Hi There";
        let mut key: HmacSha512Key = unsafe { core::mem::zeroed() };
        let mut ctx: HmacSha512Ctx = unsafe { core::mem::zeroed() };
        let mut out = [0u8; 64];
        let mut expected = [0u8; 64];

        unsafe {
            hmac_sha512_usingrawkey(
                key_bytes.as_ptr(),
                key_bytes.len(),
                data.as_ptr(),
                data.len(),
                expected.as_mut_ptr(),
            );
            hmac_sha512_preparekey(&mut key, key_bytes.as_ptr(), key_bytes.len());
            hmac_sha512_init(&mut ctx, &key);
            hmac_sha512_update(&mut ctx, data.as_ptr(), 2);
            hmac_sha512_update(&mut ctx, data.as_ptr().add(2), data.len() - 2);
            hmac_sha512_final(&mut ctx, out.as_mut_ptr());
            memzero_explicit(
                &mut key as *mut HmacSha512Key as *mut u8,
                core::mem::size_of::<HmacSha512Key>(),
            );
        }
        assert!(bytes_eq(&out, &expected));
    }
    #[test]
    fn sha512_multi_block_incremental() {
        let msg = b"abcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefg";
        let expected: [u8; 64] = [
            0x1e, 0x90, 0x62, 0xec, 0x7a, 0xf3, 0x8b, 0xa5, 0xb2, 0x98, 0x32, 0x5b,
            0x00, 0xea, 0xa6, 0x6f, 0xda, 0x00, 0x16, 0xe3, 0x2d, 0x53, 0xd6, 0x99,
            0xa2, 0x12, 0xac, 0x4d, 0x91, 0x59, 0x3c, 0x7a, 0xc3, 0x5f, 0x75, 0xb0,
            0xf4, 0x32, 0x38, 0x0d, 0x4f, 0x6c, 0xe8, 0xab, 0x47, 0xb7, 0xd1, 0xb4,
            0xcc, 0xc4, 0x53, 0xec, 0xa2, 0xe9, 0x44, 0xb2, 0x35, 0xc6, 0x0a, 0x04,
            0x57, 0x2b, 0x21, 0x81,
        ];
        let mut one_shot = [0u8; 64];
        unsafe {
            sha512(msg.as_ptr(), msg.len(), one_shot.as_mut_ptr());
        }
        assert!(bytes_eq(&one_shot, &expected));

        let mut ctx: Sha512Ctx = unsafe { core::mem::zeroed() };
        let mut incremental = [0u8; 64];
        unsafe {
            sha512_init(&mut ctx);
            sha512_update(&mut ctx, msg.as_ptr(), 127);
            sha512_update(&mut ctx, msg.as_ptr().add(127), 1);
            sha512_update(&mut ctx, msg.as_ptr().add(128), 63);
            sha512_update(&mut ctx, msg.as_ptr().add(191), msg.len() - 191);
            sha512_final(&mut ctx, incremental.as_mut_ptr());
        }
        assert!(bytes_eq(&incremental, &expected));
    }

    #[test]
    fn hmac_sha512_long_key_and_data() {
        let msg = b"abcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefg";
        let mut key = [0u8; 200];
        let mut i = 0usize;
        while i < key.len() {
            key[i] = i as u8;
            i += 1;
        }
        let expected: [u8; 64] = [
            0xc0, 0xf3, 0xff, 0x7d, 0xe8, 0xcf, 0x03, 0xa8, 0x17, 0xfc, 0xe4, 0x65,
            0xf9, 0x55, 0x68, 0x45, 0x02, 0x70, 0x28, 0x3b, 0xbc, 0x08, 0xbb, 0x05,
            0x27, 0xe1, 0xeb, 0x0c, 0x09, 0xa2, 0x5e, 0xbf, 0x79, 0x56, 0x8d, 0x6e,
            0xd5, 0x93, 0x02, 0x84, 0x31, 0x61, 0xb9, 0x09, 0xf3, 0x90, 0xf9, 0x8a,
            0x4d, 0x24, 0x72, 0xa0, 0xad, 0xc4, 0x11, 0xd5, 0xd5, 0x5f, 0xe4, 0x9d,
            0x45, 0xb4, 0x5a, 0x8f,
        ];
        let mut out = [0u8; 64];
        unsafe {
            hmac_sha512_usingrawkey(
                key.as_ptr(),
                key.len(),
                msg.as_ptr(),
                msg.len(),
                out.as_mut_ptr(),
            );
        }
        assert!(bytes_eq(&out, &expected));
    }

    #[test]
    fn hmac_sha384_long_key_and_data() {
        let msg = b"abcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefgabcdefg";
        let mut key = [0u8; 200];
        let mut i = 0usize;
        while i < key.len() {
            key[i] = i as u8;
            i += 1;
        }
        let expected: [u8; 48] = [
            0x4e, 0x66, 0x4f, 0xd0, 0xe5, 0xe6, 0x09, 0xf7, 0x57, 0xd7, 0x17, 0x0f,
            0x32, 0xe8, 0xff, 0xda, 0x81, 0x99, 0xb3, 0xc1, 0xdd, 0x1a, 0xe7, 0x48,
            0x1f, 0xd5, 0x5b, 0x56, 0xbc, 0x73, 0xcd, 0x7b, 0x1a, 0xb4, 0xc5, 0xcc,
            0xe3, 0x4f, 0xbf, 0x02, 0xdc, 0x8e, 0x1d, 0x09, 0xd0, 0x74, 0xa3, 0x25,
        ];
        let mut out = [0u8; 48];
        unsafe {
            hmac_sha384_usingrawkey(
                key.as_ptr(),
                key.len(),
                msg.as_ptr(),
                msg.len(),
                out.as_mut_ptr(),
            );
        }
        assert!(bytes_eq(&out, &expected));
    }

}

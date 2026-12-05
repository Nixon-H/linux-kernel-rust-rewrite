// SPDX-License-Identifier: GPL-2.0-or-later
//! SHA-224, SHA-256, HMAC-SHA224, and HMAC-SHA256 library functions.
//!
//! Pure-Rust migration of `lib/crypto/sha256.c`.
//! Generic software implementation only (no arch-specific SHA-NI/NEON/ARMv8
//! acceleration). See REPORT for arch-loss documentation.

use kernel::prelude::*;

const SHA256_DIGEST_SIZE: usize = 32;
const SHA224_DIGEST_SIZE: usize = 28;
const SHA256_BLOCK_SIZE: usize = 64;

const HMAC_IPAD_VALUE: u8 = 0x36;
const HMAC_OPAD_VALUE: u8 = 0x5c;

const SHA256_H0: u32 = 0x6a09e667;
const SHA256_H1: u32 = 0xbb67ae85;
const SHA256_H2: u32 = 0x3c6ef372;
const SHA256_H3: u32 = 0xa54ff53a;
const SHA256_H4: u32 = 0x510e527f;
const SHA256_H5: u32 = 0x9b05688c;
const SHA256_H6: u32 = 0x1f83d9ab;
const SHA256_H7: u32 = 0x5be0cd19;

const SHA224_H0: u32 = 0xc1059ed8;
const SHA224_H1: u32 = 0x367cd507;
const SHA224_H2: u32 = 0x3070dd17;
const SHA224_H3: u32 = 0xf70e5939;
const SHA224_H4: u32 = 0xffc00b31;
const SHA224_H5: u32 = 0x68581511;
const SHA224_H6: u32 = 0x64f98fa7;
const SHA224_H7: u32 = 0xbefa4fa4;

#[repr(C)]
#[derive(Copy, Clone)]
/// C-layout state mirrored from the kernel header.
pub struct Sha256BlockState {
    h: [u32; 8],
}

#[repr(C)]
#[derive(Copy, Clone)]
/// C-layout state mirrored from the kernel header.
pub struct Sha256CtxInner {
    state: Sha256BlockState,
    bytecount: u64,
    buf: [u8; SHA256_BLOCK_SIZE],
}

#[repr(C)]
#[derive(Copy, Clone)]
/// C-layout state mirrored from the kernel header.
pub struct Sha256Ctx {
    ctx: Sha256CtxInner,
}

#[repr(C)]
#[derive(Copy, Clone)]
/// C-layout state mirrored from the kernel header.
pub struct Sha224Ctx {
    ctx: Sha256CtxInner,
}

#[repr(C)]
#[derive(Copy, Clone)]
/// C-layout state mirrored from the kernel header.
pub struct HmacSha256KeyInner {
    istate: Sha256BlockState,
    ostate: Sha256BlockState,
}

#[repr(C)]
#[derive(Copy, Clone)]
/// C-layout state mirrored from the kernel header.
pub struct HmacSha256Key {
    key: HmacSha256KeyInner,
}

#[repr(C)]
#[derive(Copy, Clone)]
/// C-layout state mirrored from the kernel header.
pub struct HmacSha224Key {
    key: HmacSha256KeyInner,
}

#[repr(C)]
#[derive(Copy, Clone)]
/// C-layout state mirrored from the kernel header.
pub struct HmacSha256CtxInner {
    sha_ctx: Sha256CtxInner,
    ostate: Sha256BlockState,
}

#[repr(C)]
#[derive(Copy, Clone)]
/// C-layout state mirrored from the kernel header.
pub struct HmacSha256Ctx {
    ctx: HmacSha256CtxInner,
}

#[repr(C)]
#[derive(Copy, Clone)]
/// C-layout state mirrored from the kernel header.
pub struct HmacSha224Ctx {
    ctx: HmacSha256CtxInner,
}

static SHA224_IV: Sha256BlockState = Sha256BlockState {
    h: [
        SHA224_H0, SHA224_H1, SHA224_H2, SHA224_H3, SHA224_H4, SHA224_H5, SHA224_H6, SHA224_H7,
    ],
};

static SHA256_IV: Sha256BlockState = Sha256BlockState {
    h: [
        SHA256_H0, SHA256_H1, SHA256_H2, SHA256_H3, SHA256_H4, SHA256_H5, SHA256_H6, SHA256_H7,
    ],
};

static INITIAL_SHA256_CTX: Sha256Ctx = Sha256Ctx {
    ctx: Sha256CtxInner {
        state: Sha256BlockState {
            h: [
                SHA256_H0, SHA256_H1, SHA256_H2, SHA256_H3, SHA256_H4, SHA256_H5, SHA256_H6,
                SHA256_H7,
            ],
        },
        bytecount: 0,
        buf: [0u8; SHA256_BLOCK_SIZE],
    },
};

static SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

#[inline(always)]
fn ror32(x: u32, n: u32) -> u32 {
    x.rotate_right(n)
}

#[inline(always)]
fn ch(x: u32, y: u32, z: u32) -> u32 {
    z ^ (x & (y ^ z))
}

#[inline(always)]
fn maj(x: u32, y: u32, z: u32) -> u32 {
    (x & y) | (z & (x | y))
}

#[inline(always)]
fn e0(x: u32) -> u32 {
    ror32(x, 2) ^ ror32(x, 13) ^ ror32(x, 22)
}

#[inline(always)]
fn e1(x: u32) -> u32 {
    ror32(x, 6) ^ ror32(x, 11) ^ ror32(x, 25)
}

#[inline(always)]
fn s0(x: u32) -> u32 {
    ror32(x, 7) ^ ror32(x, 18) ^ (x >> 3)
}

#[inline(always)]
fn s1(x: u32) -> u32 {
    ror32(x, 17) ^ ror32(x, 19) ^ (x >> 10)
}

#[inline(always)]
unsafe fn get_unaligned_be32(ptr: *const u8) -> u32 {
    let mut b = [0u8; 4];
    // SAFETY: caller guarantees `ptr` is valid for 4-byte read.
    unsafe {
        core::ptr::copy_nonoverlapping(ptr, b.as_mut_ptr(), 4);
    }
    u32::from_be_bytes(b)
}

#[inline(always)]
unsafe fn put_unaligned_be32(val: u32, ptr: *mut u8) {
    let b = val.to_be_bytes();
    // SAFETY: caller guarantees `ptr` is valid for 4-byte write.
    unsafe {
        core::ptr::copy_nonoverlapping(b.as_ptr(), ptr, 4);
    }
}

#[inline(always)]
unsafe fn put_unaligned_be64(val: u64, ptr: *mut u8) {
    let b = val.to_be_bytes();
    // SAFETY: caller guarantees `ptr` is valid for 8-byte write.
    unsafe {
        core::ptr::copy_nonoverlapping(b.as_ptr(), ptr, 8);
    }
}

#[inline(always)]
unsafe fn load_op(i: usize, w: &mut [u32; 64], input: *const u8) {
    // SAFETY: caller guarantees `input` points to at least (i+1)*4 readable bytes.
    let v = unsafe { get_unaligned_be32(input.add(i * 4)) };
    w[i] = v;
}

#[inline(always)]
fn blend_op(i: usize, w: &mut [u32; 64]) {
    w[i] = s1(w[i - 2])
        .wrapping_add(w[i - 7])
        .wrapping_add(s0(w[i - 15]))
        .wrapping_add(w[i - 16]);
}

#[inline(always)]
fn sha256_round(
    i: usize,
    a: u32,
    b: u32,
    c: u32,
    d: &mut u32,
    e: u32,
    f: u32,
    g: u32,
    h: &mut u32,
    w: &[u32; 64],
) {
    let t1 = (*h)
        .wrapping_add(e1(e))
        .wrapping_add(ch(e, f, g))
        .wrapping_add(SHA256_K[i])
        .wrapping_add(w[i]);
    let t2 = e0(a).wrapping_add(maj(a, b, c));
    *d = (*d).wrapping_add(t1);
    *h = t1.wrapping_add(t2);
}

unsafe fn sha256_block_generic(state: *mut Sha256BlockState, input: *const u8, w: &mut [u32; 64]) {
    let mut i: usize = 0;
    while i < 16 {
        // SAFETY: caller guarantees `input` is valid for a 64-byte block.
        unsafe {
            load_op(i + 0, w, input);
            load_op(i + 1, w, input);
            load_op(i + 2, w, input);
            load_op(i + 3, w, input);
            load_op(i + 4, w, input);
            load_op(i + 5, w, input);
            load_op(i + 6, w, input);
            load_op(i + 7, w, input);
        }
        i += 8;
    }

    i = 16;
    while i < 64 {
        blend_op(i + 0, w);
        blend_op(i + 1, w);
        blend_op(i + 2, w);
        blend_op(i + 3, w);
        blend_op(i + 4, w);
        blend_op(i + 5, w);
        blend_op(i + 6, w);
        blend_op(i + 7, w);
        i += 8;
    }

    // SAFETY: caller guarantees `state` is valid.
    let mut a = unsafe { (*state).h[0] };
    let mut b = unsafe { (*state).h[1] };
    let mut c = unsafe { (*state).h[2] };
    let mut d = unsafe { (*state).h[3] };
    let mut e = unsafe { (*state).h[4] };
    let mut f = unsafe { (*state).h[5] };
    let mut g = unsafe { (*state).h[6] };
    let mut h = unsafe { (*state).h[7] };

    i = 0;
    while i < 64 {
        sha256_round(i + 0, a, b, c, &mut d, e, f, g, &mut h, w);
        sha256_round(i + 1, h, a, b, &mut c, d, e, f, &mut g, w);
        sha256_round(i + 2, g, h, a, &mut b, c, d, e, &mut f, w);
        sha256_round(i + 3, f, g, h, &mut a, b, c, d, &mut e, w);
        sha256_round(i + 4, e, f, g, &mut h, a, b, c, &mut d, w);
        sha256_round(i + 5, d, e, f, &mut g, h, a, b, &mut c, w);
        sha256_round(i + 6, c, d, e, &mut f, g, h, a, &mut b, w);
        sha256_round(i + 7, b, c, d, &mut e, f, g, h, &mut a, w);
        i += 8;
    }

    // SAFETY: caller guarantees `state` is valid.
    unsafe {
        (*state).h[0] = (*state).h[0].wrapping_add(a);
        (*state).h[1] = (*state).h[1].wrapping_add(b);
        (*state).h[2] = (*state).h[2].wrapping_add(c);
        (*state).h[3] = (*state).h[3].wrapping_add(d);
        (*state).h[4] = (*state).h[4].wrapping_add(e);
        (*state).h[5] = (*state).h[5].wrapping_add(f);
        (*state).h[6] = (*state).h[6].wrapping_add(g);
        (*state).h[7] = (*state).h[7].wrapping_add(h);
    }
}

fn memzero_explicit_u32(buf: &mut [u32; 64]) {
    let mut i = 0usize;
    while i < buf.len() {
        // SAFETY: `i` is in bounds.
        unsafe {
            core::ptr::write_volatile(&mut buf[i] as *mut u32, 0u32);
        }
        i += 1;
    }
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}

unsafe fn memzero_explicit_bytes(ptr: *mut u8, len: usize) {
    let mut i = 0usize;
    while i < len {
        // SAFETY: caller guarantees `ptr.add(i)` is valid for write.
        unsafe {
            core::ptr::write_volatile(ptr.add(i), 0u8);
        }
        i += 1;
    }
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}

unsafe fn sha256_blocks(state: *mut Sha256BlockState, mut data: *const u8, mut nblocks: usize) {
    if nblocks == 0 {
        return;
    }
    let mut w = [0u32; 64];
    loop {
        // SAFETY: caller guarantees `state` and `data` are valid for one block.
        unsafe {
            sha256_block_generic(state, data, &mut w);
        }
        // SAFETY: caller guarantees `data` points into a buffer large enough for remaining blocks.
        data = unsafe { data.add(SHA256_BLOCK_SIZE) };
        nblocks -= 1;
        if nblocks == 0 {
            break;
        }
    }
    memzero_explicit_u32(&mut w);
}

unsafe fn __sha256_init_internal(
    ctx: *mut Sha256CtxInner,
    iv: *const Sha256BlockState,
    initial_bytecount: u64,
) {
    // SAFETY: caller guarantees pointers are valid.
    unsafe {
        (*ctx).state = *iv;
        (*ctx).bytecount = initial_bytecount;
    }
}

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha2.h`.
pub unsafe extern "C" fn sha224_init(ctx: *mut Sha224Ctx) {
    // SAFETY: caller guarantees `ctx` is valid.
    unsafe {
        __sha256_init_internal(
            &mut (*ctx).ctx as *mut Sha256CtxInner,
            &SHA224_IV as *const Sha256BlockState,
            0,
        );
    }
}
kernel::export_c_symbol_gpl!(sha224_init);

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha2.h`.
pub unsafe extern "C" fn sha256_init(ctx: *mut Sha256Ctx) {
    // SAFETY: caller guarantees `ctx` is valid.
    unsafe {
        __sha256_init_internal(
            &mut (*ctx).ctx as *mut Sha256CtxInner,
            &SHA256_IV as *const Sha256BlockState,
            0,
        );
    }
}
kernel::export_c_symbol_gpl!(sha256_init);

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha2.h`.
pub unsafe extern "C" fn __sha256_update(ctx: *mut Sha256CtxInner, data: *const u8, len: usize) {
    // SAFETY: caller guarantees `ctx` is valid; `data` is valid for `len` bytes when `len > 0`.
    unsafe {
        let mut partial = ((*ctx).bytecount % (SHA256_BLOCK_SIZE as u64)) as usize;
        (*ctx).bytecount = (*ctx).bytecount.wrapping_add(len as u64);

        let mut data_ptr = data;
        let mut remaining = len;

        if partial + remaining >= SHA256_BLOCK_SIZE {
            if partial != 0 {
                let l = SHA256_BLOCK_SIZE - partial;
                core::ptr::copy_nonoverlapping(
                    data_ptr,
                    (*ctx).buf.as_mut_ptr().add(partial),
                    l,
                );
                data_ptr = data_ptr.add(l);
                remaining -= l;
                sha256_blocks(&mut (*ctx).state as *mut Sha256BlockState, (*ctx).buf.as_ptr(), 1);
            }

            let nblocks = remaining / SHA256_BLOCK_SIZE;
            remaining %= SHA256_BLOCK_SIZE;

            if nblocks != 0 {
                sha256_blocks(&mut (*ctx).state as *mut Sha256BlockState, data_ptr, nblocks);
                data_ptr = data_ptr.add(nblocks * SHA256_BLOCK_SIZE);
            }
            partial = 0;
        }

        if remaining != 0 {
            core::ptr::copy_nonoverlapping(
                data_ptr,
                (*ctx).buf.as_mut_ptr().add(partial),
                remaining,
            );
        }
    }
}
kernel::export_c_symbol!(__sha256_update);

unsafe fn __sha256_final_internal(ctx: *mut Sha256CtxInner, out: *mut u8, digest_size: usize) {
    // SAFETY: caller guarantees `ctx` and `out` are valid.
    unsafe {
        let bitcount: u64 = (*ctx).bytecount << 3;
        let mut partial = ((*ctx).bytecount % (SHA256_BLOCK_SIZE as u64)) as usize;

        (*ctx).buf[partial] = 0x80;
        partial += 1;

        if partial > SHA256_BLOCK_SIZE - 8 {
            let p = (*ctx).buf.as_mut_ptr().add(partial);
            core::ptr::write_bytes(p, 0, SHA256_BLOCK_SIZE - partial);
            sha256_blocks(&mut (*ctx).state as *mut Sha256BlockState, (*ctx).buf.as_ptr(), 1);
            partial = 0;
        }

        let p = (*ctx).buf.as_mut_ptr().add(partial);
        core::ptr::write_bytes(p, 0, SHA256_BLOCK_SIZE - 8 - partial);
        put_unaligned_be64(bitcount, (*ctx).buf.as_mut_ptr().add(SHA256_BLOCK_SIZE - 8));
        sha256_blocks(&mut (*ctx).state as *mut Sha256BlockState, (*ctx).buf.as_ptr(), 1);

        let mut i: usize = 0;
        while i < digest_size {
            put_unaligned_be32((*ctx).state.h[i / 4], out.add(i));
            i += 4;
        }
    }
}

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha2.h`.
pub unsafe extern "C" fn sha224_final(ctx: *mut Sha224Ctx, out: *mut u8) {
    // SAFETY: caller guarantees `ctx` and `out` are valid.
    unsafe {
        __sha256_final_internal(&mut (*ctx).ctx as *mut Sha256CtxInner, out, SHA224_DIGEST_SIZE);
        memzero_explicit_bytes(ctx as *mut u8, core::mem::size_of::<Sha224Ctx>());
    }
}
kernel::export_c_symbol!(sha224_final);

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha2.h`.
pub unsafe extern "C" fn sha256_final(ctx: *mut Sha256Ctx, out: *mut u8) {
    // SAFETY: caller guarantees `ctx` and `out` are valid.
    unsafe {
        __sha256_final_internal(&mut (*ctx).ctx as *mut Sha256CtxInner, out, SHA256_DIGEST_SIZE);
        memzero_explicit_bytes(ctx as *mut u8, core::mem::size_of::<Sha256Ctx>());
    }
}
kernel::export_c_symbol!(sha256_final);

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha2.h`.
pub unsafe extern "C" fn sha224(data: *const u8, len: usize, out: *mut u8) {
    let mut ctx = Sha224Ctx {
        ctx: Sha256CtxInner {
            state: Sha256BlockState { h: [0u32; 8] },
            bytecount: 0,
            buf: [0u8; SHA256_BLOCK_SIZE],
        },
    };
    // SAFETY: `ctx` is a valid local; caller guarantees `data`/`out` validity.
    unsafe {
        sha224_init(&mut ctx as *mut Sha224Ctx);
        __sha256_update(&mut ctx.ctx as *mut Sha256CtxInner, data, len);
        sha224_final(&mut ctx as *mut Sha224Ctx, out);
    }
}
kernel::export_c_symbol!(sha224);

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha2.h`.
pub unsafe extern "C" fn sha256(data: *const u8, len: usize, out: *mut u8) {
    let mut ctx = Sha256Ctx {
        ctx: Sha256CtxInner {
            state: Sha256BlockState { h: [0u32; 8] },
            bytecount: 0,
            buf: [0u8; SHA256_BLOCK_SIZE],
        },
    };
    // SAFETY: `ctx` is a valid local; caller guarantees `data`/`out` validity.
    unsafe {
        sha256_init(&mut ctx as *mut Sha256Ctx);
        __sha256_update(&mut ctx.ctx as *mut Sha256CtxInner, data, len);
        sha256_final(&mut ctx as *mut Sha256Ctx, out);
    }
}
kernel::export_c_symbol!(sha256);

unsafe fn sha256_finup_2x_sequential(
    ctx: *const Sha256CtxInner,
    data1: *const u8,
    data2: *const u8,
    len: usize,
    out1: *mut u8,
    out2: *mut u8,
) {
    // SAFETY: caller guarantees all pointers are valid for the required lengths.
    unsafe {
        let mut mut_ctx: Sha256CtxInner = *ctx;
        __sha256_update(&mut mut_ctx as *mut Sha256CtxInner, data1, len);
        __sha256_final_internal(&mut mut_ctx as *mut Sha256CtxInner, out1, SHA256_DIGEST_SIZE);

        let mut mut_ctx2: Sha256CtxInner = *ctx;
        __sha256_update(&mut mut_ctx2 as *mut Sha256CtxInner, data2, len);
        __sha256_final_internal(&mut mut_ctx2 as *mut Sha256CtxInner, out2, SHA256_DIGEST_SIZE);
    }
}

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha2.h`.
pub unsafe extern "C" fn sha256_finup_2x(
    ctx: *const Sha256Ctx,
    data1: *const u8,
    data2: *const u8,
    len: usize,
    out1: *mut u8,
    out2: *mut u8,
) {
    // SAFETY: caller guarantees pointers are valid; NULL ctx is handled as in C.
    unsafe {
        let actual_ctx: *const Sha256Ctx = if ctx.is_null() {
            &INITIAL_SHA256_CTX as *const Sha256Ctx
        } else {
            ctx
        };
        // Generic-only: no arch-specific sha256_finup_2x_arch path.
        sha256_finup_2x_sequential(
            &(*actual_ctx).ctx as *const Sha256CtxInner,
            data1,
            data2,
            len,
            out1,
            out2,
        );
    }
}
kernel::export_c_symbol_gpl!(sha256_finup_2x);

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha2.h`.
pub unsafe extern "C" fn sha256_finup_2x_is_optimized() -> bool {
    // Generic-only: no arch-specific optimized 2x path.
    false
}
kernel::export_c_symbol_gpl!(sha256_finup_2x_is_optimized);

unsafe fn __hmac_sha256_preparekey(
    istate: *mut Sha256BlockState,
    ostate: *mut Sha256BlockState,
    raw_key: *const u8,
    raw_key_len: usize,
    iv: *const Sha256BlockState,
) {
    let mut derived_key = [0u8; SHA256_BLOCK_SIZE];

    // SAFETY: caller guarantees pointers are valid for the required lengths.
    unsafe {
        if raw_key_len > SHA256_BLOCK_SIZE {
            if iv == (&SHA224_IV as *const Sha256BlockState) {
                sha224(raw_key, raw_key_len, derived_key.as_mut_ptr());
            } else {
                sha256(raw_key, raw_key_len, derived_key.as_mut_ptr());
            }
        } else {
            if raw_key_len != 0 {
                core::ptr::copy_nonoverlapping(raw_key, derived_key.as_mut_ptr(), raw_key_len);
            }
            // Remaining bytes are already zero-initialized.
        }

        let mut i: usize = 0;
        while i < SHA256_BLOCK_SIZE {
            derived_key[i] ^= HMAC_IPAD_VALUE;
            i += 1;
        }
        *istate = *iv;
        sha256_blocks(istate, derived_key.as_ptr(), 1);

        i = 0;
        while i < SHA256_BLOCK_SIZE {
            derived_key[i] ^= HMAC_OPAD_VALUE ^ HMAC_IPAD_VALUE;
            i += 1;
        }
        *ostate = *iv;
        sha256_blocks(ostate, derived_key.as_ptr(), 1);

        memzero_explicit_bytes(derived_key.as_mut_ptr(), SHA256_BLOCK_SIZE);
    }
}

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha2.h`.
pub unsafe extern "C" fn hmac_sha224_preparekey(
    key: *mut HmacSha224Key,
    raw_key: *const u8,
    raw_key_len: usize,
) {
    // SAFETY: caller guarantees pointers are valid.
    unsafe {
        __hmac_sha256_preparekey(
            &mut (*key).key.istate as *mut Sha256BlockState,
            &mut (*key).key.ostate as *mut Sha256BlockState,
            raw_key,
            raw_key_len,
            &SHA224_IV as *const Sha256BlockState,
        );
    }
}
kernel::export_c_symbol_gpl!(hmac_sha224_preparekey);

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha2.h`.
pub unsafe extern "C" fn hmac_sha256_preparekey(
    key: *mut HmacSha256Key,
    raw_key: *const u8,
    raw_key_len: usize,
) {
    // SAFETY: caller guarantees pointers are valid.
    unsafe {
        __hmac_sha256_preparekey(
            &mut (*key).key.istate as *mut Sha256BlockState,
            &mut (*key).key.ostate as *mut Sha256BlockState,
            raw_key,
            raw_key_len,
            &SHA256_IV as *const Sha256BlockState,
        );
    }
}
kernel::export_c_symbol_gpl!(hmac_sha256_preparekey);

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha2.h`.
pub unsafe extern "C" fn __hmac_sha256_init(
    ctx: *mut HmacSha256CtxInner,
    key: *const HmacSha256KeyInner,
) {
    // SAFETY: caller guarantees pointers are valid.
    unsafe {
        __sha256_init_internal(
            &mut (*ctx).sha_ctx as *mut Sha256CtxInner,
            &(*key).istate as *const Sha256BlockState,
            SHA256_BLOCK_SIZE as u64,
        );
        (*ctx).ostate = (*key).ostate;
    }
}
kernel::export_c_symbol_gpl!(__hmac_sha256_init);

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha2.h`.
pub unsafe extern "C" fn hmac_sha224_init_usingrawkey(
    ctx: *mut HmacSha224Ctx,
    raw_key: *const u8,
    raw_key_len: usize,
) {
    // SAFETY: caller guarantees pointers are valid.
    unsafe {
        __hmac_sha256_preparekey(
            &mut (*ctx).ctx.sha_ctx.state as *mut Sha256BlockState,
            &mut (*ctx).ctx.ostate as *mut Sha256BlockState,
            raw_key,
            raw_key_len,
            &SHA224_IV as *const Sha256BlockState,
        );
        (*ctx).ctx.sha_ctx.bytecount = SHA256_BLOCK_SIZE as u64;
    }
}
kernel::export_c_symbol_gpl!(hmac_sha224_init_usingrawkey);

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha2.h`.
pub unsafe extern "C" fn hmac_sha256_init_usingrawkey(
    ctx: *mut HmacSha256Ctx,
    raw_key: *const u8,
    raw_key_len: usize,
) {
    // SAFETY: caller guarantees pointers are valid.
    unsafe {
        __hmac_sha256_preparekey(
            &mut (*ctx).ctx.sha_ctx.state as *mut Sha256BlockState,
            &mut (*ctx).ctx.ostate as *mut Sha256BlockState,
            raw_key,
            raw_key_len,
            &SHA256_IV as *const Sha256BlockState,
        );
        (*ctx).ctx.sha_ctx.bytecount = SHA256_BLOCK_SIZE as u64;
    }
}
kernel::export_c_symbol_gpl!(hmac_sha256_init_usingrawkey);

unsafe fn __hmac_sha256_final_internal(
    ctx: *mut HmacSha256CtxInner,
    out: *mut u8,
    digest_size: usize,
) {
    // SAFETY: caller guarantees pointers are valid.
    unsafe {
        // Generate the padded input for the outer hash in ctx->sha_ctx.buf.
        __sha256_final_internal(
            &mut (*ctx).sha_ctx as *mut Sha256CtxInner,
            (*ctx).sha_ctx.buf.as_mut_ptr(),
            digest_size,
        );
        core::ptr::write_bytes(
            (*ctx).sha_ctx.buf.as_mut_ptr().add(digest_size),
            0,
            SHA256_BLOCK_SIZE - digest_size,
        );
        (*ctx).sha_ctx.buf[digest_size] = 0x80;
        let outer_len_bits: u32 = (8usize * (SHA256_BLOCK_SIZE + digest_size)) as u32;
        put_unaligned_be32(
            outer_len_bits,
            (*ctx).sha_ctx.buf.as_mut_ptr().add(SHA256_BLOCK_SIZE - 4),
        );

        // Compute the outer hash, which gives the HMAC value.
        sha256_blocks(
            &mut (*ctx).ostate as *mut Sha256BlockState,
            (*ctx).sha_ctx.buf.as_ptr(),
            1,
        );

        let mut i: usize = 0;
        while i < digest_size {
            put_unaligned_be32((*ctx).ostate.h[i / 4], out.add(i));
            i += 4;
        }

        memzero_explicit_bytes(ctx as *mut u8, core::mem::size_of::<HmacSha256CtxInner>());
    }
}

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha2.h`.
pub unsafe extern "C" fn hmac_sha224_final(ctx: *mut HmacSha224Ctx, out: *mut u8) {
    // SAFETY: caller guarantees pointers are valid.
    unsafe {
        __hmac_sha256_final_internal(&mut (*ctx).ctx as *mut HmacSha256CtxInner, out, SHA224_DIGEST_SIZE);
    }
}
kernel::export_c_symbol_gpl!(hmac_sha224_final);

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha2.h`.
pub unsafe extern "C" fn hmac_sha256_final(ctx: *mut HmacSha256Ctx, out: *mut u8) {
    // SAFETY: caller guarantees pointers are valid.
    unsafe {
        __hmac_sha256_final_internal(&mut (*ctx).ctx as *mut HmacSha256CtxInner, out, SHA256_DIGEST_SIZE);
    }
}
kernel::export_c_symbol_gpl!(hmac_sha256_final);

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha2.h`.
pub unsafe extern "C" fn hmac_sha224(
    key: *const HmacSha224Key,
    data: *const u8,
    data_len: usize,
    out: *mut u8,
) {
    let mut ctx = HmacSha224Ctx {
        ctx: HmacSha256CtxInner {
            sha_ctx: Sha256CtxInner {
                state: Sha256BlockState { h: [0u32; 8] },
                bytecount: 0,
                buf: [0u8; SHA256_BLOCK_SIZE],
            },
            ostate: Sha256BlockState { h: [0u32; 8] },
        },
    };
    // SAFETY: caller guarantees pointers are valid.
    unsafe {
        __hmac_sha256_init(
            &mut ctx.ctx as *mut HmacSha256CtxInner,
            &(*key).key as *const HmacSha256KeyInner,
        );
        __sha256_update(&mut ctx.ctx.sha_ctx as *mut Sha256CtxInner, data, data_len);
        hmac_sha224_final(&mut ctx as *mut HmacSha224Ctx, out);
    }
}
kernel::export_c_symbol_gpl!(hmac_sha224);

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha2.h`.
pub unsafe extern "C" fn hmac_sha256(
    key: *const HmacSha256Key,
    data: *const u8,
    data_len: usize,
    out: *mut u8,
) {
    let mut ctx = HmacSha256Ctx {
        ctx: HmacSha256CtxInner {
            sha_ctx: Sha256CtxInner {
                state: Sha256BlockState { h: [0u32; 8] },
                bytecount: 0,
                buf: [0u8; SHA256_BLOCK_SIZE],
            },
            ostate: Sha256BlockState { h: [0u32; 8] },
        },
    };
    // SAFETY: caller guarantees pointers are valid.
    unsafe {
        __hmac_sha256_init(
            &mut ctx.ctx as *mut HmacSha256CtxInner,
            &(*key).key as *const HmacSha256KeyInner,
        );
        __sha256_update(&mut ctx.ctx.sha_ctx as *mut Sha256CtxInner, data, data_len);
        hmac_sha256_final(&mut ctx as *mut HmacSha256Ctx, out);
    }
}
kernel::export_c_symbol_gpl!(hmac_sha256);

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha2.h`.
pub unsafe extern "C" fn hmac_sha224_usingrawkey(
    raw_key: *const u8,
    raw_key_len: usize,
    data: *const u8,
    data_len: usize,
    out: *mut u8,
) {
    let mut ctx = HmacSha224Ctx {
        ctx: HmacSha256CtxInner {
            sha_ctx: Sha256CtxInner {
                state: Sha256BlockState { h: [0u32; 8] },
                bytecount: 0,
                buf: [0u8; SHA256_BLOCK_SIZE],
            },
            ostate: Sha256BlockState { h: [0u32; 8] },
        },
    };
    // SAFETY: caller guarantees pointers are valid.
    unsafe {
        hmac_sha224_init_usingrawkey(&mut ctx as *mut HmacSha224Ctx, raw_key, raw_key_len);
        __sha256_update(&mut ctx.ctx.sha_ctx as *mut Sha256CtxInner, data, data_len);
        hmac_sha224_final(&mut ctx as *mut HmacSha224Ctx, out);
    }
}
kernel::export_c_symbol_gpl!(hmac_sha224_usingrawkey);

#[no_mangle]
/// # Safety
///
/// Caller must uphold the pointer and length contract of the
/// corresponding declaration in `include/crypto/sha2.h`.
pub unsafe extern "C" fn hmac_sha256_usingrawkey(
    raw_key: *const u8,
    raw_key_len: usize,
    data: *const u8,
    data_len: usize,
    out: *mut u8,
) {
    let mut ctx = HmacSha256Ctx {
        ctx: HmacSha256CtxInner {
            sha_ctx: Sha256CtxInner {
                state: Sha256BlockState { h: [0u32; 8] },
                bytecount: 0,
                buf: [0u8; SHA256_BLOCK_SIZE],
            },
            ostate: Sha256BlockState { h: [0u32; 8] },
        },
    };
    // SAFETY: caller guarantees pointers are valid.
    unsafe {
        hmac_sha256_init_usingrawkey(&mut ctx as *mut HmacSha256Ctx, raw_key, raw_key_len);
        __sha256_update(&mut ctx.ctx.sha_ctx as *mut Sha256CtxInner, data, data_len);
        hmac_sha256_final(&mut ctx as *mut HmacSha256Ctx, out);
    }
}
kernel::export_c_symbol_gpl!(hmac_sha256_usingrawkey);




#[kunit_tests(sha256_rust)]
mod tests {
    use super::*;

    fn bytes_eq(actual: &[u8], expected: &[u8]) {
        assert_eq!(actual.len(), expected.len());
        let mut i = 0usize;
        while i < actual.len() {
            assert_eq!(actual[i], expected[i]);
            i += 1;
        }
    }

    #[test]
    fn sha256_empty() {
        let mut out = [0u8; SHA256_DIGEST_SIZE];
        // SAFETY: pointers are valid for the call.
        unsafe {
            sha256(core::ptr::null(), 0, out.as_mut_ptr());
        }
        let expected: [u8; SHA256_DIGEST_SIZE] = [
            0xe3, 0xb0, 0xc4, 0x42, 0x98, 0xfc, 0x1c, 0x14,
            0x9a, 0xfb, 0xf4, 0xc8, 0x99, 0x6f, 0xb9, 0x24,
            0x27, 0xae, 0x41, 0xe4, 0x64, 0x9b, 0x93, 0x4c,
            0xa4, 0x95, 0x99, 0x1b, 0x78, 0x52, 0xb8, 0x55,
        ];
        bytes_eq(&out, &expected);
    }

    #[test]
    fn sha256_abc() {
        let msg = b"abc";
        let mut out = [0u8; SHA256_DIGEST_SIZE];
        // SAFETY: pointers are valid for the call.
        unsafe {
            sha256(msg.as_ptr(), msg.len(), out.as_mut_ptr());
        }
        let expected: [u8; SHA256_DIGEST_SIZE] = [
            0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea,
            0x41, 0x41, 0x40, 0xde, 0x5d, 0xae, 0x22, 0x23,
            0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c,
            0xb4, 0x10, 0xff, 0x61, 0xf2, 0x00, 0x15, 0xad,
        ];
        bytes_eq(&out, &expected);
    }

    #[test]
    fn sha256_long_nist() {
        let msg = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        let mut out = [0u8; SHA256_DIGEST_SIZE];
        // SAFETY: pointers are valid for the call.
        unsafe {
            sha256(msg.as_ptr(), msg.len(), out.as_mut_ptr());
        }
        let expected: [u8; SHA256_DIGEST_SIZE] = [
            0x24, 0x8d, 0x6a, 0x61, 0xd2, 0x06, 0x38, 0xb8,
            0xe5, 0xc0, 0x26, 0x93, 0x0c, 0x3e, 0x60, 0x39,
            0xa3, 0x3c, 0xe4, 0x59, 0x64, 0xff, 0x21, 0x67,
            0xf6, 0xec, 0xed, 0xd4, 0x19, 0xdb, 0x06, 0xc1,
        ];
        bytes_eq(&out, &expected);
    }

    #[test]
    fn sha224_empty() {
        let mut out = [0u8; SHA224_DIGEST_SIZE];
        // SAFETY: pointers are valid for the call.
        unsafe {
            sha224(core::ptr::null(), 0, out.as_mut_ptr());
        }
        let expected: [u8; SHA224_DIGEST_SIZE] = [
            0xd1, 0x4a, 0x02, 0x8c, 0x2a, 0x3a, 0x2b, 0xc9,
            0x47, 0x61, 0x02, 0xbb, 0x28, 0x82, 0x34, 0xc4,
            0x15, 0xa2, 0xb0, 0x1f, 0x82, 0x8e, 0xa6, 0x2a,
            0xc5, 0xb3, 0xe4, 0x2f,
        ];
        bytes_eq(&out, &expected);
    }

    #[test]
    fn sha224_abc() {
        let msg = b"abc";
        let mut out = [0u8; SHA224_DIGEST_SIZE];
        // SAFETY: pointers are valid for the call.
        unsafe {
            sha224(msg.as_ptr(), msg.len(), out.as_mut_ptr());
        }
        let expected: [u8; SHA224_DIGEST_SIZE] = [
            0x23, 0x09, 0x7d, 0x22, 0x34, 0x05, 0xd8, 0x22,
            0x86, 0x42, 0xa4, 0x77, 0xbd, 0xa2, 0x55, 0xb3,
            0x2a, 0xad, 0xbc, 0xe4, 0xbd, 0xa0, 0xb3, 0xf7,
            0xe3, 0x6c, 0x9d, 0xa7,
        ];
        bytes_eq(&out, &expected);
    }

    #[test]
    fn sha256_incremental_equals_oneshot() {
        let msg = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        let mut oneshot = [0u8; SHA256_DIGEST_SIZE];
        let mut incremental = [0u8; SHA256_DIGEST_SIZE];
        let mut ctx = Sha256Ctx {
            ctx: Sha256CtxInner {
                state: Sha256BlockState { h: [0u32; 8] },
                bytecount: 0,
                buf: [0u8; SHA256_BLOCK_SIZE],
            },
        };
        // SAFETY: pointers are valid for the calls.
        unsafe {
            sha256(msg.as_ptr(), msg.len(), oneshot.as_mut_ptr());
            sha256_init(&mut ctx as *mut Sha256Ctx);
            __sha256_update(&mut ctx.ctx as *mut Sha256CtxInner, msg.as_ptr(), 3);
            __sha256_update(&mut ctx.ctx as *mut Sha256CtxInner, msg.as_ptr().add(3), 29);
            __sha256_update(&mut ctx.ctx as *mut Sha256CtxInner, msg.as_ptr().add(32), msg.len() - 32);
            sha256_final(&mut ctx as *mut Sha256Ctx, incremental.as_mut_ptr());
        }
        bytes_eq(&incremental, &oneshot);
    }

    #[test]
    fn sha224_incremental_equals_oneshot() {
        let msg = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        let mut oneshot = [0u8; SHA224_DIGEST_SIZE];
        let mut incremental = [0u8; SHA224_DIGEST_SIZE];
        let mut ctx = Sha224Ctx {
            ctx: Sha256CtxInner {
                state: Sha256BlockState { h: [0u32; 8] },
                bytecount: 0,
                buf: [0u8; SHA256_BLOCK_SIZE],
            },
        };
        // SAFETY: pointers are valid for the calls.
        unsafe {
            sha224(msg.as_ptr(), msg.len(), oneshot.as_mut_ptr());
            sha224_init(&mut ctx as *mut Sha224Ctx);
            __sha256_update(&mut ctx.ctx as *mut Sha256CtxInner, msg.as_ptr(), 7);
            __sha256_update(&mut ctx.ctx as *mut Sha256CtxInner, msg.as_ptr().add(7), 13);
            __sha256_update(&mut ctx.ctx as *mut Sha256CtxInner, msg.as_ptr().add(20), msg.len() - 20);
            sha224_final(&mut ctx as *mut Sha224Ctx, incremental.as_mut_ptr());
        }
        bytes_eq(&incremental, &oneshot);
    }

    #[test]
    fn sha256_finup_2x_matches_sequential() {
        let msg1 = b"abc";
        let msg2 = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        let mut out1 = [0u8; SHA256_DIGEST_SIZE];
        let mut out2 = [0u8; SHA256_DIGEST_SIZE];
        let mut ref1 = [0u8; SHA256_DIGEST_SIZE];
        let mut ref2 = [0u8; SHA256_DIGEST_SIZE];
        // SAFETY: pointers are valid for the calls.
        unsafe {
            sha256(msg1.as_ptr(), msg1.len(), ref1.as_mut_ptr());
            sha256(msg2.as_ptr(), msg2.len(), ref2.as_mut_ptr());
            // Use NULL ctx to exercise initial_sha256_ctx path.
            sha256_finup_2x(
                core::ptr::null(),
                msg1.as_ptr(),
                msg2.as_ptr(),
                0,
                out1.as_mut_ptr(),
                out2.as_mut_ptr(),
            );
        }
        // With len==0 and NULL ctx, finup_2x should produce digests of empty-string? No:
        // it updates with len bytes then finalizes; len==0 means empty message.
        let mut empty = [0u8; SHA256_DIGEST_SIZE];
        // SAFETY: pointers are valid.
        unsafe {
            sha256(core::ptr::null(), 0, empty.as_mut_ptr());
        }
        bytes_eq(&out1, &empty);
        bytes_eq(&out2, &empty);

        // Now test with actual same-length messages by using a common prefix context.
        let prefix = b"prefix-";
        let mut ctx = Sha256Ctx {
            ctx: Sha256CtxInner {
                state: Sha256BlockState { h: [0u32; 8] },
                bytecount: 0,
                buf: [0u8; SHA256_BLOCK_SIZE],
            },
        };
        let tail1 = b"message-one";
        let tail2 = b"message-two";
        let mut seq1 = [0u8; SHA256_DIGEST_SIZE];
        let mut seq2 = [0u8; SHA256_DIGEST_SIZE];
        let mut fx1 = [0u8; SHA256_DIGEST_SIZE];
        let mut fx2 = [0u8; SHA256_DIGEST_SIZE];
        // SAFETY: pointers are valid for the calls.
        unsafe {
            sha256_init(&mut ctx as *mut Sha256Ctx);
            __sha256_update(&mut ctx.ctx as *mut Sha256CtxInner, prefix.as_ptr(), prefix.len());

            let mut c1 = ctx;
            __sha256_update(&mut c1.ctx as *mut Sha256CtxInner, tail1.as_ptr(), tail1.len());
            sha256_final(&mut c1 as *mut Sha256Ctx, seq1.as_mut_ptr());

            let mut c2 = ctx;
            __sha256_update(&mut c2.ctx as *mut Sha256CtxInner, tail2.as_ptr(), tail2.len());
            sha256_final(&mut c2 as *mut Sha256Ctx, seq2.as_mut_ptr());

            sha256_finup_2x(
                &ctx as *const Sha256Ctx,
                tail1.as_ptr(),
                tail2.as_ptr(),
                tail1.len(),
                fx1.as_mut_ptr(),
                fx2.as_mut_ptr(),
            );
        }
        bytes_eq(&fx1, &seq1);
        bytes_eq(&fx2, &seq2);
        // Silence unused variable warnings from earlier refs.
        let _ = (ref1, ref2, msg1, msg2);
    }

    #[test]
    fn hmac_sha256_rfc4231() {
        let key = [0x0bu8; 20];
        let msg = b"Hi There";
        let mut out = [0u8; SHA256_DIGEST_SIZE];
        // SAFETY: key/message/output buffers are valid for the stated lengths.
        unsafe {
            hmac_sha256_usingrawkey(
                key.as_ptr(),
                key.len(),
                msg.as_ptr(),
                msg.len(),
                out.as_mut_ptr(),
            );
        }
        let expected: [u8; SHA256_DIGEST_SIZE] = [
            0xb0, 0x34, 0x4c, 0x61, 0xd8, 0xdb, 0x38, 0x53,
            0x5c, 0xa8, 0xaf, 0xce, 0xaf, 0x0b, 0xf1, 0x2b,
            0x88, 0x1d, 0xc2, 0x00, 0xc9, 0x83, 0x3d, 0xa7,
            0x26, 0xe9, 0x37, 0x6c, 0x2e, 0x32, 0xcf, 0xf7,
        ];
        assert_eq!(out, expected);
    }

    #[test]
    fn hmac_sha224_rfc4231() {
        let key = [0x0bu8; 20];
        let msg = b"Hi There";
        let mut out = [0u8; SHA224_DIGEST_SIZE];
        // SAFETY: key/message/output buffers are valid for the stated lengths.
        unsafe {
            hmac_sha224_usingrawkey(
                key.as_ptr(),
                key.len(),
                msg.as_ptr(),
                msg.len(),
                out.as_mut_ptr(),
            );
        }
        let expected: [u8; SHA224_DIGEST_SIZE] = [
            0x89, 0x6f, 0xb1, 0x12, 0x8a, 0xbb, 0xdf, 0x19,
            0x68, 0x32, 0x10, 0x7c, 0xd4, 0x9d, 0xf3, 0x3f,
            0x47, 0xb4, 0xb1, 0x16, 0x99, 0x12, 0xba, 0x4f,
            0x53, 0x68, 0x4b, 0x22,
        ];
        assert_eq!(out, expected);
    }
}

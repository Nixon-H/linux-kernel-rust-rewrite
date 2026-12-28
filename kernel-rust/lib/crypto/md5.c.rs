// SPDX-License-Identifier: GPL-2.0-or-later
//! MD5 and HMAC-MD5 library functions.
//!
//! Pure-Rust migration of `lib/crypto/md5.c`.
//!
//! Derived from the cryptoapi implementation, originally based on the public
//! domain implementation written by Colin Plumb in 1993.
//!
//! Copyright (c) Cryptoapi developers.
//! Copyright (c) 2002 James Morris <jmorris@intercode.com.au>
//! Copyright 2025 Google LLC

use kernel::prelude::*;

const MD5_DIGEST_SIZE: usize = 16;
const MD5_BLOCK_SIZE: usize = 64;
const MD5_BLOCK_WORDS: usize = 16;
const MD5_HASH_WORDS: usize = 4;

const MD5_H0: u32 = 0x6745_2301;
const MD5_H1: u32 = 0xefcd_ab89;
const MD5_H2: u32 = 0x98ba_dcfe;
const MD5_H3: u32 = 0x1032_5476;

const HMAC_IPAD_VALUE: u8 = 0x36;
const HMAC_OPAD_VALUE: u8 = 0x5c;

#[repr(C)]
#[derive(Copy, Clone)]
/// C-layout state mirrored from the kernel header.
pub struct Md5BlockState {
    h: [u32; MD5_HASH_WORDS],
}

#[repr(C)]
#[derive(Copy, Clone)]
/// C-layout state mirrored from the kernel header.
pub struct Md5Ctx {
    state: Md5BlockState,
    bytecount: u64,
    buf: [u8; MD5_BLOCK_SIZE],
}

#[repr(C)]
#[derive(Copy, Clone)]
/// C-layout state mirrored from the kernel header.
pub struct HmacMd5Key {
    istate: Md5BlockState,
    ostate: Md5BlockState,
}

#[repr(C)]
#[derive(Copy, Clone)]
/// C-layout state mirrored from the kernel header.
pub struct HmacMd5Ctx {
    hash_ctx: Md5Ctx,
    ostate: Md5BlockState,
}

const MD5_IV: Md5BlockState = Md5BlockState {
    h: [MD5_H0, MD5_H1, MD5_H2, MD5_H3],
};

#[inline(always)]
fn f1(x: u32, y: u32, z: u32) -> u32 {
    z ^ (x & (y ^ z))
}

#[inline(always)]
fn f2(x: u32, y: u32, z: u32) -> u32 {
    f1(z, x, y)
}

#[inline(always)]
fn f3(x: u32, y: u32, z: u32) -> u32 {
    x ^ y ^ z
}

#[inline(always)]
fn f4(x: u32, y: u32, z: u32) -> u32 {
    y ^ (x | !z)
}

macro_rules! md5step {
    ($f:ident, $w:ident, $x:ident, $y:ident, $z:ident, $data:expr, $s:expr) => {
        $w = $w.wrapping_add($f($x, $y, $z)).wrapping_add($data);
        $w = $w.rotate_left($s).wrapping_add($x);
    };
}

fn md5_compress(state: &mut Md5BlockState, input: &[u32; MD5_BLOCK_WORDS]) {
    let mut a: u32 = state.h[0];
    let mut b: u32 = state.h[1];
    let mut c: u32 = state.h[2];
    let mut d: u32 = state.h[3];

    md5step!(f1, a, b, c, d, input[0].wrapping_add(0xd76a_a478), 7);
    md5step!(f1, d, a, b, c, input[1].wrapping_add(0xe8c7_b756), 12);
    md5step!(f1, c, d, a, b, input[2].wrapping_add(0x2420_70db), 17);
    md5step!(f1, b, c, d, a, input[3].wrapping_add(0xc1bd_ceee), 22);
    md5step!(f1, a, b, c, d, input[4].wrapping_add(0xf57c_0faf), 7);
    md5step!(f1, d, a, b, c, input[5].wrapping_add(0x4787_c62a), 12);
    md5step!(f1, c, d, a, b, input[6].wrapping_add(0xa830_4613), 17);
    md5step!(f1, b, c, d, a, input[7].wrapping_add(0xfd46_9501), 22);
    md5step!(f1, a, b, c, d, input[8].wrapping_add(0x6980_98d8), 7);
    md5step!(f1, d, a, b, c, input[9].wrapping_add(0x8b44_f7af), 12);
    md5step!(f1, c, d, a, b, input[10].wrapping_add(0xffff_5bb1), 17);
    md5step!(f1, b, c, d, a, input[11].wrapping_add(0x895c_d7be), 22);
    md5step!(f1, a, b, c, d, input[12].wrapping_add(0x6b90_1122), 7);
    md5step!(f1, d, a, b, c, input[13].wrapping_add(0xfd98_7193), 12);
    md5step!(f1, c, d, a, b, input[14].wrapping_add(0xa679_438e), 17);
    md5step!(f1, b, c, d, a, input[15].wrapping_add(0x49b4_0821), 22);

    md5step!(f2, a, b, c, d, input[1].wrapping_add(0xf61e_2562), 5);
    md5step!(f2, d, a, b, c, input[6].wrapping_add(0xc040_b340), 9);
    md5step!(f2, c, d, a, b, input[11].wrapping_add(0x265e_5a51), 14);
    md5step!(f2, b, c, d, a, input[0].wrapping_add(0xe9b6_c7aa), 20);
    md5step!(f2, a, b, c, d, input[5].wrapping_add(0xd62f_105d), 5);
    md5step!(f2, d, a, b, c, input[10].wrapping_add(0x0244_1453), 9);
    md5step!(f2, c, d, a, b, input[15].wrapping_add(0xd8a1_e681), 14);
    md5step!(f2, b, c, d, a, input[4].wrapping_add(0xe7d3_fbc8), 20);
    md5step!(f2, a, b, c, d, input[9].wrapping_add(0x21e1_cde6), 5);
    md5step!(f2, d, a, b, c, input[14].wrapping_add(0xc337_07d6), 9);
    md5step!(f2, c, d, a, b, input[3].wrapping_add(0xf4d5_0d87), 14);
    md5step!(f2, b, c, d, a, input[8].wrapping_add(0x455a_14ed), 20);
    md5step!(f2, a, b, c, d, input[13].wrapping_add(0xa9e3_e905), 5);
    md5step!(f2, d, a, b, c, input[2].wrapping_add(0xfcef_a3f8), 9);
    md5step!(f2, c, d, a, b, input[7].wrapping_add(0x676f_02d9), 14);
    md5step!(f2, b, c, d, a, input[12].wrapping_add(0x8d2a_4c8a), 20);

    md5step!(f3, a, b, c, d, input[5].wrapping_add(0xfffa_3942), 4);
    md5step!(f3, d, a, b, c, input[8].wrapping_add(0x8771_f681), 11);
    md5step!(f3, c, d, a, b, input[11].wrapping_add(0x6d9d_6122), 16);
    md5step!(f3, b, c, d, a, input[14].wrapping_add(0xfde5_380c), 23);
    md5step!(f3, a, b, c, d, input[1].wrapping_add(0xa4be_ea44), 4);
    md5step!(f3, d, a, b, c, input[4].wrapping_add(0x4bde_cfa9), 11);
    md5step!(f3, c, d, a, b, input[7].wrapping_add(0xf6bb_4b60), 16);
    md5step!(f3, b, c, d, a, input[10].wrapping_add(0xbebf_bc70), 23);
    md5step!(f3, a, b, c, d, input[13].wrapping_add(0x289b_7ec6), 4);
    md5step!(f3, d, a, b, c, input[0].wrapping_add(0xeaa1_27fa), 11);
    md5step!(f3, c, d, a, b, input[3].wrapping_add(0xd4ef_3085), 16);
    md5step!(f3, b, c, d, a, input[6].wrapping_add(0x0488_1d05), 23);
    md5step!(f3, a, b, c, d, input[9].wrapping_add(0xd9d4_d039), 4);
    md5step!(f3, d, a, b, c, input[12].wrapping_add(0xe6db_99e5), 11);
    md5step!(f3, c, d, a, b, input[15].wrapping_add(0x1fa2_7cf8), 16);
    md5step!(f3, b, c, d, a, input[2].wrapping_add(0xc4ac_5665), 23);

    md5step!(f4, a, b, c, d, input[0].wrapping_add(0xf429_2244), 6);
    md5step!(f4, d, a, b, c, input[7].wrapping_add(0x432a_ff97), 10);
    md5step!(f4, c, d, a, b, input[14].wrapping_add(0xab94_23a7), 15);
    md5step!(f4, b, c, d, a, input[5].wrapping_add(0xfc93_a039), 21);
    md5step!(f4, a, b, c, d, input[12].wrapping_add(0x655b_59c3), 6);
    md5step!(f4, d, a, b, c, input[3].wrapping_add(0x8f0c_cc92), 10);
    md5step!(f4, c, d, a, b, input[10].wrapping_add(0xffef_f47d), 15);
    md5step!(f4, b, c, d, a, input[1].wrapping_add(0x8584_5dd1), 21);
    md5step!(f4, a, b, c, d, input[8].wrapping_add(0x6fa8_7e4f), 6);
    md5step!(f4, d, a, b, c, input[15].wrapping_add(0xfe2c_e6e0), 10);
    md5step!(f4, c, d, a, b, input[6].wrapping_add(0xa301_4314), 15);
    md5step!(f4, b, c, d, a, input[13].wrapping_add(0x4e08_11a1), 21);
    md5step!(f4, a, b, c, d, input[4].wrapping_add(0xf753_7e82), 6);
    md5step!(f4, d, a, b, c, input[11].wrapping_add(0xbd3a_f235), 10);
    md5step!(f4, c, d, a, b, input[2].wrapping_add(0x2ad7_d2bb), 15);
    md5step!(f4, b, c, d, a, input[9].wrapping_add(0xeb86_d391), 21);

    state.h[0] = state.h[0].wrapping_add(a);
    state.h[1] = state.h[1].wrapping_add(b);
    state.h[2] = state.h[2].wrapping_add(c);
    state.h[3] = state.h[3].wrapping_add(d);
}

fn md5_block(state: &mut Md5BlockState, data: &[u8; MD5_BLOCK_SIZE]) {
    let mut input = [0u32; MD5_BLOCK_WORDS];
    let mut i: usize = 0;
    while i < MD5_BLOCK_WORDS {
        let off = i * 4;
        input[i] = u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]]);
        i += 1;
    }
    md5_compress(state, &input);
}

/// # Safety
///
/// `data` must point to at least `MD5_BLOCK_SIZE` readable bytes.
unsafe fn md5_block_from_ptr(state: &mut Md5BlockState, data: *const u8) {
    let mut input = [0u32; MD5_BLOCK_WORDS];
    let mut i: usize = 0;
    while i < MD5_BLOCK_WORDS {
        let off = i * 4;
        // SAFETY: caller guarantees `data` is readable for `MD5_BLOCK_SIZE` bytes.
        let bytes = unsafe {
            [
                *data.add(off),
                *data.add(off + 1),
                *data.add(off + 2),
                *data.add(off + 3),
            ]
        };
        input[i] = u32::from_le_bytes(bytes);
        i += 1;
    }
    md5_compress(state, &input);
}

/// # Safety
///
/// `data` must point to at least `nblocks * MD5_BLOCK_SIZE` readable bytes.
#[export_name = "md5_blocks"]
unsafe fn md5_blocks(state: &mut Md5BlockState, data: *const u8, nblocks: usize) {
    if nblocks == 0 {
        return;
    }
    let mut p = data;
    let mut n = nblocks;
    loop {
        // SAFETY: caller guarantees `nblocks` valid blocks remain at `p`.
        unsafe {
            md5_block_from_ptr(state, p);
        }
        // SAFETY: advancing within the caller-provided buffer.
        p = unsafe { p.add(MD5_BLOCK_SIZE) };
        n -= 1;
        if n == 0 {
            break;
        }
    }
}

/// # Safety
///
/// `ptr` must point to `len` writable bytes.
unsafe fn memzero_explicit(ptr: *mut u8, len: usize) {
    let mut i: usize = 0;
    while i < len {
        // SAFETY: caller guarantees `ptr.add(i)` is within a writable region.
        unsafe {
            core::ptr::write_volatile(ptr.add(i), 0u8);
        }
        i += 1;
    }
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}

/// # Safety
///
/// `ctx` must point to a valid writable `Md5Ctx`.
#[no_mangle]
pub unsafe extern "C" fn md5_init(ctx: *mut Md5Ctx) {
    // SAFETY: caller guarantees `ctx` is valid and writable.
    let ctx = unsafe { &mut *ctx };
    ctx.state = MD5_IV;
    ctx.bytecount = 0;
}

/// # Safety
///
/// `ctx` must point to a valid initialized `Md5Ctx`.
/// `data` must point to `len` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn md5_update(ctx: *mut Md5Ctx, data: *const u8, len: usize) {
    // SAFETY: caller guarantees `ctx` is valid and initialized.
    let ctx = unsafe { &mut *ctx };
    let mut partial: usize = (ctx.bytecount % (MD5_BLOCK_SIZE as u64)) as usize;
    ctx.bytecount = ctx.bytecount.wrapping_add(len as u64);

    let mut data = data;
    let mut len = len;

    if partial + len >= MD5_BLOCK_SIZE {
        if partial != 0 {
            let l = MD5_BLOCK_SIZE - partial;
            // SAFETY: caller provides `l` readable bytes; destination is within `ctx.buf`.
            unsafe {
                core::ptr::copy_nonoverlapping(data, ctx.buf.as_mut_ptr().add(partial), l);
            }
            // SAFETY: advancing within caller-provided buffer.
            data = unsafe { data.add(l) };
            len -= l;
            md5_block(&mut ctx.state, &ctx.buf);
        }

        let nblocks = len / MD5_BLOCK_SIZE;
        len %= MD5_BLOCK_SIZE;

        if nblocks != 0 {
            // SAFETY: `data` points to at least `nblocks * MD5_BLOCK_SIZE` readable bytes.
            unsafe {
                md5_blocks(&mut ctx.state, data, nblocks);
            }
            // SAFETY: advancing within caller-provided buffer.
            data = unsafe { data.add(nblocks * MD5_BLOCK_SIZE) };
        }
        partial = 0;
    }

    if len != 0 {
        // SAFETY: caller provides `len` readable bytes; destination is within `ctx.buf`.
        unsafe {
            core::ptr::copy_nonoverlapping(data, ctx.buf.as_mut_ptr().add(partial), len);
        }
    }
}

#[export_name = "__md5_final"]
fn md5_final_internal(ctx: &mut Md5Ctx, out: *mut u8) {
    let bitcount: u64 = ctx.bytecount.wrapping_shl(3);
    let mut partial: usize = (ctx.bytecount % (MD5_BLOCK_SIZE as u64)) as usize;

    ctx.buf[partial] = 0x80;
    partial += 1;

    if partial > MD5_BLOCK_SIZE - 8 {
        let mut i = partial;
        while i < MD5_BLOCK_SIZE {
            ctx.buf[i] = 0;
            i += 1;
        }
        md5_block(&mut ctx.state, &ctx.buf);
        partial = 0;
    }

    let mut i = partial;
    while i < MD5_BLOCK_SIZE - 8 {
        ctx.buf[i] = 0;
        i += 1;
    }

    let le = bitcount.to_le_bytes();
    ctx.buf[MD5_BLOCK_SIZE - 8..MD5_BLOCK_SIZE].copy_from_slice(&le);
    md5_block(&mut ctx.state, &ctx.buf);

    let mut j: usize = 0;
    while j < MD5_HASH_WORDS {
        let b = ctx.state.h[j].to_le_bytes();
        // SAFETY: caller guarantees `out` points to at least `MD5_DIGEST_SIZE` writable bytes.
        unsafe {
            core::ptr::copy_nonoverlapping(b.as_ptr(), out.add(j * 4), 4);
        }
        j += 1;
    }
}

/// # Safety
///
/// `ctx` must point to a valid initialized `Md5Ctx`.
/// `out` must point to at least `MD5_DIGEST_SIZE` writable bytes.
#[no_mangle]
pub unsafe extern "C" fn md5_final(ctx: *mut Md5Ctx, out: *mut u8) {
    // SAFETY: caller guarantees `ctx` is valid and initialized.
    let ctxr = unsafe { &mut *ctx };
    md5_final_internal(ctxr, out);
    // SAFETY: caller guarantees `ctx` points to a valid writable `Md5Ctx`.
    unsafe {
        memzero_explicit(ctx as *mut u8, core::mem::size_of::<Md5Ctx>());
    }
}

/// # Safety
///
/// `data` must point to `len` readable bytes.
/// `out` must point to at least `MD5_DIGEST_SIZE` writable bytes.
#[no_mangle]
pub unsafe extern "C" fn md5(data: *const u8, len: usize, out: *mut u8) {
    let mut ctx = Md5Ctx {
        state: MD5_IV,
        bytecount: 0,
        buf: [0u8; MD5_BLOCK_SIZE],
    };
    // SAFETY: `ctx` is a valid local `Md5Ctx`.
    unsafe {
        md5_init(&mut ctx as *mut Md5Ctx);
        md5_update(&mut ctx as *mut Md5Ctx, data, len);
        md5_final(&mut ctx as *mut Md5Ctx, out);
    }
}

/// # Safety
///
/// `istate` and `ostate` must point to valid writable `Md5BlockState` values.
/// `raw_key` must point to `raw_key_len` readable bytes.
#[export_name = "__hmac_md5_preparekey"]
unsafe fn hmac_md5_preparekey_internal(
    istate: &mut Md5BlockState,
    ostate: &mut Md5BlockState,
    raw_key: *const u8,
    raw_key_len: usize,
) {
    let mut derived_key = [0u8; MD5_BLOCK_SIZE];

    if raw_key_len > MD5_BLOCK_SIZE {
        // SAFETY: caller provides valid key buffer; `derived_key` is writable.
        unsafe {
            md5(raw_key, raw_key_len, derived_key.as_mut_ptr());
        }
    } else {
        // SAFETY: caller provides `raw_key_len` readable bytes; destination is within `derived_key`.
        unsafe {
            core::ptr::copy_nonoverlapping(raw_key, derived_key.as_mut_ptr(), raw_key_len);
        }
    }

    let mut i: usize = 0;
    while i < MD5_BLOCK_SIZE {
        derived_key[i] ^= HMAC_IPAD_VALUE;
        i += 1;
    }
    *istate = MD5_IV;
    md5_block(istate, &derived_key);

    let mut j: usize = 0;
    while j < MD5_BLOCK_SIZE {
        derived_key[j] ^= HMAC_OPAD_VALUE ^ HMAC_IPAD_VALUE;
        j += 1;
    }
    *ostate = MD5_IV;
    md5_block(ostate, &derived_key);

    // SAFETY: `derived_key` is a valid local buffer.
    unsafe {
        memzero_explicit(derived_key.as_mut_ptr(), derived_key.len());
    }
}

/// # Safety
///
/// `key` must point to a valid writable `HmacMd5Key`.
/// `raw_key` must point to `raw_key_len` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn hmac_md5_preparekey(
    key: *mut HmacMd5Key,
    raw_key: *const u8,
    raw_key_len: usize,
) {
    // SAFETY: caller guarantees `key` is valid and writable.
    let key = unsafe { &mut *key };
    // SAFETY: caller guarantees `raw_key` is readable for `raw_key_len` bytes.
    unsafe {
        hmac_md5_preparekey_internal(&mut key.istate, &mut key.ostate, raw_key, raw_key_len);
    }
}

/// # Safety
///
/// `ctx` must point to a valid writable `HmacMd5Ctx`.
/// `key` must point to a valid initialized `HmacMd5Key`.
#[no_mangle]
pub unsafe extern "C" fn hmac_md5_init(ctx: *mut HmacMd5Ctx, key: *const HmacMd5Key) {
    // SAFETY: caller guarantees pointers are valid.
    let ctx = unsafe { &mut *ctx };
    // SAFETY: caller guarantees `key` is valid.
    let key = unsafe { &*key };
    ctx.hash_ctx.state = key.istate;
    ctx.hash_ctx.bytecount = MD5_BLOCK_SIZE as u64;
    ctx.ostate = key.ostate;
}

/// # Safety
///
/// `ctx` must point to a valid writable `HmacMd5Ctx`.
/// `raw_key` must point to `raw_key_len` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn hmac_md5_init_usingrawkey(
    ctx: *mut HmacMd5Ctx,
    raw_key: *const u8,
    raw_key_len: usize,
) {
    // SAFETY: caller guarantees `ctx` is valid and writable.
    let ctx = unsafe { &mut *ctx };
    // SAFETY: caller guarantees `raw_key` is readable for `raw_key_len` bytes.
    unsafe {
        hmac_md5_preparekey_internal(&mut ctx.hash_ctx.state, &mut ctx.ostate, raw_key, raw_key_len);
    }
    ctx.hash_ctx.bytecount = MD5_BLOCK_SIZE as u64;
}

/// # Safety
///
/// `ctx` must point to a valid initialized `HmacMd5Ctx`.
/// `data` must point to `len` readable bytes.
unsafe fn hmac_md5_update_internal(ctx: &mut HmacMd5Ctx, data: *const u8, len: usize) {
    // SAFETY: caller guarantees valid initialized context and readable data.
    unsafe {
        md5_update(&mut ctx.hash_ctx as *mut Md5Ctx, data, len);
    }
}

/// # Safety
///
/// `ctx` must point to a valid initialized `HmacMd5Ctx`.
/// `out` must point to at least `MD5_DIGEST_SIZE` writable bytes.
#[no_mangle]
pub unsafe extern "C" fn hmac_md5_final(ctx: *mut HmacMd5Ctx, out: *mut u8) {
    // SAFETY: caller guarantees `ctx` is valid and initialized.
    let ctx = unsafe { &mut *ctx };

    // Generate the padded input for the outer hash in ctx->hash_ctx.buf.
    let buf_ptr = ctx.hash_ctx.buf.as_mut_ptr();
    md5_final_internal(&mut ctx.hash_ctx, buf_ptr);

    let mut i: usize = MD5_DIGEST_SIZE;
    while i < MD5_BLOCK_SIZE {
        ctx.hash_ctx.buf[i] = 0;
        i += 1;
    }
    ctx.hash_ctx.buf[MD5_DIGEST_SIZE] = 0x80;

    let bitcount: u64 = (8usize * (MD5_BLOCK_SIZE + MD5_DIGEST_SIZE)) as u64;
    let le = bitcount.to_le_bytes();
    ctx.hash_ctx.buf[MD5_BLOCK_SIZE - 8..MD5_BLOCK_SIZE].copy_from_slice(&le);

    // Compute the outer hash, which gives the HMAC value.
    md5_block(&mut ctx.ostate, &ctx.hash_ctx.buf);

    let mut j: usize = 0;
    while j < MD5_HASH_WORDS {
        let b = ctx.ostate.h[j].to_le_bytes();
        // SAFETY: caller guarantees `out` points to at least `MD5_DIGEST_SIZE` writable bytes.
        unsafe {
            core::ptr::copy_nonoverlapping(b.as_ptr(), out.add(j * 4), 4);
        }
        j += 1;
    }

    // SAFETY: caller guarantees `ctx` points to a valid writable `HmacMd5Ctx`.
    unsafe {
        memzero_explicit(
            ctx as *mut HmacMd5Ctx as *mut u8,
            core::mem::size_of::<HmacMd5Ctx>(),
        );
    }
}

/// # Safety
///
/// `key` must point to a valid initialized `HmacMd5Key`.
/// `data` must point to `data_len` readable bytes.
/// `out` must point to at least `MD5_DIGEST_SIZE` writable bytes.
#[no_mangle]
pub unsafe extern "C" fn hmac_md5(
    key: *const HmacMd5Key,
    data: *const u8,
    data_len: usize,
    out: *mut u8,
) {
    let mut ctx = HmacMd5Ctx {
        hash_ctx: Md5Ctx {
            state: MD5_IV,
            bytecount: 0,
            buf: [0u8; MD5_BLOCK_SIZE],
        },
        ostate: MD5_IV,
    };
    // SAFETY: local context and caller-provided pointers are valid.
    unsafe {
        hmac_md5_init(&mut ctx as *mut HmacMd5Ctx, key);
        hmac_md5_update_internal(&mut ctx, data, data_len);
        hmac_md5_final(&mut ctx as *mut HmacMd5Ctx, out);
    }
}

/// # Safety
///
/// `raw_key` must point to `raw_key_len` readable bytes.
/// `data` must point to `data_len` readable bytes.
/// `out` must point to at least `MD5_DIGEST_SIZE` writable bytes.
#[no_mangle]
pub unsafe extern "C" fn hmac_md5_usingrawkey(
    raw_key: *const u8,
    raw_key_len: usize,
    data: *const u8,
    data_len: usize,
    out: *mut u8,
) {
    let mut ctx = HmacMd5Ctx {
        hash_ctx: Md5Ctx {
            state: MD5_IV,
            bytecount: 0,
            buf: [0u8; MD5_BLOCK_SIZE],
        },
        ostate: MD5_IV,
    };
    // SAFETY: local context and caller-provided pointers are valid.
    unsafe {
        hmac_md5_init_usingrawkey(&mut ctx as *mut HmacMd5Ctx, raw_key, raw_key_len);
        hmac_md5_update_internal(&mut ctx, data, data_len);
        hmac_md5_final(&mut ctx as *mut HmacMd5Ctx, out);
    }
}

kernel::export_c_symbol_gpl!(md5_init);
kernel::export_c_symbol_gpl!(md5_update);
kernel::export_c_symbol_gpl!(md5_final);
kernel::export_c_symbol_gpl!(md5);
kernel::export_c_symbol_gpl!(hmac_md5_preparekey);
kernel::export_c_symbol_gpl!(hmac_md5_init);
kernel::export_c_symbol_gpl!(hmac_md5_init_usingrawkey);
kernel::export_c_symbol_gpl!(hmac_md5_final);
kernel::export_c_symbol_gpl!(hmac_md5);
kernel::export_c_symbol_gpl!(hmac_md5_usingrawkey);




#[kunit_tests(md5_rust)]
mod tests {
    use super::*;

    fn check_md5(input: &[u8], expected: [u8; MD5_DIGEST_SIZE]) {
        let mut out = [0u8; MD5_DIGEST_SIZE];
        // SAFETY: `input` and `out` are valid buffers.
        unsafe {
            md5(input.as_ptr(), input.len(), out.as_mut_ptr());
        }
        assert_eq!(out, expected);
    }

    #[test]
    fn rfc1321_empty() {
        check_md5(
            b"",
            [
                0xd4, 0x1d, 0x8c, 0xd9, 0x8f, 0x00, 0xb2, 0x04, 0xe9, 0x80, 0x09, 0x98, 0xec, 0xf8,
                0x42, 0x7e,
            ],
        );
    }

    #[test]
    fn rfc1321_a() {
        check_md5(
            b"a",
            [
                0x0c, 0xc1, 0x75, 0xb9, 0xc0, 0xf1, 0xb6, 0xa8, 0x31, 0xc3, 0x99, 0xe2, 0x69, 0x77,
                0x26, 0x61,
            ],
        );
    }

    #[test]
    fn rfc1321_abc() {
        check_md5(
            b"abc",
            [
                0x90, 0x01, 0x50, 0x98, 0x3c, 0xd2, 0x4f, 0xb0, 0xd6, 0x96, 0x3f, 0x7d, 0x28, 0xe1,
                0x7f, 0x72,
            ],
        );
    }

    #[test]
    fn rfc1321_message_digest() {
        check_md5(
            b"message digest",
            [
                0xf9, 0x6b, 0x69, 0x7d, 0x7c, 0xb7, 0x93, 0x8d, 0x52, 0x5a, 0x2f, 0x31, 0xaa, 0xf1,
                0x61, 0xd0,
            ],
        );
    }

    #[test]
    fn rfc1321_alphabet() {
        check_md5(
            b"abcdefghijklmnopqrstuvwxyz",
            [
                0xc3, 0xfc, 0xd3, 0xd7, 0x61, 0x92, 0xe4, 0x00, 0x7d, 0xfb, 0x49, 0x6c, 0xca, 0x67,
                0xe1, 0x3b,
            ],
        );
    }

    #[test]
    fn rfc1321_alnum() {
        check_md5(
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789",
            [
                0xd1, 0x74, 0xab, 0x98, 0xd2, 0x77, 0xd9, 0xf5, 0xa5, 0x61, 0x1c, 0x2c, 0x9f, 0x41,
                0x9d, 0x9f,
            ],
        );
    }

    #[test]
    fn rfc1321_80_digits() {
        check_md5(
            b"12345678901234567890123456789012345678901234567890123456789012345678901234567890",
            [
                0x57, 0xed, 0xf4, 0xa2, 0x2b, 0xe3, 0xc9, 0x55, 0xac, 0x49, 0xda, 0x2e, 0x21, 0x07,
                0xb6, 0x7a,
            ],
        );
    }

    #[test]
    fn incremental_equals_oneshot() {
        let msg = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
        let mut oneshot = [0u8; MD5_DIGEST_SIZE];
        // SAFETY: valid buffers.
        unsafe {
            md5(msg.as_ptr(), msg.len(), oneshot.as_mut_ptr());
        }

        let mut ctx = Md5Ctx {
            state: MD5_IV,
            bytecount: 0,
            buf: [0u8; MD5_BLOCK_SIZE],
        };
        let mut incr = [0u8; MD5_DIGEST_SIZE];
        // SAFETY: valid local context and buffers.
        unsafe {
            md5_init(&mut ctx as *mut Md5Ctx);
            md5_update(&mut ctx as *mut Md5Ctx, msg.as_ptr(), 1);
            md5_update(&mut ctx as *mut Md5Ctx, msg.as_ptr().add(1), 10);
            md5_update(&mut ctx as *mut Md5Ctx, msg.as_ptr().add(11), 20);
            md5_update(
                &mut ctx as *mut Md5Ctx,
                msg.as_ptr().add(31),
                msg.len() - 31,
            );
            md5_final(&mut ctx as *mut Md5Ctx, incr.as_mut_ptr());
        }
        assert_eq!(incr, oneshot);
    }

    #[test]
    fn incremental_multiblock_equals_oneshot() {
        let msg = b"12345678901234567890123456789012345678901234567890123456789012345678901234567890";
        let mut oneshot = [0u8; MD5_DIGEST_SIZE];
        // SAFETY: valid buffers.
        unsafe {
            md5(msg.as_ptr(), msg.len(), oneshot.as_mut_ptr());
        }

        let mut ctx = Md5Ctx {
            state: MD5_IV,
            bytecount: 0,
            buf: [0u8; MD5_BLOCK_SIZE],
        };
        let mut incr = [0u8; MD5_DIGEST_SIZE];
        // SAFETY: valid local context and buffers.
        unsafe {
            md5_init(&mut ctx as *mut Md5Ctx);
            md5_update(&mut ctx as *mut Md5Ctx, msg.as_ptr(), 63);
            md5_update(&mut ctx as *mut Md5Ctx, msg.as_ptr().add(63), 1);
            md5_update(
                &mut ctx as *mut Md5Ctx,
                msg.as_ptr().add(64),
                msg.len() - 64,
            );
            md5_final(&mut ctx as *mut Md5Ctx, incr.as_mut_ptr());
        }
        assert_eq!(incr, oneshot);
    }

    #[test]
    fn hmac_md5_rfc2104_case2() {
        let key = b"Jefe";
        let data = b"what do ya want for nothing?";
        let expected: [u8; MD5_DIGEST_SIZE] = [
            0x75, 0x0c, 0x78, 0x3e, 0x6a, 0xb0, 0xb5, 0x03, 0xea, 0xa8, 0x6e, 0x31, 0x0a, 0x5d,
            0xb7, 0x38,
        ];
        let mut out = [0u8; MD5_DIGEST_SIZE];
        // SAFETY: valid buffers.
        unsafe {
            hmac_md5_usingrawkey(
                key.as_ptr(),
                key.len(),
                data.as_ptr(),
                data.len(),
                out.as_mut_ptr(),
            );
        }
        assert_eq!(out, expected);
    }

    #[test]
    fn hmac_md5_rfc2202() {
        let key = [0x0bu8; 16];
        let msg = b"Hi There";
        let mut out = [0u8; MD5_DIGEST_SIZE];
        // SAFETY: key/message/output buffers are valid for the stated lengths.
        unsafe {
            hmac_md5_usingrawkey(
                key.as_ptr(),
                key.len(),
                msg.as_ptr(),
                msg.len(),
                out.as_mut_ptr(),
            );
        }
        let expected: [u8; MD5_DIGEST_SIZE] = [
            0x92, 0x94, 0x72, 0x7a, 0x36, 0x38, 0xbb, 0x1c, 0x13, 0xf4, 0x8e, 0xf8, 0x15, 0x8b,
            0xfc, 0x9d,
        ];
        assert_eq!(out, expected);
    }
}

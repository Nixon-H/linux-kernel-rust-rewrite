// SPDX-License-Identifier: GPL-2.0-only
//! SM3 secure hash, as specified by OSCCA GM/T 0004-2012 SM3.
//!
//! Pure-Rust migration of `lib/crypto/sm3.c`.

use kernel::prelude::*;

const SM3_DIGEST_SIZE: usize = 32;
const SM3_BLOCK_SIZE: usize = 64;

const SM3_IVA: u32 = 0x7380_166f;
const SM3_IVB: u32 = 0x4914_b2b9;
const SM3_IVC: u32 = 0x1724_42d7;
const SM3_IVD: u32 = 0xda8a_0600;
const SM3_IVE: u32 = 0xa96f_30bc;
const SM3_IVF: u32 = 0x1631_38aa;
const SM3_IVG: u32 = 0xe38d_ee4d;
const SM3_IVH: u32 = 0xb0fb_0e4e;

const SM3_IV: Sm3BlockState = Sm3BlockState {
    h: [
        SM3_IVA, SM3_IVB, SM3_IVC, SM3_IVD, SM3_IVE, SM3_IVF, SM3_IVG, SM3_IVH,
    ],
};

#[repr(align(64))]
struct KTable([u32; 64]);

static K: KTable = KTable([
    0x79cc_4519, 0xf398_8a32, 0xe731_1465, 0xce62_28cb, 0x9cc4_5197, 0x3988_a32f, 0x7311_465e,
    0xe622_8cbc, 0xcc45_1979, 0x988a_32f3, 0x3114_65e7, 0x6228_cbce, 0xc451_979c, 0x88a3_2f39,
    0x1146_5e73, 0x228c_bce6, 0x9d8a_7a87, 0x3b14_f50f, 0x7629_ea1e, 0xec53_d43c, 0xd8a7_a879,
    0xb14f_50f3, 0x629e_a1e7, 0xc53d_43ce, 0x8a7a_879d, 0x14f5_0f3b, 0x29ea_1e76, 0x53d4_3cec,
    0xa7a8_79d8, 0x4f50_f3b1, 0x9ea1_e762, 0x3d43_cec5, 0x7a87_9d8a, 0xf50f_3b14, 0xea1e_7629,
    0xd43c_ec53, 0xa879_d8a7, 0x50f3_b14f, 0xa1e7_629e, 0x43ce_c53d, 0x879d_8a7a, 0x0f3b_14f5,
    0x1e76_29ea, 0x3cec_53d4, 0x79d8_a7a8, 0xf3b1_4f50, 0xe762_9ea1, 0xcec5_3d43, 0x9d8a_7a87,
    0x3b14_f50f, 0x7629_ea1e, 0xec53_d43c, 0xd8a7_a879, 0xb14f_50f3, 0x629e_a1e7, 0xc53d_43ce,
    0x8a7a_879d, 0x14f5_0f3b, 0x29ea_1e76, 0x53d4_3cec, 0xa7a8_79d8, 0x4f50_f3b1, 0x9ea1_e762,
    0x3d43_cec5,
]);

/// State for the SM3 compression function.
#[repr(C)]
#[derive(Copy, Clone)]
pub struct Sm3BlockState {
    /// Compression state words.
    pub h: [u32; 8],
}

/// Context for hashing a message with SM3.
#[repr(C)]
#[derive(Copy, Clone)]
pub struct Sm3Ctx {
    /// Compression function state.
    pub state: Sm3BlockState,
    /// Bytes processed so far.
    pub bytecount: u64,
    /// Partial block buffer; `bytecount % SM3_BLOCK_SIZE` bytes are valid.
    pub buf: [u8; SM3_BLOCK_SIZE],
}

#[inline(always)]
fn rol32(x: u32, n: u32) -> u32 {
    x.rotate_left(n)
}

#[inline(always)]
fn ff1(x: u32, y: u32, z: u32) -> u32 {
    x ^ y ^ z
}

#[inline(always)]
fn ff2(x: u32, y: u32, z: u32) -> u32 {
    (x & y) | (x & z) | (y & z)
}

#[inline(always)]
fn gg1(x: u32, y: u32, z: u32) -> u32 {
    ff1(x, y, z)
}

#[inline(always)]
fn gg2(x: u32, y: u32, z: u32) -> u32 {
    (x & y) | (!x & z)
}

#[inline(always)]
fn p0(x: u32) -> u32 {
    x ^ rol32(x, 9) ^ rol32(x, 17)
}

#[inline(always)]
fn p1(x: u32) -> u32 {
    x ^ rol32(x, 15) ^ rol32(x, 23)
}

#[inline(always)]
fn get_unaligned_be32(data: &[u8; SM3_BLOCK_SIZE], offset: usize) -> u32 {
    u32::from_be_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ])
}

#[inline(always)]
fn i_word(w: &mut [u32; 16], data: &[u8; SM3_BLOCK_SIZE], idx: usize) -> u32 {
    let v = get_unaligned_be32(data, idx * 4);
    w[idx] = v;
    v
}

#[inline(always)]
fn w1(w: &[u32; 16], idx: usize) -> u32 {
    w[idx & 0x0f]
}

#[inline(always)]
fn w2(w: &mut [u32; 16], idx: usize) -> u32 {
    let j = idx & 0x0f;
    let val = p1(w[j] ^ w[(idx - 9) & 0x0f] ^ rol32(w[(idx - 3) & 0x0f], 15))
        ^ rol32(w[(idx - 13) & 0x0f], 7)
        ^ w[(idx - 6) & 0x0f];
    w[j] = val;
    val
}

#[inline(always)]
fn r1(
    a: u32,
    b: &mut u32,
    c: u32,
    d: &mut u32,
    e: u32,
    f: &mut u32,
    g: u32,
    h: &mut u32,
    t: u32,
    w1v: u32,
    w2v: u32,
) {
    let ss1 = rol32(rol32(a, 12).wrapping_add(e).wrapping_add(t), 7);
    let ss2 = ss1 ^ rol32(a, 12);
    *d = (*d)
        .wrapping_add(ff1(a, *b, c))
        .wrapping_add(ss2)
        .wrapping_add(w1v ^ w2v);
    *h = (*h)
        .wrapping_add(gg1(e, *f, g))
        .wrapping_add(ss1)
        .wrapping_add(w1v);
    *b = rol32(*b, 9);
    *f = rol32(*f, 19);
    *h = p0(*h);
}

#[inline(always)]
fn r2(
    a: u32,
    b: &mut u32,
    c: u32,
    d: &mut u32,
    e: u32,
    f: &mut u32,
    g: u32,
    h: &mut u32,
    t: u32,
    w1v: u32,
    w2v: u32,
) {
    let ss1 = rol32(rol32(a, 12).wrapping_add(e).wrapping_add(t), 7);
    let ss2 = ss1 ^ rol32(a, 12);
    *d = (*d)
        .wrapping_add(ff2(a, *b, c))
        .wrapping_add(ss2)
        .wrapping_add(w1v ^ w2v);
    *h = (*h)
        .wrapping_add(gg2(e, *f, g))
        .wrapping_add(ss1)
        .wrapping_add(w1v);
    *b = rol32(*b, 9);
    *f = rol32(*f, 19);
    *h = p0(*h);
}

fn sm3_block_generic(state: &mut Sm3BlockState, data: &[u8; SM3_BLOCK_SIZE], w: &mut [u32; 16]) {
    let mut a = state.h[0];
    let mut b = state.h[1];
    let mut c = state.h[2];
    let mut d = state.h[3];
    let mut e = state.h[4];
    let mut f = state.h[5];
    let mut g = state.h[6];
    let mut h = state.h[7];

    let mut t1;
    let mut t2;

    t1 = i_word(w, data, 0);
    t2 = i_word(w, data, 4);
    r1(a, &mut b, c, &mut d, e, &mut f, g, &mut h, K.0[0], t1, t2);
    t1 = i_word(w, data, 1);
    t2 = i_word(w, data, 5);
    r1(d, &mut a, b, &mut c, h, &mut e, f, &mut g, K.0[1], t1, t2);
    t1 = i_word(w, data, 2);
    t2 = i_word(w, data, 6);
    r1(c, &mut d, a, &mut b, g, &mut h, e, &mut f, K.0[2], t1, t2);
    t1 = i_word(w, data, 3);
    t2 = i_word(w, data, 7);
    r1(b, &mut c, d, &mut a, f, &mut g, h, &mut e, K.0[3], t1, t2);

    t1 = w1(w, 4);
    t2 = i_word(w, data, 8);
    r1(a, &mut b, c, &mut d, e, &mut f, g, &mut h, K.0[4], t1, t2);
    t1 = w1(w, 5);
    t2 = i_word(w, data, 9);
    r1(d, &mut a, b, &mut c, h, &mut e, f, &mut g, K.0[5], t1, t2);
    t1 = w1(w, 6);
    t2 = i_word(w, data, 10);
    r1(c, &mut d, a, &mut b, g, &mut h, e, &mut f, K.0[6], t1, t2);
    t1 = w1(w, 7);
    t2 = i_word(w, data, 11);
    r1(b, &mut c, d, &mut a, f, &mut g, h, &mut e, K.0[7], t1, t2);

    t1 = w1(w, 8);
    t2 = i_word(w, data, 12);
    r1(a, &mut b, c, &mut d, e, &mut f, g, &mut h, K.0[8], t1, t2);
    t1 = w1(w, 9);
    t2 = i_word(w, data, 13);
    r1(d, &mut a, b, &mut c, h, &mut e, f, &mut g, K.0[9], t1, t2);
    t1 = w1(w, 10);
    t2 = i_word(w, data, 14);
    r1(c, &mut d, a, &mut b, g, &mut h, e, &mut f, K.0[10], t1, t2);
    t1 = w1(w, 11);
    t2 = i_word(w, data, 15);
    r1(b, &mut c, d, &mut a, f, &mut g, h, &mut e, K.0[11], t1, t2);

    t1 = w1(w, 12);
    t2 = w2(w, 16);
    r1(a, &mut b, c, &mut d, e, &mut f, g, &mut h, K.0[12], t1, t2);
    t1 = w1(w, 13);
    t2 = w2(w, 17);
    r1(d, &mut a, b, &mut c, h, &mut e, f, &mut g, K.0[13], t1, t2);
    t1 = w1(w, 14);
    t2 = w2(w, 18);
    r1(c, &mut d, a, &mut b, g, &mut h, e, &mut f, K.0[14], t1, t2);
    t1 = w1(w, 15);
    t2 = w2(w, 19);
    r1(b, &mut c, d, &mut a, f, &mut g, h, &mut e, K.0[15], t1, t2);

    t1 = w1(w, 16);
    t2 = w2(w, 20);
    r2(a, &mut b, c, &mut d, e, &mut f, g, &mut h, K.0[16], t1, t2);
    t1 = w1(w, 17);
    t2 = w2(w, 21);
    r2(d, &mut a, b, &mut c, h, &mut e, f, &mut g, K.0[17], t1, t2);
    t1 = w1(w, 18);
    t2 = w2(w, 22);
    r2(c, &mut d, a, &mut b, g, &mut h, e, &mut f, K.0[18], t1, t2);
    t1 = w1(w, 19);
    t2 = w2(w, 23);
    r2(b, &mut c, d, &mut a, f, &mut g, h, &mut e, K.0[19], t1, t2);

    t1 = w1(w, 20);
    t2 = w2(w, 24);
    r2(a, &mut b, c, &mut d, e, &mut f, g, &mut h, K.0[20], t1, t2);
    t1 = w1(w, 21);
    t2 = w2(w, 25);
    r2(d, &mut a, b, &mut c, h, &mut e, f, &mut g, K.0[21], t1, t2);
    t1 = w1(w, 22);
    t2 = w2(w, 26);
    r2(c, &mut d, a, &mut b, g, &mut h, e, &mut f, K.0[22], t1, t2);
    t1 = w1(w, 23);
    t2 = w2(w, 27);
    r2(b, &mut c, d, &mut a, f, &mut g, h, &mut e, K.0[23], t1, t2);

    t1 = w1(w, 24);
    t2 = w2(w, 28);
    r2(a, &mut b, c, &mut d, e, &mut f, g, &mut h, K.0[24], t1, t2);
    t1 = w1(w, 25);
    t2 = w2(w, 29);
    r2(d, &mut a, b, &mut c, h, &mut e, f, &mut g, K.0[25], t1, t2);
    t1 = w1(w, 26);
    t2 = w2(w, 30);
    r2(c, &mut d, a, &mut b, g, &mut h, e, &mut f, K.0[26], t1, t2);
    t1 = w1(w, 27);
    t2 = w2(w, 31);
    r2(b, &mut c, d, &mut a, f, &mut g, h, &mut e, K.0[27], t1, t2);

    t1 = w1(w, 28);
    t2 = w2(w, 32);
    r2(a, &mut b, c, &mut d, e, &mut f, g, &mut h, K.0[28], t1, t2);
    t1 = w1(w, 29);
    t2 = w2(w, 33);
    r2(d, &mut a, b, &mut c, h, &mut e, f, &mut g, K.0[29], t1, t2);
    t1 = w1(w, 30);
    t2 = w2(w, 34);
    r2(c, &mut d, a, &mut b, g, &mut h, e, &mut f, K.0[30], t1, t2);
    t1 = w1(w, 31);
    t2 = w2(w, 35);
    r2(b, &mut c, d, &mut a, f, &mut g, h, &mut e, K.0[31], t1, t2);

    t1 = w1(w, 32);
    t2 = w2(w, 36);
    r2(a, &mut b, c, &mut d, e, &mut f, g, &mut h, K.0[32], t1, t2);
    t1 = w1(w, 33);
    t2 = w2(w, 37);
    r2(d, &mut a, b, &mut c, h, &mut e, f, &mut g, K.0[33], t1, t2);
    t1 = w1(w, 34);
    t2 = w2(w, 38);
    r2(c, &mut d, a, &mut b, g, &mut h, e, &mut f, K.0[34], t1, t2);
    t1 = w1(w, 35);
    t2 = w2(w, 39);
    r2(b, &mut c, d, &mut a, f, &mut g, h, &mut e, K.0[35], t1, t2);

    t1 = w1(w, 36);
    t2 = w2(w, 40);
    r2(a, &mut b, c, &mut d, e, &mut f, g, &mut h, K.0[36], t1, t2);
    t1 = w1(w, 37);
    t2 = w2(w, 41);
    r2(d, &mut a, b, &mut c, h, &mut e, f, &mut g, K.0[37], t1, t2);
    t1 = w1(w, 38);
    t2 = w2(w, 42);
    r2(c, &mut d, a, &mut b, g, &mut h, e, &mut f, K.0[38], t1, t2);
    t1 = w1(w, 39);
    t2 = w2(w, 43);
    r2(b, &mut c, d, &mut a, f, &mut g, h, &mut e, K.0[39], t1, t2);

    t1 = w1(w, 40);
    t2 = w2(w, 44);
    r2(a, &mut b, c, &mut d, e, &mut f, g, &mut h, K.0[40], t1, t2);
    t1 = w1(w, 41);
    t2 = w2(w, 45);
    r2(d, &mut a, b, &mut c, h, &mut e, f, &mut g, K.0[41], t1, t2);
    t1 = w1(w, 42);
    t2 = w2(w, 46);
    r2(c, &mut d, a, &mut b, g, &mut h, e, &mut f, K.0[42], t1, t2);
    t1 = w1(w, 43);
    t2 = w2(w, 47);
    r2(b, &mut c, d, &mut a, f, &mut g, h, &mut e, K.0[43], t1, t2);

    t1 = w1(w, 44);
    t2 = w2(w, 48);
    r2(a, &mut b, c, &mut d, e, &mut f, g, &mut h, K.0[44], t1, t2);
    t1 = w1(w, 45);
    t2 = w2(w, 49);
    r2(d, &mut a, b, &mut c, h, &mut e, f, &mut g, K.0[45], t1, t2);
    t1 = w1(w, 46);
    t2 = w2(w, 50);
    r2(c, &mut d, a, &mut b, g, &mut h, e, &mut f, K.0[46], t1, t2);
    t1 = w1(w, 47);
    t2 = w2(w, 51);
    r2(b, &mut c, d, &mut a, f, &mut g, h, &mut e, K.0[47], t1, t2);

    t1 = w1(w, 48);
    t2 = w2(w, 52);
    r2(a, &mut b, c, &mut d, e, &mut f, g, &mut h, K.0[48], t1, t2);
    t1 = w1(w, 49);
    t2 = w2(w, 53);
    r2(d, &mut a, b, &mut c, h, &mut e, f, &mut g, K.0[49], t1, t2);
    t1 = w1(w, 50);
    t2 = w2(w, 54);
    r2(c, &mut d, a, &mut b, g, &mut h, e, &mut f, K.0[50], t1, t2);
    t1 = w1(w, 51);
    t2 = w2(w, 55);
    r2(b, &mut c, d, &mut a, f, &mut g, h, &mut e, K.0[51], t1, t2);

    t1 = w1(w, 52);
    t2 = w2(w, 56);
    r2(a, &mut b, c, &mut d, e, &mut f, g, &mut h, K.0[52], t1, t2);
    t1 = w1(w, 53);
    t2 = w2(w, 57);
    r2(d, &mut a, b, &mut c, h, &mut e, f, &mut g, K.0[53], t1, t2);
    t1 = w1(w, 54);
    t2 = w2(w, 58);
    r2(c, &mut d, a, &mut b, g, &mut h, e, &mut f, K.0[54], t1, t2);
    t1 = w1(w, 55);
    t2 = w2(w, 59);
    r2(b, &mut c, d, &mut a, f, &mut g, h, &mut e, K.0[55], t1, t2);

    t1 = w1(w, 56);
    t2 = w2(w, 60);
    r2(a, &mut b, c, &mut d, e, &mut f, g, &mut h, K.0[56], t1, t2);
    t1 = w1(w, 57);
    t2 = w2(w, 61);
    r2(d, &mut a, b, &mut c, h, &mut e, f, &mut g, K.0[57], t1, t2);
    t1 = w1(w, 58);
    t2 = w2(w, 62);
    r2(c, &mut d, a, &mut b, g, &mut h, e, &mut f, K.0[58], t1, t2);
    t1 = w1(w, 59);
    t2 = w2(w, 63);
    r2(b, &mut c, d, &mut a, f, &mut g, h, &mut e, K.0[59], t1, t2);

    t1 = w1(w, 60);
    t2 = w2(w, 64);
    r2(a, &mut b, c, &mut d, e, &mut f, g, &mut h, K.0[60], t1, t2);
    t1 = w1(w, 61);
    t2 = w2(w, 65);
    r2(d, &mut a, b, &mut c, h, &mut e, f, &mut g, K.0[61], t1, t2);
    t1 = w1(w, 62);
    t2 = w2(w, 66);
    r2(c, &mut d, a, &mut b, g, &mut h, e, &mut f, K.0[62], t1, t2);
    t1 = w1(w, 63);
    t2 = w2(w, 67);
    r2(b, &mut c, d, &mut a, f, &mut g, h, &mut e, K.0[63], t1, t2);

    state.h[0] ^= a;
    state.h[1] ^= b;
    state.h[2] ^= c;
    state.h[3] ^= d;
    state.h[4] ^= e;
    state.h[5] ^= f;
    state.h[6] ^= g;
    state.h[7] ^= h;
}

fn memzero_explicit_u32(buf: &mut [u32; 16]) {
    for v in buf.iter_mut() {
        // SAFETY: `v` is a valid aligned pointer to a u32 in `buf`.
        unsafe {
            core::ptr::write_volatile(v as *mut u32, 0);
        }
    }
}

fn memzero_explicit_bytes(buf: *mut u8, len: usize) {
    let mut i: usize = 0;
    while i < len {
        // SAFETY: caller provides a valid writable buffer of `len` bytes.
        unsafe {
            core::ptr::write_volatile(buf.add(i), 0u8);
        }
        i += 1;
    }
}

fn sm3_blocks_generic(state: &mut Sm3BlockState, data: *const u8, mut nblocks: usize) {
    let mut w = [0u32; 16];
    let mut cur = data;
    loop {
        // SAFETY: caller guarantees `cur` points to at least `SM3_BLOCK_SIZE` readable bytes.
        let block = unsafe { &*(cur as *const [u8; SM3_BLOCK_SIZE]) };
        sm3_block_generic(state, block, &mut w);
        // SAFETY: advancing by one block stays within the caller-provided range.
        cur = unsafe { cur.add(SM3_BLOCK_SIZE) };
        nblocks -= 1;
        if nblocks == 0 {
            break;
        }
    }
    memzero_explicit_u32(&mut w);
}

fn sm3_blocks(state: &mut Sm3BlockState, data: *const u8, nblocks: usize) {
    sm3_blocks_generic(state, data, nblocks);
}

/// Initialize an SM3 context for a new message.
#[no_mangle]
pub unsafe extern "C" fn sm3_init(ctx: *mut Sm3Ctx) {
    // SAFETY: caller provides a valid writable `Sm3Ctx` pointer.
    unsafe {
        (*ctx).state = SM3_IV;
        (*ctx).bytecount = 0;
    }
}

/// Update an SM3 context with message data.
#[no_mangle]
pub unsafe extern "C" fn sm3_update(ctx: *mut Sm3Ctx, data: *const u8, len: usize) {
    // SAFETY: caller provides valid pointers/buffers as per the C API contract.
    unsafe {
        let mut partial = ((*ctx).bytecount % SM3_BLOCK_SIZE as u64) as usize;
        (*ctx).bytecount = (*ctx).bytecount.wrapping_add(len as u64);

        let mut data = data;
        let mut len = len;

        if partial + len >= SM3_BLOCK_SIZE {
            if partial != 0 {
                let l = SM3_BLOCK_SIZE - partial;
                core::ptr::copy_nonoverlapping(data, (*ctx).buf.as_mut_ptr().add(partial), l);
                data = data.add(l);
                len -= l;
                sm3_blocks(&mut (*ctx).state, (*ctx).buf.as_ptr(), 1);
            }

            let nblocks = len / SM3_BLOCK_SIZE;
            len %= SM3_BLOCK_SIZE;

            if nblocks != 0 {
                sm3_blocks(&mut (*ctx).state, data, nblocks);
                data = data.add(nblocks * SM3_BLOCK_SIZE);
            }
            partial = 0;
        }

        if len != 0 {
            core::ptr::copy_nonoverlapping(data, (*ctx).buf.as_mut_ptr().add(partial), len);
        }
    }
}

fn sm3_final_internal(ctx: &mut Sm3Ctx, out: *mut u8) {
    let bitcount: u64 = ctx.bytecount << 3;
    let mut partial = (ctx.bytecount % SM3_BLOCK_SIZE as u64) as usize;

    ctx.buf[partial] = 0x80;
    partial += 1;

    if partial > SM3_BLOCK_SIZE - 8 {
        for b in &mut ctx.buf[partial..SM3_BLOCK_SIZE] {
            *b = 0;
        }
        sm3_blocks(&mut ctx.state, ctx.buf.as_ptr(), 1);
        partial = 0;
    }

    for b in &mut ctx.buf[partial..(SM3_BLOCK_SIZE - 8)] {
        *b = 0;
    }

    let be = bitcount.to_be_bytes();
    ctx.buf[SM3_BLOCK_SIZE - 8..SM3_BLOCK_SIZE].copy_from_slice(&be);

    sm3_blocks(&mut ctx.state, ctx.buf.as_ptr(), 1);

    let mut i: usize = 0;
    while i < SM3_DIGEST_SIZE {
        let word = ctx.state.h[i / 4].to_be_bytes();
        // SAFETY: caller provides a writable output buffer of at least `SM3_DIGEST_SIZE` bytes.
        unsafe {
            core::ptr::copy_nonoverlapping(word.as_ptr(), out.add(i), 4);
        }
        i += 4;
    }
}

/// Finish computing an SM3 message digest.
#[no_mangle]
pub unsafe extern "C" fn sm3_final(ctx: *mut Sm3Ctx, out: *mut u8) {
    // SAFETY: caller provides valid `ctx` and `out` pointers.
    unsafe {
        sm3_final_internal(&mut *ctx, out);
        memzero_explicit_bytes(ctx as *mut u8, core::mem::size_of::<Sm3Ctx>());
    }
}

/// Compute SM3 message digest in one shot.
#[no_mangle]
pub unsafe extern "C" fn sm3(data: *const u8, len: usize, out: *mut u8) {
    // SAFETY: caller provides valid pointers/buffers as per the C API contract.
    unsafe {
        let mut ctx = Sm3Ctx {
            state: SM3_IV,
            bytecount: 0,
            buf: [0u8; SM3_BLOCK_SIZE],
        };
        sm3_init(&mut ctx as *mut Sm3Ctx);
        sm3_update(&mut ctx as *mut Sm3Ctx, data, len);
        sm3_final(&mut ctx as *mut Sm3Ctx, out);
    }
}

kernel::export_c_symbol_gpl!(sm3_init);
kernel::export_c_symbol_gpl!(sm3_update);
kernel::export_c_symbol_gpl!(sm3_final);
kernel::export_c_symbol_gpl!(sm3);

struct Sm3RustModule;

impl kernel::Module for Sm3RustModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Sm3RustModule)
    }
}

module! {
    type: Sm3RustModule,
    name: "libsm3",
    description: "SM3 library functions",
    license: "GPL v2",
}

#[kunit_tests(sm3_rust)]
mod tests {
    use super::*;

    fn digest_eq(actual: &[u8; SM3_DIGEST_SIZE], expected: &[u8; SM3_DIGEST_SIZE]) -> bool {
        let mut i = 0usize;
        while i < SM3_DIGEST_SIZE {
            if actual[i] != expected[i] {
                return false;
            }
            i += 1;
        }
        true
    }

    fn sm3_one_shot(input: &[u8]) -> [u8; SM3_DIGEST_SIZE] {
        let mut out = [0u8; SM3_DIGEST_SIZE];
        // SAFETY: pointers are valid for the provided slices/lengths.
        unsafe {
            sm3(input.as_ptr(), input.len(), out.as_mut_ptr());
        }
        out
    }

    fn sm3_incremental(input: &[u8], split: usize) -> [u8; SM3_DIGEST_SIZE] {
        let mut out = [0u8; SM3_DIGEST_SIZE];
        let mut ctx = Sm3Ctx {
            state: SM3_IV,
            bytecount: 0,
            buf: [0u8; SM3_BLOCK_SIZE],
        };
        let split = if split > input.len() { input.len() } else { split };
        // SAFETY: pointers are valid for the provided slices/lengths.
        unsafe {
            sm3_init(&mut ctx as *mut Sm3Ctx);
            if split > 0 {
                sm3_update(&mut ctx as *mut Sm3Ctx, input.as_ptr(), split);
            } else {
                sm3_update(&mut ctx as *mut Sm3Ctx, input.as_ptr(), 0);
            }
            if input.len() > split {
                sm3_update(
                    &mut ctx as *mut Sm3Ctx,
                    input.as_ptr().add(split),
                    input.len() - split,
                );
            }
            sm3_final(&mut ctx as *mut Sm3Ctx, out.as_mut_ptr());
        }
        out
    }

    #[test]
    fn test_sm3_empty() {
        // GM/T 0004-2012 / common SM3 empty-string vector.
        let expected: [u8; SM3_DIGEST_SIZE] = [
            0x1a, 0xb2, 0x1d, 0x83, 0x55, 0xcf, 0xa1, 0x7f, 0x8e, 0x61, 0x19, 0x48, 0x31, 0xe8,
            0x1a, 0x8f, 0x22, 0xbe, 0xc8, 0xc7, 0x28, 0xfe, 0xfb, 0x74, 0x7e, 0xd0, 0x35, 0xeb,
            0x50, 0x82, 0xaa, 0x2b,
        ];
        let input: [u8; 0] = [];
        let out = sm3_one_shot(&input);
        assert!(digest_eq(&out, &expected));
    }

    #[test]
    fn test_sm3_abc() {
        // GM/T 0004-2012 example 1.
        let expected: [u8; SM3_DIGEST_SIZE] = [
            0x66, 0xc7, 0xf0, 0xf4, 0x62, 0xee, 0xed, 0xd9, 0xd1, 0xf2, 0xd4, 0x6b, 0xdc, 0x10,
            0xe4, 0xe2, 0x41, 0x67, 0xc4, 0x87, 0x5c, 0xf2, 0xf7, 0xa2, 0x29, 0x7d, 0xa0, 0x2b,
            0x8f, 0x4b, 0xa8, 0xe0,
        ];
        let input: [u8; 3] = [b'a', b'b', b'c'];
        let out = sm3_one_shot(&input);
        assert!(digest_eq(&out, &expected));
    }

    #[test]
    fn test_sm3_56_bytes() {
        // GM/T 0004-2012 example 2 (56-byte message).
        // This also exercises the padding path where the length field spills into
        // a second compression block (partial > SM3_BLOCK_SIZE - 8).
        let expected: [u8; SM3_DIGEST_SIZE] = [
            0x63, 0x9b, 0x6c, 0xc5, 0xe6, 0x4d, 0x9e, 0x37, 0xa3, 0x90, 0xb1, 0x92, 0xdf, 0x4f,
            0xa1, 0xea, 0x07, 0x20, 0xab, 0x74, 0x7f, 0xf6, 0x92, 0xb9, 0xf3, 0x8c, 0x4e, 0x66,
            0xad, 0x7b, 0x8c, 0x05,];
        let input: [u8; 56] = [
            b'a', b'b', b'c', b'd', b'b', b'c', b'd', b'e', b'c', b'd', b'e', b'f', b'd', b'e',
            b'f', b'g', b'e', b'f', b'g', b'h', b'f', b'g', b'h', b'i', b'g', b'h', b'i', b'j',
            b'h', b'i', b'j', b'k', b'i', b'j', b'k', b'l', b'j', b'k', b'l', b'm', b'k', b'l',
            b'm', b'n', b'l', b'm', b'n', b'o', b'm', b'n', b'o', b'p', b'n', b'o', b'p', b'q',
        ];
        let out = sm3_one_shot(&input);
        assert!(digest_eq(&out, &expected));
    }

    #[test]
    fn test_sm3_multi_block_incremental() {
        // Multi-block message (128 bytes of 'a') verified by one-shot vs incremental
        // computation to exercise buffering, block processing, and final padding/length
        // encoding across multiple blocks. The incremental split is chosen to cross a
        // block boundary.
        let mut input = [0u8; 128];
        let mut i = 0usize;
        while i < input.len() {
            input[i] = b'a';
            i += 1;
        }

        let one_shot = sm3_one_shot(&input);
        let incremental = sm3_incremental(&input, 61);
        assert!(digest_eq(&one_shot, &incremental));

        // Known-answer vector for 128 bytes of 'a' (SM3).
        // This checks byte order and the 1024-bit length field encoding.
        let expected: [u8; SM3_DIGEST_SIZE] = [
            0x5f, 0xd9, 0x47, 0xef, 0xfb, 0xe8, 0x2a, 0x59, 0x25, 0xfa, 0xae, 0xe9, 0x12, 0x3d,
            0x43, 0xce, 0xa2, 0x00, 0xcc, 0x25, 0x7b, 0x28, 0xed, 0x79, 0x75, 0x05, 0x69, 0x4b,
            0x4b, 0xb0, 0x20, 0xf6,];
        assert!(digest_eq(&one_shot, &expected));
    }
}

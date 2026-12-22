// SPDX-License-Identifier: GPL-2.0 OR MIT
/*
 * Copyright (C) 2016-2017 INRIA and Microsoft Corporation.
 * Copyright (C) 2018-2019 Jason A. Donenfeld <Jason@zx2c4.com>. All Rights Reserved.
 *
 * Rust 1:1 transcription of lib/crypto/curve25519-hacl64.c.
 *
 * This is a machine-generated formally verified implementation of Curve25519
 * ECDH from: <https://github.com/mitls/hacl-star>. Though originally machine
 * generated, it has been tweaked to be suitable for use in the kernel. It is
 * optimized for 64-bit machines that can efficiently work with 128-bit
 * integer types.
 *
 * Generic software path only; architecture acceleration is not claimed.
 */

//! HACL64 Curve25519 scalar multiplication backend.


#[repr(align(32))]
struct AlignedU64x10([u64; 10]);

#[repr(align(32))]
struct AlignedU8x32([u8; 32]);

#[inline(always)]
unsafe fn memcpy_u8(dst: *mut u8, src: *const u8, n: usize) {
    unsafe {
    core::ptr::copy_nonoverlapping(src, dst, n);
    }
}

#[inline(always)]
unsafe fn memzero_explicit_u8(ptr: *mut u8, len: usize) {
    unsafe {
    let mut i: usize = 0;
    while i < len {
        core::ptr::write_volatile(ptr.add(i), 0u8);
        i += 1;
    }
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
    }
}

#[inline(always)]
unsafe fn copy_u64(dst: *mut u64, src: *const u64, count: usize) {
    unsafe {
    core::ptr::copy_nonoverlapping(src, dst, count);
    }
}

#[inline(always)]
unsafe fn get_unaligned_le64(ptr: *const u8) -> u64 {
    unsafe {
    let mut tmp = [0u8; 8];
    memcpy_u8(tmp.as_mut_ptr(), ptr, 8);
    u64::from_le_bytes(tmp)
    }
}

#[inline(always)]
unsafe fn put_unaligned_le64(val: u64, ptr: *mut u8) {
    unsafe {
    let bytes = val.to_le_bytes();
    memcpy_u8(ptr, bytes.as_ptr(), 8);
    }
}

#[inline(always)]
unsafe fn curve25519_clamp_secret(secret: *mut u8) {
    unsafe {
    *secret.add(0) &= 248u8;
    *secret.add(31) = (*secret.add(31) & 127u8) | 64u8;
    }
}

#[inline(always)]
fn u64_eq_mask(a: u64, b: u64) -> u64 {
    let x: u64 = a ^ b;
    let minus_x: u64 = (!x).wrapping_add(1u64);
    let x_or_minus_x: u64 = x | minus_x;
    let xnx: u64 = x_or_minus_x >> 63u32;
    let c: u64 = xnx.wrapping_sub(1u64);
    c
}

#[inline(always)]
fn u64_gte_mask(a: u64, b: u64) -> u64 {
    let x: u64 = a;
    let y: u64 = b;
    let x_xor_y: u64 = x ^ y;
    let x_sub_y: u64 = x.wrapping_sub(y);
    let x_sub_y_xor_y: u64 = x_sub_y ^ y;
    let q: u64 = x_xor_y | x_sub_y_xor_y;
    let x_xor_q: u64 = x ^ q;
    let x_xor_q_: u64 = x_xor_q >> 63u32;
    let c: u64 = x_xor_q_.wrapping_sub(1u64);
    c
}

#[inline(always)]
unsafe fn modulo_carry_top(b: *mut u64) {
    unsafe {
    let b4: u64 = *b.add(4);
    let b0: u64 = *b.add(0);
    let b4_: u64 = b4 & 0x7ffffffffffffu64;
    let b0_: u64 = b0.wrapping_add(19u64.wrapping_mul(b4 >> 51));
    *b.add(4) = b4_;
    *b.add(0) = b0_;
    }
}

#[inline(always)]
unsafe fn fproduct_copy_from_wide_(output: *mut u64, input: *const u128) {
    unsafe {
    {
        let xi: u128 = *input.add(0);
        *output.add(0) = xi as u64;
    }
    {
        let xi: u128 = *input.add(1);
        *output.add(1) = xi as u64;
    }
    {
        let xi: u128 = *input.add(2);
        *output.add(2) = xi as u64;
    }
    {
        let xi: u128 = *input.add(3);
        *output.add(3) = xi as u64;
    }
    {
        let xi: u128 = *input.add(4);
        *output.add(4) = xi as u64;
    }
    }
}

#[inline(always)]
unsafe fn fproduct_sum_scalar_multiplication_(output: *mut u128, input: *const u64, s: u64) {
    unsafe {
    *output.add(0) = (*output.add(0)).wrapping_add((*input.add(0) as u128).wrapping_mul(s as u128));
    *output.add(1) = (*output.add(1)).wrapping_add((*input.add(1) as u128).wrapping_mul(s as u128));
    *output.add(2) = (*output.add(2)).wrapping_add((*input.add(2) as u128).wrapping_mul(s as u128));
    *output.add(3) = (*output.add(3)).wrapping_add((*input.add(3) as u128).wrapping_mul(s as u128));
    *output.add(4) = (*output.add(4)).wrapping_add((*input.add(4) as u128).wrapping_mul(s as u128));
    }
}

#[inline(always)]
unsafe fn fproduct_carry_wide_(tmp: *mut u128) {
    unsafe {
    {
        let ctr: u32 = 0;
        let tctr: u128 = *tmp.add(ctr as usize);
        let tctrp1: u128 = *tmp.add((ctr + 1) as usize);
        let r0: u64 = (tctr as u64) & 0x7ffffffffffffu64;
        let c: u128 = tctr >> 51;
        *tmp.add(ctr as usize) = r0 as u128;
        *tmp.add((ctr + 1) as usize) = tctrp1.wrapping_add(c);
    }
    {
        let ctr: u32 = 1;
        let tctr: u128 = *tmp.add(ctr as usize);
        let tctrp1: u128 = *tmp.add((ctr + 1) as usize);
        let r0: u64 = (tctr as u64) & 0x7ffffffffffffu64;
        let c: u128 = tctr >> 51;
        *tmp.add(ctr as usize) = r0 as u128;
        *tmp.add((ctr + 1) as usize) = tctrp1.wrapping_add(c);
    }
    {
        let ctr: u32 = 2;
        let tctr: u128 = *tmp.add(ctr as usize);
        let tctrp1: u128 = *tmp.add((ctr + 1) as usize);
        let r0: u64 = (tctr as u64) & 0x7ffffffffffffu64;
        let c: u128 = tctr >> 51;
        *tmp.add(ctr as usize) = r0 as u128;
        *tmp.add((ctr + 1) as usize) = tctrp1.wrapping_add(c);
    }
    {
        let ctr: u32 = 3;
        let tctr: u128 = *tmp.add(ctr as usize);
        let tctrp1: u128 = *tmp.add((ctr + 1) as usize);
        let r0: u64 = (tctr as u64) & 0x7ffffffffffffu64;
        let c: u128 = tctr >> 51;
        *tmp.add(ctr as usize) = r0 as u128;
        *tmp.add((ctr + 1) as usize) = tctrp1.wrapping_add(c);
    }
    }
}

#[inline(always)]
unsafe fn fmul_shift_reduce(output: *mut u64) {
    unsafe {
    let tmp: u64 = *output.add(4);
    let b0: u64;
    {
        let ctr: usize = 5 - 0 - 1;
        let z: u64 = *output.add(ctr - 1);
        *output.add(ctr) = z;
    }
    {
        let ctr: usize = 5 - 1 - 1;
        let z: u64 = *output.add(ctr - 1);
        *output.add(ctr) = z;
    }
    {
        let ctr: usize = 5 - 2 - 1;
        let z: u64 = *output.add(ctr - 1);
        *output.add(ctr) = z;
    }
    {
        let ctr: usize = 5 - 3 - 1;
        let z: u64 = *output.add(ctr - 1);
        *output.add(ctr) = z;
    }
    *output.add(0) = tmp;
    b0 = *output.add(0);
    *output.add(0) = 19u64.wrapping_mul(b0);
    }
}

#[inline(always)]
unsafe fn fmul_mul_shift_reduce_(output: *mut u128, input: *mut u64, input21: *const u64) {
    unsafe {
    let i: u32;
    let input2i: u64;
    {
        let input2i_0: u64 = *input21.add(0);
        fproduct_sum_scalar_multiplication_(output, input as *const u64, input2i_0);
        fmul_shift_reduce(input);
    }
    {
        let input2i_1: u64 = *input21.add(1);
        fproduct_sum_scalar_multiplication_(output, input as *const u64, input2i_1);
        fmul_shift_reduce(input);
    }
    {
        let input2i_2: u64 = *input21.add(2);
        fproduct_sum_scalar_multiplication_(output, input as *const u64, input2i_2);
        fmul_shift_reduce(input);
    }
    {
        let input2i_3: u64 = *input21.add(3);
        fproduct_sum_scalar_multiplication_(output, input as *const u64, input2i_3);
        fmul_shift_reduce(input);
    }
    i = 4;
    input2i = *input21.add(i as usize);
    fproduct_sum_scalar_multiplication_(output, input as *const u64, input2i);
    }
}

#[inline(always)]
unsafe fn fmul_fmul(output: *mut u64, input: *const u64, input21: *const u64) {
    unsafe {
    let mut tmp: [u64; 5] = [*input.add(0), *input.add(1), *input.add(2), *input.add(3), *input.add(4)];
    {
        let b4: u128;
        let b0: u128;
        let b4_: u128;
        let b0_: u128;
        let i0: u64;
        let i1: u64;
        let i0_: u64;
        let i1_: u64;
        let mut t: [u128; 5] = [0u128; 5];
        fmul_mul_shift_reduce_(t.as_mut_ptr(), tmp.as_mut_ptr(), input21);
        fproduct_carry_wide_(t.as_mut_ptr());
        b4 = t[4];
        b0 = t[0];
        b4_ = b4 & (0x7ffffffffffffu64 as u128);
        b0_ = b0.wrapping_add((19u64 as u128).wrapping_mul(((b4 >> 51) as u64) as u128));
        t[4] = b4_;
        t[0] = b0_;
        fproduct_copy_from_wide_(output, t.as_ptr());
        i0 = *output.add(0);
        i1 = *output.add(1);
        i0_ = i0 & 0x7ffffffffffffu64;
        i1_ = i1.wrapping_add(i0 >> 51);
        *output.add(0) = i0_;
        *output.add(1) = i1_;
    }
    }
}

#[inline(always)]
unsafe fn fsquare_fsquare__(tmp: *mut u128, output: *const u64) {
    unsafe {
    let r0: u64 = *output.add(0);
    let r1: u64 = *output.add(1);
    let r2: u64 = *output.add(2);
    let r3: u64 = *output.add(3);
    let r4: u64 = *output.add(4);
    let d0: u64 = r0.wrapping_mul(2);
    let d1: u64 = r1.wrapping_mul(2);
    let d2: u64 = r2.wrapping_mul(2).wrapping_mul(19);
    let d419: u64 = r4.wrapping_mul(19);
    let d4: u64 = d419.wrapping_mul(2);
    let s0: u128 = ((r0 as u128).wrapping_mul(r0 as u128))
        .wrapping_add((d4 as u128).wrapping_mul(r1 as u128))
        .wrapping_add((d2 as u128).wrapping_mul(r3 as u128));
    let s1: u128 = ((d0 as u128).wrapping_mul(r1 as u128))
        .wrapping_add((d4 as u128).wrapping_mul(r2 as u128))
        .wrapping_add((r3.wrapping_mul(19) as u128).wrapping_mul(r3 as u128));
    let s2: u128 = ((d0 as u128).wrapping_mul(r2 as u128))
        .wrapping_add((r1 as u128).wrapping_mul(r1 as u128))
        .wrapping_add((d4 as u128).wrapping_mul(r3 as u128));
    let s3: u128 = ((d0 as u128).wrapping_mul(r3 as u128))
        .wrapping_add((d1 as u128).wrapping_mul(r2 as u128))
        .wrapping_add((r4 as u128).wrapping_mul(d419 as u128));
    let s4: u128 = ((d0 as u128).wrapping_mul(r4 as u128))
        .wrapping_add((d1 as u128).wrapping_mul(r3 as u128))
        .wrapping_add((r2 as u128).wrapping_mul(r2 as u128));
    *tmp.add(0) = s0;
    *tmp.add(1) = s1;
    *tmp.add(2) = s2;
    *tmp.add(3) = s3;
    *tmp.add(4) = s4;
    }
}

#[inline(always)]
unsafe fn fsquare_fsquare_(tmp: *mut u128, output: *mut u64) {
    unsafe {
    let b4: u128;
    let b0: u128;
    let b4_: u128;
    let b0_: u128;
    let i0: u64;
    let i1: u64;
    let i0_: u64;
    let i1_: u64;
    fsquare_fsquare__(tmp, output as *const u64);
    fproduct_carry_wide_(tmp);
    b4 = *tmp.add(4);
    b0 = *tmp.add(0);
    b4_ = b4 & (0x7ffffffffffffu64 as u128);
    b0_ = b0.wrapping_add((19u64 as u128).wrapping_mul(((b4 >> 51) as u64) as u128));
    *tmp.add(4) = b4_;
    *tmp.add(0) = b0_;
    fproduct_copy_from_wide_(output, tmp as *const u128);
    i0 = *output.add(0);
    i1 = *output.add(1);
    i0_ = i0 & 0x7ffffffffffffu64;
    i1_ = i1.wrapping_add(i0 >> 51);
    *output.add(0) = i0_;
    *output.add(1) = i1_;
    }
}

#[inline(always)]
unsafe fn fsquare_fsquare_times_(output: *mut u64, tmp: *mut u128, count1: u32) {
    unsafe {
    let mut i: u32;
    fsquare_fsquare_(tmp, output);
    i = 1;
    while i < count1 {
        fsquare_fsquare_(tmp, output);
        i += 1;
    }
    }
}

#[inline(always)]
unsafe fn fsquare_fsquare_times(output: *mut u64, input: *const u64, count1: u32) {
    unsafe {
    let mut t: [u128; 5] = [0u128; 5];
    copy_u64(output, input, 5);
    fsquare_fsquare_times_(output, t.as_mut_ptr(), count1);
    }
}

#[inline(always)]
unsafe fn fsquare_fsquare_times_inplace(output: *mut u64, count1: u32) {
    unsafe {
    let mut t: [u128; 5] = [0u128; 5];
    fsquare_fsquare_times_(output, t.as_mut_ptr(), count1);
    }
}

#[inline(always)]
unsafe fn crecip_crecip(out: *mut u64, z: *const u64) {
    unsafe {
    let mut buf: [u64; 20] = [0u64; 20];
    let a0: *mut u64 = buf.as_mut_ptr();
    let t00: *mut u64 = buf.as_mut_ptr().add(5);
    let b0: *mut u64 = buf.as_mut_ptr().add(10);
    let t01: *mut u64;
    let b1: *mut u64;
    let c0: *mut u64;
    let a: *mut u64;
    let t0: *mut u64;
    let b: *mut u64;
    let c: *mut u64;
    fsquare_fsquare_times(a0, z, 1);
    fsquare_fsquare_times(t00, a0 as *const u64, 2);
    fmul_fmul(b0, t00 as *const u64, z);
    fmul_fmul(a0, b0 as *const u64, a0 as *const u64);
    fsquare_fsquare_times(t00, a0 as *const u64, 1);
    fmul_fmul(b0, t00 as *const u64, b0 as *const u64);
    fsquare_fsquare_times(t00, b0 as *const u64, 5);
    t01 = buf.as_mut_ptr().add(5);
    b1 = buf.as_mut_ptr().add(10);
    c0 = buf.as_mut_ptr().add(15);
    fmul_fmul(b1, t01 as *const u64, b1 as *const u64);
    fsquare_fsquare_times(t01, b1 as *const u64, 10);
    fmul_fmul(c0, t01 as *const u64, b1 as *const u64);
    fsquare_fsquare_times(t01, c0 as *const u64, 20);
    fmul_fmul(t01, t01 as *const u64, c0 as *const u64);
    fsquare_fsquare_times_inplace(t01, 10);
    fmul_fmul(b1, t01 as *const u64, b1 as *const u64);
    fsquare_fsquare_times(t01, b1 as *const u64, 50);
    a = buf.as_mut_ptr();
    t0 = buf.as_mut_ptr().add(5);
    b = buf.as_mut_ptr().add(10);
    c = buf.as_mut_ptr().add(15);
    fmul_fmul(c, t0 as *const u64, b as *const u64);
    fsquare_fsquare_times(t0, c as *const u64, 100);
    fmul_fmul(t0, t0 as *const u64, c as *const u64);
    fsquare_fsquare_times_inplace(t0, 50);
    fmul_fmul(t0, t0 as *const u64, b as *const u64);
    fsquare_fsquare_times_inplace(t0, 5);
    fmul_fmul(out, t0 as *const u64, a as *const u64);
    }
}

#[inline(always)]
unsafe fn fsum(a: *mut u64, b: *const u64) {
    unsafe {
    *a.add(0) = (*a.add(0)).wrapping_add(*b.add(0));
    *a.add(1) = (*a.add(1)).wrapping_add(*b.add(1));
    *a.add(2) = (*a.add(2)).wrapping_add(*b.add(2));
    *a.add(3) = (*a.add(3)).wrapping_add(*b.add(3));
    *a.add(4) = (*a.add(4)).wrapping_add(*b.add(4));
    }
}

#[inline(always)]
unsafe fn fdifference(a: *mut u64, b: *const u64) {
    unsafe {
    let mut tmp: [u64; 5] = [0u64; 5];
    let b0v: u64;
    let b1v: u64;
    let b2v: u64;
    let b3v: u64;
    let b4v: u64;
    copy_u64(tmp.as_mut_ptr(), b, 5);
    b0v = tmp[0];
    b1v = tmp[1];
    b2v = tmp[2];
    b3v = tmp[3];
    b4v = tmp[4];
    tmp[0] = b0v.wrapping_add(0x3fffffffffff68u64);
    tmp[1] = b1v.wrapping_add(0x3ffffffffffff8u64);
    tmp[2] = b2v.wrapping_add(0x3ffffffffffff8u64);
    tmp[3] = b3v.wrapping_add(0x3ffffffffffff8u64);
    tmp[4] = b4v.wrapping_add(0x3ffffffffffff8u64);
    {
        let xi: u64 = *a.add(0);
        let yi: u64 = tmp[0];
        *a.add(0) = yi.wrapping_sub(xi);
    }
    {
        let xi: u64 = *a.add(1);
        let yi: u64 = tmp[1];
        *a.add(1) = yi.wrapping_sub(xi);
    }
    {
        let xi: u64 = *a.add(2);
        let yi: u64 = tmp[2];
        *a.add(2) = yi.wrapping_sub(xi);
    }
    {
        let xi: u64 = *a.add(3);
        let yi: u64 = tmp[3];
        *a.add(3) = yi.wrapping_sub(xi);
    }
    {
        let xi: u64 = *a.add(4);
        let yi: u64 = tmp[4];
        *a.add(4) = yi.wrapping_sub(xi);
    }
    }
}

#[inline(always)]
unsafe fn fscalar(output: *mut u64, b: *const u64, s: u64) {
    unsafe {
    let mut tmp: [u128; 5] = [0u128; 5];
    let b4: u128;
    let b0: u128;
    let b4_: u128;
    let b0_: u128;
    {
        let xi: u64 = *b.add(0);
        tmp[0] = (xi as u128).wrapping_mul(s as u128);
    }
    {
        let xi: u64 = *b.add(1);
        tmp[1] = (xi as u128).wrapping_mul(s as u128);
    }
    {
        let xi: u64 = *b.add(2);
        tmp[2] = (xi as u128).wrapping_mul(s as u128);
    }
    {
        let xi: u64 = *b.add(3);
        tmp[3] = (xi as u128).wrapping_mul(s as u128);
    }
    {
        let xi: u64 = *b.add(4);
        tmp[4] = (xi as u128).wrapping_mul(s as u128);
    }
    fproduct_carry_wide_(tmp.as_mut_ptr());
    b4 = tmp[4];
    b0 = tmp[0];
    b4_ = b4 & (0x7ffffffffffffu64 as u128);
    b0_ = b0.wrapping_add((19u64 as u128).wrapping_mul(((b4 >> 51) as u64) as u128));
    tmp[4] = b4_;
    tmp[0] = b0_;
    fproduct_copy_from_wide_(output, tmp.as_ptr());
    }
}

#[inline(always)]
unsafe fn fmul(output: *mut u64, a: *const u64, b: *const u64) {
    unsafe {
    fmul_fmul(output, a, b);
    }
}

#[inline(always)]
unsafe fn crecip(output: *mut u64, input: *const u64) {
    unsafe {
    crecip_crecip(output, input);
    }
}

#[inline(always)]
unsafe fn point_swap_conditional_step(a: *mut u64, b: *mut u64, swap1: u64, ctr: u32) {
    unsafe {
    let i: u32 = ctr.wrapping_sub(1);
    let ai: u64 = *a.add(i as usize);
    let bi: u64 = *b.add(i as usize);
    let x: u64 = swap1 & (ai ^ bi);
    let ai1: u64 = ai ^ x;
    let bi1: u64 = bi ^ x;
    *a.add(i as usize) = ai1;
    *b.add(i as usize) = bi1;
    }
}

#[inline(always)]
unsafe fn point_swap_conditional5(a: *mut u64, b: *mut u64, swap1: u64) {
    unsafe {
    point_swap_conditional_step(a, b, swap1, 5);
    point_swap_conditional_step(a, b, swap1, 4);
    point_swap_conditional_step(a, b, swap1, 3);
    point_swap_conditional_step(a, b, swap1, 2);
    point_swap_conditional_step(a, b, swap1, 1);
    }
}

#[inline(always)]
unsafe fn point_swap_conditional(a: *mut u64, b: *mut u64, iswap: u64) {
    unsafe {
    let swap1: u64 = (0u64).wrapping_sub(iswap);
    point_swap_conditional5(a, b, swap1);
    point_swap_conditional5(a.add(5), b.add(5), swap1);
    }
}

#[inline(always)]
unsafe fn point_copy(output: *mut u64, input: *const u64) {
    unsafe {
    copy_u64(output, input, 5);
    copy_u64(output.add(5), input.add(5), 5);
    }
}

#[inline(always)]
unsafe fn addanddouble_fmonty(
    pp: *mut u64,
    ppq: *mut u64,
    p: *mut u64,
    pq: *mut u64,
    qmqp: *const u64,
) {
    unsafe {
    let qx: *const u64 = qmqp;
    let x2: *mut u64 = pp;
    let z2: *mut u64 = pp.add(5);
    let x3: *mut u64 = ppq;
    let z3: *mut u64 = ppq.add(5);
    let x: *mut u64 = p;
    let z: *mut u64 = p.add(5);
    let xprime: *mut u64 = pq;
    let zprime: *mut u64 = pq.add(5);
    let mut buf: [u64; 40] = [0u64; 40];
    let origx: *mut u64 = buf.as_mut_ptr();
    let origxprime0: *mut u64 = buf.as_mut_ptr().add(5);
    let xxprime0: *mut u64;
    let zzprime0: *mut u64;
    let origxprime: *mut u64;
    xxprime0 = buf.as_mut_ptr().add(25);
    zzprime0 = buf.as_mut_ptr().add(30);
    copy_u64(origx, x as *const u64, 5);
    fsum(x, z as *const u64);
    fdifference(z, origx as *const u64);
    copy_u64(origxprime0, xprime as *const u64, 5);
    fsum(xprime, zprime as *const u64);
    fdifference(zprime, origxprime0 as *const u64);
    fmul(xxprime0, xprime as *const u64, z as *const u64);
    fmul(zzprime0, x as *const u64, zprime as *const u64);
    origxprime = buf.as_mut_ptr().add(5);
    {
        let xx0: *mut u64;
        let zz0: *mut u64;
        let xxprime: *mut u64;
        let zzprime: *mut u64;
        let zzzprime: *mut u64;
        xx0 = buf.as_mut_ptr().add(15);
        zz0 = buf.as_mut_ptr().add(20);
        xxprime = buf.as_mut_ptr().add(25);
        zzprime = buf.as_mut_ptr().add(30);
        zzzprime = buf.as_mut_ptr().add(35);
        copy_u64(origxprime, xxprime as *const u64, 5);
        fsum(xxprime, zzprime as *const u64);
        fdifference(zzprime, origxprime as *const u64);
        fsquare_fsquare_times(x3, xxprime as *const u64, 1);
        fsquare_fsquare_times(zzzprime, zzprime as *const u64, 1);
        fmul(z3, zzzprime as *const u64, qx);
        fsquare_fsquare_times(xx0, x as *const u64, 1);
        fsquare_fsquare_times(zz0, z as *const u64, 1);
        {
            let zzz: *mut u64;
            let xx: *mut u64;
            let zz: *mut u64;
            let scalar: u64;
            zzz = buf.as_mut_ptr().add(10);
            xx = buf.as_mut_ptr().add(15);
            zz = buf.as_mut_ptr().add(20);
            fmul(x2, xx as *const u64, zz as *const u64);
            fdifference(zz, xx as *const u64);
            scalar = 121665u64;
            fscalar(zzz, zz as *const u64, scalar);
            fsum(zzz, xx as *const u64);
            fmul(z2, zzz as *const u64, zz as *const u64);
        }
    }
    }
}

#[inline(always)]
unsafe fn ladder_smallloop_cmult_small_loop_step(
    nq: *mut u64,
    nqpq: *mut u64,
    nq2: *mut u64,
    nqpq2: *mut u64,
    q: *const u64,
    byt: u8,
) {
    unsafe {
    let bit0: u64 = (byt >> 7) as u64;
    let bit: u64;
    point_swap_conditional(nq, nqpq, bit0);
    addanddouble_fmonty(nq2, nqpq2, nq, nqpq, q);
    bit = (byt >> 7) as u64;
    point_swap_conditional(nq2, nqpq2, bit);
    }
}

#[inline(always)]
unsafe fn ladder_smallloop_cmult_small_loop_double_step(
    nq: *mut u64,
    nqpq: *mut u64,
    nq2: *mut u64,
    nqpq2: *mut u64,
    q: *const u64,
    byt: u8,
) {
    unsafe {
    let byt1: u8;
    ladder_smallloop_cmult_small_loop_step(nq, nqpq, nq2, nqpq2, q, byt);
    byt1 = byt << 1;
    ladder_smallloop_cmult_small_loop_step(nq2, nqpq2, nq, nqpq, q, byt1);
    }
}

#[inline(always)]
unsafe fn ladder_smallloop_cmult_small_loop(
    nq: *mut u64,
    nqpq: *mut u64,
    nq2: *mut u64,
    nqpq2: *mut u64,
    q: *const u64,
    byt: u8,
    mut i: u32,
) {
    unsafe {
    let mut byt_local: u8 = byt;
    while i != 0 {
        i -= 1;
        ladder_smallloop_cmult_small_loop_double_step(nq, nqpq, nq2, nqpq2, q, byt_local);
        byt_local = byt_local << 2;
    }
    }
}

#[inline(always)]
unsafe fn ladder_bigloop_cmult_big_loop(
    n1: *const u8,
    nq: *mut u64,
    nqpq: *mut u64,
    nq2: *mut u64,
    nqpq2: *mut u64,
    q: *const u64,
    mut i: u32,
) {
    unsafe {
    while i != 0 {
        i -= 1;
        let byte: u8 = *n1.add(i as usize);
        ladder_smallloop_cmult_small_loop(nq, nqpq, nq2, nqpq2, q, byte, 4);
    }
    }
}

#[inline(always)]
unsafe fn ladder_cmult(result: *mut u64, n1: *const u8, q: *const u64) {
    unsafe {
    let mut point_buf: [u64; 40] = [0u64; 40];
    let nq: *mut u64 = point_buf.as_mut_ptr();
    let nqpq: *mut u64 = point_buf.as_mut_ptr().add(10);
    let nq2: *mut u64 = point_buf.as_mut_ptr().add(20);
    let nqpq2: *mut u64 = point_buf.as_mut_ptr().add(30);
    point_copy(nqpq, q);
    *nq.add(0) = 1;
    ladder_bigloop_cmult_big_loop(n1, nq, nqpq, nq2, nqpq2, q, 32);
    point_copy(result, nq as *const u64);
    }
}

#[inline(always)]
unsafe fn format_fexpand(output: *mut u64, input: *const u8) {
    unsafe {
    let x00: *const u8 = input.add(6);
    let x01: *const u8 = input.add(12);
    let x02: *const u8 = input.add(19);
    let x0: *const u8 = input.add(24);
    let i0: u64;
    let i1: u64;
    let i2: u64;
    let i3: u64;
    let i4: u64;
    let output0: u64;
    let output1: u64;
    let output2: u64;
    let output3: u64;
    let output4: u64;
    i0 = get_unaligned_le64(input);
    i1 = get_unaligned_le64(x00);
    i2 = get_unaligned_le64(x01);
    i3 = get_unaligned_le64(x02);
    i4 = get_unaligned_le64(x0);
    output0 = i0 & 0x7ffffffffffffu64;
    output1 = (i1 >> 3) & 0x7ffffffffffffu64;
    output2 = (i2 >> 6) & 0x7ffffffffffffu64;
    output3 = (i3 >> 1) & 0x7ffffffffffffu64;
    output4 = (i4 >> 12) & 0x7ffffffffffffu64;
    *output.add(0) = output0;
    *output.add(1) = output1;
    *output.add(2) = output2;
    *output.add(3) = output3;
    *output.add(4) = output4;
    }
}

#[inline(always)]
unsafe fn format_fcontract_first_carry_pass(input: *mut u64) {
    unsafe {
    let t0: u64 = *input.add(0);
    let t1: u64 = *input.add(1);
    let t2: u64 = *input.add(2);
    let t3: u64 = *input.add(3);
    let t4: u64 = *input.add(4);
    let t1_: u64 = t1.wrapping_add(t0 >> 51);
    let t0_: u64 = t0 & 0x7ffffffffffffu64;
    let t2_: u64 = t2.wrapping_add(t1_ >> 51);
    let t1__: u64 = t1_ & 0x7ffffffffffffu64;
    let t3_: u64 = t3.wrapping_add(t2_ >> 51);
    let t2__: u64 = t2_ & 0x7ffffffffffffu64;
    let t4_: u64 = t4.wrapping_add(t3_ >> 51);
    let t3__: u64 = t3_ & 0x7ffffffffffffu64;
    *input.add(0) = t0_;
    *input.add(1) = t1__;
    *input.add(2) = t2__;
    *input.add(3) = t3__;
    *input.add(4) = t4_;
    }
}

#[inline(always)]
unsafe fn format_fcontract_first_carry_full(input: *mut u64) {
    unsafe {
    format_fcontract_first_carry_pass(input);
    modulo_carry_top(input);
    }
}

#[inline(always)]
unsafe fn format_fcontract_second_carry_pass(input: *mut u64) {
    unsafe {
    let t0: u64 = *input.add(0);
    let t1: u64 = *input.add(1);
    let t2: u64 = *input.add(2);
    let t3: u64 = *input.add(3);
    let t4: u64 = *input.add(4);
    let t1_: u64 = t1.wrapping_add(t0 >> 51);
    let t0_: u64 = t0 & 0x7ffffffffffffu64;
    let t2_: u64 = t2.wrapping_add(t1_ >> 51);
    let t1__: u64 = t1_ & 0x7ffffffffffffu64;
    let t3_: u64 = t3.wrapping_add(t2_ >> 51);
    let t2__: u64 = t2_ & 0x7ffffffffffffu64;
    let t4_: u64 = t4.wrapping_add(t3_ >> 51);
    let t3__: u64 = t3_ & 0x7ffffffffffffu64;
    *input.add(0) = t0_;
    *input.add(1) = t1__;
    *input.add(2) = t2__;
    *input.add(3) = t3__;
    *input.add(4) = t4_;
    }
}

#[inline(always)]
unsafe fn format_fcontract_second_carry_full(input: *mut u64) {
    unsafe {
    let i0: u64;
    let i1: u64;
    let i0_: u64;
    let i1_: u64;
    format_fcontract_second_carry_pass(input);
    modulo_carry_top(input);
    i0 = *input.add(0);
    i1 = *input.add(1);
    i0_ = i0 & 0x7ffffffffffffu64;
    i1_ = i1.wrapping_add(i0 >> 51);
    *input.add(0) = i0_;
    *input.add(1) = i1_;
    }
}

#[inline(always)]
unsafe fn format_fcontract_trim(input: *mut u64) {
    unsafe {
    let a0: u64 = *input.add(0);
    let a1: u64 = *input.add(1);
    let a2: u64 = *input.add(2);
    let a3: u64 = *input.add(3);
    let a4: u64 = *input.add(4);
    let mask0: u64 = u64_gte_mask(a0, 0x7ffffffffffedu64);
    let mask1: u64 = u64_eq_mask(a1, 0x7ffffffffffffu64);
    let mask2: u64 = u64_eq_mask(a2, 0x7ffffffffffffu64);
    let mask3: u64 = u64_eq_mask(a3, 0x7ffffffffffffu64);
    let mask4: u64 = u64_eq_mask(a4, 0x7ffffffffffffu64);
    let mask: u64 = (((mask0 & mask1) & mask2) & mask3) & mask4;
    let a0_: u64 = a0.wrapping_sub(0x7ffffffffffedu64 & mask);
    let a1_: u64 = a1.wrapping_sub(0x7ffffffffffffu64 & mask);
    let a2_: u64 = a2.wrapping_sub(0x7ffffffffffffu64 & mask);
    let a3_: u64 = a3.wrapping_sub(0x7ffffffffffffu64 & mask);
    let a4_: u64 = a4.wrapping_sub(0x7ffffffffffffu64 & mask);
    *input.add(0) = a0_;
    *input.add(1) = a1_;
    *input.add(2) = a2_;
    *input.add(3) = a3_;
    *input.add(4) = a4_;
    }
}

#[inline(always)]
unsafe fn format_fcontract_store(output: *mut u8, input: *const u64) {
    unsafe {
    let t0: u64 = *input.add(0);
    let t1: u64 = *input.add(1);
    let t2: u64 = *input.add(2);
    let t3: u64 = *input.add(3);
    let t4: u64 = *input.add(4);
    let o0: u64 = (t1 << 51) | t0;
    let o1: u64 = (t2 << 38) | (t1 >> 13);
    let o2: u64 = (t3 << 25) | (t2 >> 26);
    let o3: u64 = (t4 << 12) | (t3 >> 39);
    let b0: *mut u8 = output;
    let b1: *mut u8 = output.add(8);
    let b2: *mut u8 = output.add(16);
    let b3: *mut u8 = output.add(24);
    put_unaligned_le64(o0, b0);
    put_unaligned_le64(o1, b1);
    put_unaligned_le64(o2, b2);
    put_unaligned_le64(o3, b3);
    }
}

#[inline(always)]
unsafe fn format_fcontract(output: *mut u8, input: *mut u64) {
    unsafe {
    format_fcontract_first_carry_full(input);
    format_fcontract_second_carry_full(input);
    format_fcontract_trim(input);
    format_fcontract_store(output, input as *const u64);
    }
}

#[inline(always)]
unsafe fn format_scalar_of_point(scalar: *mut u8, point: *const u64) {
    unsafe {
    let x: *const u64 = point;
    let z: *const u64 = point.add(5);
    let mut buf: AlignedU64x10 = AlignedU64x10([0u64; 10]);
    let zmone: *mut u64 = buf.0.as_mut_ptr();
    let sc: *mut u64 = buf.0.as_mut_ptr().add(5);
    crecip(zmone, z);
    fmul(sc, x, zmone as *const u64);
    format_fcontract(scalar, sc);
    }
}

/// Compute the generic HACL64 Curve25519 scalar multiplication.
#[no_mangle]
pub unsafe extern "C" fn curve25519_generic(
    mypublic: *mut u8,
    secret: *const u8,
    basepoint: *const u8,
) {
    unsafe {
    let mut buf0: AlignedU64x10 = AlignedU64x10([0u64; 10]);
    let x0: *mut u64 = buf0.0.as_mut_ptr();
    let z: *mut u64 = buf0.0.as_mut_ptr().add(5);
    let q: *mut u64;
    format_fexpand(x0, basepoint);
    *z.add(0) = 1;
    q = buf0.0.as_mut_ptr();
    {
        let mut e: AlignedU8x32 = AlignedU8x32([0u8; 32]);
        let scalar: *mut u8;
        memcpy_u8(e.0.as_mut_ptr(), secret, 32);
        curve25519_clamp_secret(e.0.as_mut_ptr());
        scalar = e.0.as_mut_ptr();
        {
            let mut buf: [u64; 15] = [0u64; 15];
            let nq: *mut u64 = buf.as_mut_ptr();
            let x: *mut u64 = nq;
            *x.add(0) = 1;
            ladder_cmult(nq, scalar as *const u8, q as *const u64);
            format_scalar_of_point(mypublic, nq as *const u64);
            memzero_explicit_u8(
                buf.as_mut_ptr() as *mut u8,
                core::mem::size_of::<[u64; 15]>(),
            );
        }
        memzero_explicit_u8(e.0.as_mut_ptr(), 32);
    }
    memzero_explicit_u8(
        buf0.0.as_mut_ptr() as *mut u8,
        core::mem::size_of::<[u64; 10]>(),
    );
    }
}

// SPDX-License-Identifier: GPL-2.0 OR MIT
//! Strict pure-Rust migration of `lib/crypto/poly1305-donna64.c`.
//!
//! This is the 64-bit generic Poly1305 core backend using 44-bit limbs and
//! `u128` products. Architecture acceleration is outside this generic unit.

use kernel::ffi::{c_uint, c_void};
use kernel::prelude::*;

const POLY1305_BLOCK_SIZE: usize = 16;
const POLY1305_DIGEST_SIZE: usize = 16;
const MASK44: u64 = 0x0000_0fff_ffff_ffff;
const MASK42: u64 = 0x0000_03ff_ffff_ffff;

/// 64-bit-limb view of C `struct poly1305_key` (24 bytes, 8-byte aligned).
#[repr(C, align(8))]
#[derive(Copy, Clone)]
pub struct Poly1305Key64 {
    r64: [u64; 3],
}

/// C `struct poly1305_core_key` for the 64-bit backend.
#[repr(C)]
#[derive(Copy, Clone)]
pub struct Poly1305CoreKey64 {
    key: Poly1305Key64,
    precomputed_s: Poly1305Key64,
}

/// 64-bit-limb view of C `struct poly1305_state` (24 bytes, 8-byte aligned).
#[repr(C, align(8))]
#[derive(Copy, Clone)]
pub struct Poly1305State64 {
    h64: [u64; 3],
}

impl Poly1305State64 {
    const fn zeroed() -> Self {
        Self { h64: [0; 3] }
    }
}

const _: () = assert!(core::mem::size_of::<Poly1305Key64>() == 24);
const _: () = assert!(core::mem::align_of::<Poly1305Key64>() == 8);
const _: () = assert!(core::mem::size_of::<Poly1305CoreKey64>() == 48);
const _: () = assert!(core::mem::size_of::<Poly1305State64>() == 24);
const _: () = assert!(core::mem::align_of::<Poly1305State64>() == 8);

#[inline(always)]
unsafe fn get_unaligned_le64(ptr: *const u8) -> u64 {
    let mut bytes = [0u8; 8];
    unsafe { core::ptr::copy_nonoverlapping(ptr, bytes.as_mut_ptr(), 8) };
    u64::from_le_bytes(bytes)
}

#[inline(always)]
unsafe fn put_unaligned_le64(ptr: *mut u8, value: u64) {
    let bytes = value.to_le_bytes();
    unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, 8) };
}

/// Set up the 64-bit Poly1305 core key exactly as upstream.
///
/// # Safety
/// `key` must be writable and `raw_key` readable for 16 bytes.
#[no_mangle]
pub unsafe extern "C" fn poly1305_core_setkey(key: *mut Poly1305CoreKey64, raw_key: *const u8) {
    unsafe {
        let t0 = get_unaligned_le64(raw_key);
        let t1 = get_unaligned_le64(raw_key.add(8));

        (*key).key.r64[0] = t0 & 0x0000_0ffc_0fff_ffff;
        (*key).key.r64[1] = ((t0 >> 44) | (t1 << 20)) & 0x0000_0fff_ffc0_ffff;
        (*key).key.r64[2] = (t1 >> 24) & 0x0000_000f_ffff_fc0f;

        (*key).precomputed_s.r64[0] = (*key).key.r64[1].wrapping_mul(20);
        (*key).precomputed_s.r64[1] = (*key).key.r64[2].wrapping_mul(20);
    }
}
kernel::export_c_symbol!(poly1305_core_setkey);

/// Process whole Poly1305 blocks exactly as upstream.
///
/// # Safety
/// `state`, `key`, and `src` must satisfy the upstream core-backend contract.
/// `src` must be readable for `nblocks * POLY1305_BLOCK_SIZE` bytes.
#[no_mangle]
pub unsafe extern "C" fn poly1305_core_blocks(
    state: *mut Poly1305State64,
    key: *const Poly1305CoreKey64,
    src: *const c_void,
    nblocks: c_uint,
    hibit: u32,
) {
    if nblocks == 0 {
        return;
    }

    unsafe {
        let mut input = src.cast::<u8>();
        let hibit64 = (hibit as u64) << 40;

        let r0 = (*key).key.r64[0];
        let r1 = (*key).key.r64[1];
        let r2 = (*key).key.r64[2];

        let mut h0 = (*state).h64[0];
        let mut h1 = (*state).h64[1];
        let mut h2 = (*state).h64[2];

        let s1 = (*key).precomputed_s.r64[0];
        let s2 = (*key).precomputed_s.r64[1];

        let mut remaining = nblocks;
        loop {
            let t0 = get_unaligned_le64(input);
            let t1 = get_unaligned_le64(input.add(8));

            h0 = h0.wrapping_add(t0 & MASK44);
            h1 = h1.wrapping_add(((t0 >> 44) | (t1 << 20)) & MASK44);
            h2 = h2.wrapping_add(((t1 >> 24) & MASK42) | hibit64);

            let mut d0 = (h0 as u128) * (r0 as u128);
            d0 += (h1 as u128) * (s2 as u128);
            d0 += (h2 as u128) * (s1 as u128);

            let mut d1 = (h0 as u128) * (r1 as u128);
            d1 += (h1 as u128) * (r0 as u128);
            d1 += (h2 as u128) * (s2 as u128);

            let mut d2 = (h0 as u128) * (r2 as u128);
            d2 += (h1 as u128) * (r1 as u128);
            d2 += (h2 as u128) * (r0 as u128);

            let mut c = (d0 >> 44) as u64;
            h0 = (d0 as u64) & MASK44;
            d1 += c as u128;
            c = (d1 >> 44) as u64;
            h1 = (d1 as u64) & MASK44;
            d2 += c as u128;
            c = (d2 >> 42) as u64;
            h2 = (d2 as u64) & MASK42;
            h0 = h0.wrapping_add(c.wrapping_mul(5));
            c = h0 >> 44;
            h0 &= MASK44;
            h1 = h1.wrapping_add(c);

            input = input.add(POLY1305_BLOCK_SIZE);
            remaining -= 1;
            if remaining == 0 {
                break;
            }
        }

        (*state).h64[0] = h0;
        (*state).h64[1] = h1;
        (*state).h64[2] = h2;
    }
}
kernel::export_c_symbol!(poly1305_core_blocks);

/// Emit a Poly1305 hash or MAC exactly as upstream.
///
/// # Safety
/// `state` must be valid, `nonce` must be null or point to four `u32` values,
/// and `dst` must be writable for 16 bytes.
#[no_mangle]
pub unsafe extern "C" fn poly1305_core_emit(
    state: *const Poly1305State64,
    nonce: *const u32,
    dst: *mut c_void,
) {
    unsafe {
        let mac = dst.cast::<u8>();
        let mut h0 = (*state).h64[0];
        let mut h1 = (*state).h64[1];
        let mut h2 = (*state).h64[2];

        let mut c = h1 >> 44;
        h1 &= MASK44;
        h2 = h2.wrapping_add(c);
        c = h2 >> 42;
        h2 &= MASK42;
        h0 = h0.wrapping_add(c.wrapping_mul(5));
        c = h0 >> 44;
        h0 &= MASK44;
        h1 = h1.wrapping_add(c);
        c = h1 >> 44;
        h1 &= MASK44;
        h2 = h2.wrapping_add(c);
        c = h2 >> 42;
        h2 &= MASK42;
        h0 = h0.wrapping_add(c.wrapping_mul(5));
        c = h0 >> 44;
        h0 &= MASK44;
        h1 = h1.wrapping_add(c);

        let mut g0 = h0.wrapping_add(5);
        c = g0 >> 44;
        g0 &= MASK44;
        let mut g1 = h1.wrapping_add(c);
        c = g1 >> 44;
        g1 &= MASK44;
        let mut g2 = h2.wrapping_add(c).wrapping_sub(1u64 << 42);

        c = (g2 >> 63).wrapping_sub(1);
        g0 &= c;
        g1 &= c;
        g2 &= c;
        c = !c;
        h0 = (h0 & c) | g0;
        h1 = (h1 & c) | g1;
        h2 = (h2 & c) | g2;

        if !nonce.is_null() {
            let t0 = ((*nonce.add(1) as u64) << 32) | (*nonce as u64);
            let t1 = ((*nonce.add(3) as u64) << 32) | (*nonce.add(2) as u64);

            h0 = h0.wrapping_add(t0 & MASK44);
            c = h0 >> 44;
            h0 &= MASK44;
            h1 = h1.wrapping_add((((t0 >> 44) | (t1 << 20)) & MASK44).wrapping_add(c));
            c = h1 >> 44;
            h1 &= MASK44;
            h2 = h2.wrapping_add(((t1 >> 24) & MASK42).wrapping_add(c));
            h2 &= MASK42;
        }

        h0 |= h1 << 44;
        h1 = (h1 >> 20) | (h2 << 24);

        put_unaligned_le64(mac, h0);
        put_unaligned_le64(mac.add(8), h1);
    }
}
kernel::export_c_symbol!(poly1305_core_emit);

#[kunit_tests(rust_poly1305_donna64)]
mod tests {
    use super::*;

    const KEY: [u8; 32] = [
        0x85, 0xd6, 0xbe, 0x78, 0x57, 0x55, 0x6d, 0x33,
        0x7f, 0x44, 0x52, 0xfe, 0x42, 0xd5, 0x06, 0xa8,
        0x01, 0x03, 0x80, 0x8a, 0xfb, 0x0d, 0xb2, 0xfd,
        0x4a, 0xbf, 0xf6, 0xaf, 0x41, 0x49, 0xf5, 0x1b,
    ];
    const MSG_HEAD: [u8; 32] = *b"Cryptographic Forum Research Gro";
    const FINAL_BLOCK: [u8; 16] = [
        0x75, 0x70, 0x01, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ];

    unsafe fn run_core(nonce: *const u32, out: *mut u8) {
        unsafe {
            let mut key = Poly1305CoreKey64 {
                key: Poly1305Key64 { r64: [0; 3] },
                precomputed_s: Poly1305Key64 { r64: [0; 3] },
            };
            let mut state = Poly1305State64::zeroed();
            poly1305_core_setkey(&mut key, KEY.as_ptr());
            poly1305_core_blocks(&mut state, &key, MSG_HEAD.as_ptr().cast(), 2, 1);
            poly1305_core_blocks(&mut state, &key, FINAL_BLOCK.as_ptr().cast(), 1, 0);
            poly1305_core_emit(&state, nonce, out.cast());
        }
    }

    #[test]
    fn rfc7539_core_vector_with_nonce() {
        let mut tag = [0u8; POLY1305_DIGEST_SIZE];
        let nonce = [
            u32::from_le_bytes([KEY[16], KEY[17], KEY[18], KEY[19]]),
            u32::from_le_bytes([KEY[20], KEY[21], KEY[22], KEY[23]]),
            u32::from_le_bytes([KEY[24], KEY[25], KEY[26], KEY[27]]),
            u32::from_le_bytes([KEY[28], KEY[29], KEY[30], KEY[31]]),
        ];
        unsafe { run_core(nonce.as_ptr(), tag.as_mut_ptr()) };
        assert_eq!(
            tag,
            [
                0xa8, 0x06, 0x1d, 0xc1, 0x30, 0x51, 0x36, 0xc6,
                0xc2, 0x2b, 0x8b, 0xaf, 0x0c, 0x01, 0x27, 0xa9,
            ]
        );
    }

    #[test]
    fn core_emit_without_nonce_matches_independent_oracle() {
        let mut hash = [0u8; POLY1305_DIGEST_SIZE];
        unsafe { run_core(core::ptr::null(), hash.as_mut_ptr()) };
        assert_eq!(
            hash,
            [
                0xa7, 0x03, 0x9d, 0x36, 0x35, 0x43, 0x84, 0xc8,
                0x77, 0x6c, 0x94, 0xff, 0xca, 0xb7, 0x31, 0x8d,
            ]
        );
    }

    #[test]
    fn zero_blocks_is_a_noop() {
        let mut state = Poly1305State64 { h64: [1, 2, 3] };
        let key = Poly1305CoreKey64 {
            key: Poly1305Key64 { r64: [4, 5, 6] },
            precomputed_s: Poly1305Key64 { r64: [7, 8, 9] },
        };
        unsafe {
            poly1305_core_blocks(&mut state, &key, core::ptr::null(), 0, 1);
        }
        assert_eq!(state.h64, [1, 2, 3]);
    }
}

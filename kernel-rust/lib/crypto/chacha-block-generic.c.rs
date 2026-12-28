// SPDX-License-Identifier: GPL-2.0-or-later
//! Pure Rust migration of `lib/crypto/chacha-block-generic.c`.
//!
//! The "hash function" used as the core of the ChaCha stream cipher (RFC7539).

use core::sync::atomic::{AtomicBool, Ordering};
use kernel::bindings;
use kernel::prelude::*;

const CHACHA_BLOCK_SIZE: usize = 64;
const CHACHA_STATE_WORDS: usize = 16;
const HCHACHA_OUT_WORDS: usize = 8;

#[inline(always)]
fn rol32(x: u32, n: u32) -> u32 {
    x.rotate_left(n)
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn chacha_permute(x: *mut u32, nrounds: c_int) {
    chacha_permute_impl(unsafe { &mut *(x as *mut [u32; CHACHA_STATE_WORDS]) }, nrounds)
}

#[inline(always)]
fn chacha_permute_impl(x: &mut [u32; CHACHA_STATE_WORDS], nrounds: i32) {
    // whitelist the allowed round counts
    static WARNED: AtomicBool = AtomicBool::new(false);
    if nrounds != 20 && nrounds != 12 && !WARNED.swap(true, Ordering::Relaxed) {
        kernel::warn_on!(true);
    }

    let mut i: i32 = 0;
    while i < nrounds {
        x[0] = x[0].wrapping_add(x[4]);
        x[12] = rol32(x[12] ^ x[0], 16);
        x[1] = x[1].wrapping_add(x[5]);
        x[13] = rol32(x[13] ^ x[1], 16);
        x[2] = x[2].wrapping_add(x[6]);
        x[14] = rol32(x[14] ^ x[2], 16);
        x[3] = x[3].wrapping_add(x[7]);
        x[15] = rol32(x[15] ^ x[3], 16);

        x[8] = x[8].wrapping_add(x[12]);
        x[4] = rol32(x[4] ^ x[8], 12);
        x[9] = x[9].wrapping_add(x[13]);
        x[5] = rol32(x[5] ^ x[9], 12);
        x[10] = x[10].wrapping_add(x[14]);
        x[6] = rol32(x[6] ^ x[10], 12);
        x[11] = x[11].wrapping_add(x[15]);
        x[7] = rol32(x[7] ^ x[11], 12);

        x[0] = x[0].wrapping_add(x[4]);
        x[12] = rol32(x[12] ^ x[0], 8);
        x[1] = x[1].wrapping_add(x[5]);
        x[13] = rol32(x[13] ^ x[1], 8);
        x[2] = x[2].wrapping_add(x[6]);
        x[14] = rol32(x[14] ^ x[2], 8);
        x[3] = x[3].wrapping_add(x[7]);
        x[15] = rol32(x[15] ^ x[3], 8);

        x[8] = x[8].wrapping_add(x[12]);
        x[4] = rol32(x[4] ^ x[8], 7);
        x[9] = x[9].wrapping_add(x[13]);
        x[5] = rol32(x[5] ^ x[9], 7);
        x[10] = x[10].wrapping_add(x[14]);
        x[6] = rol32(x[6] ^ x[10], 7);
        x[11] = x[11].wrapping_add(x[15]);
        x[7] = rol32(x[7] ^ x[11], 7);

        x[0] = x[0].wrapping_add(x[5]);
        x[15] = rol32(x[15] ^ x[0], 16);
        x[1] = x[1].wrapping_add(x[6]);
        x[12] = rol32(x[12] ^ x[1], 16);
        x[2] = x[2].wrapping_add(x[7]);
        x[13] = rol32(x[13] ^ x[2], 16);
        x[3] = x[3].wrapping_add(x[4]);
        x[14] = rol32(x[14] ^ x[3], 16);

        x[10] = x[10].wrapping_add(x[15]);
        x[5] = rol32(x[5] ^ x[10], 12);
        x[11] = x[11].wrapping_add(x[12]);
        x[6] = rol32(x[6] ^ x[11], 12);
        x[8] = x[8].wrapping_add(x[13]);
        x[7] = rol32(x[7] ^ x[8], 12);
        x[9] = x[9].wrapping_add(x[14]);
        x[4] = rol32(x[4] ^ x[9], 12);

        x[0] = x[0].wrapping_add(x[5]);
        x[15] = rol32(x[15] ^ x[0], 8);
        x[1] = x[1].wrapping_add(x[6]);
        x[12] = rol32(x[12] ^ x[1], 8);
        x[2] = x[2].wrapping_add(x[7]);
        x[13] = rol32(x[13] ^ x[2], 8);
        x[3] = x[3].wrapping_add(x[4]);
        x[14] = rol32(x[14] ^ x[3], 8);

        x[10] = x[10].wrapping_add(x[15]);
        x[5] = rol32(x[5] ^ x[10], 7);
        x[11] = x[11].wrapping_add(x[12]);
        x[6] = rol32(x[6] ^ x[11], 7);
        x[8] = x[8].wrapping_add(x[13]);
        x[7] = rol32(x[7] ^ x[8], 7);
        x[9] = x[9].wrapping_add(x[14]);
        x[4] = rol32(x[4] ^ x[9], 7);

        i += 2;
    }
}

fn zeroize_state(x: &mut [u32; CHACHA_STATE_WORDS]) {
    let mut i: usize = 0;
    while i < CHACHA_STATE_WORDS {
        // SAFETY: `x` points to a valid local array element for writes.
        unsafe {
            core::ptr::write_volatile(&mut x[i] as *mut u32, 0);
        }
        i += 1;
    }
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}

/// Generate one keystream block and increment block counter.
///
/// # Safety
///
/// - `state` must be a valid, non-null pointer to a writable `chacha_state`.
/// - `out` must be a valid, non-null pointer to at least `CHACHA_BLOCK_SIZE` writable bytes.
#[export]
pub unsafe extern "C" fn chacha_block_generic(
    state: *mut bindings::chacha_state,
    out: *mut u8,
    nrounds: core::ffi::c_int,
) {
    // SAFETY: Caller guarantees `state` is valid for reads and writes.
    let orig: [u32; CHACHA_STATE_WORDS] = unsafe { (*state).x };
    let mut permuted = orig;

    chacha_permute_impl(&mut permuted, nrounds as i32);

    let mut i: usize = 0;
    while i < CHACHA_STATE_WORDS {
        let val = permuted[i].wrapping_add(orig[i]);
        let bytes = val.to_le_bytes();
        let mut j: usize = 0;
        while j < 4 {
            // SAFETY: Caller guarantees `out` points to at least `CHACHA_BLOCK_SIZE` writable bytes.
            unsafe {
                *out.add(i * 4 + j) = bytes[j];
            }
            j += 1;
        }
        i += 1;
    }

    // SAFETY: Caller guarantees `state` is valid for writes.
    unsafe {
        (*state).x[12] = (*state).x[12].wrapping_add(1);
    }

    zeroize_state(&mut permuted);
}
kernel::export_c_symbol!(chacha_block_generic);

/// Abbreviated ChaCha core, for XChaCha.
///
/// # Safety
///
/// - `state` must be a valid, non-null pointer to a readable `chacha_state`.
/// - `out` must be a valid, non-null pointer to at least `HCHACHA_OUT_WORDS` writable `u32` values.
#[export]
pub unsafe extern "C" fn hchacha_block_generic(
    state: *const bindings::chacha_state,
    out: *mut u32,
    nrounds: core::ffi::c_int,
) {
    // SAFETY: Caller guarantees `state` is valid for reads.
    let mut permuted: [u32; CHACHA_STATE_WORDS] = unsafe { (*state).x };

    chacha_permute_impl(&mut permuted, nrounds as i32);

    let mut i: usize = 0;
    while i < 4 {
        // SAFETY: Caller guarantees `out` points to at least `HCHACHA_OUT_WORDS` writable `u32` values.
        unsafe {
            *out.add(i) = permuted[i];
        }
        i += 1;
    }

    let mut i: usize = 0;
    while i < 4 {
        // SAFETY: Caller guarantees `out` points to at least `HCHACHA_OUT_WORDS` writable `u32` values.
        unsafe {
            *out.add(4 + i) = permuted[12 + i];
        }
        i += 1;
    }

    zeroize_state(&mut permuted);
}
kernel::export_c_symbol!(hchacha_block_generic);

#[kunit_tests(chacha_block_generic_rust)]
mod tests {
    use super::*;

    fn make_state(key: &[u8; 32], counter: u32, nonce: &[u8; 12]) -> bindings::chacha_state {
        let mut x = [0u32; CHACHA_STATE_WORDS];
        x[0] = 0x6170_7865;
        x[1] = 0x3320_646e;
        x[2] = 0x7962_2d32;
        x[3] = 0x6b20_6574;

        let mut i: usize = 0;
        while i < 8 {
            let off = i * 4;
            x[4 + i] = u32::from_le_bytes([key[off], key[off + 1], key[off + 2], key[off + 3]]);
            i += 1;
        }

        x[12] = counter;
        x[13] = u32::from_le_bytes([nonce[0], nonce[1], nonce[2], nonce[3]]);
        x[14] = u32::from_le_bytes([nonce[4], nonce[5], nonce[6], nonce[7]]);
        x[15] = u32::from_le_bytes([nonce[8], nonce[9], nonce[10], nonce[11]]);

        bindings::chacha_state { x }
    }

    fn make_hchacha_state(key: &[u8; 32], nonce16: &[u8; 16]) -> bindings::chacha_state {
        let mut x = [0u32; CHACHA_STATE_WORDS];
        x[0] = 0x6170_7865;
        x[1] = 0x3320_646e;
        x[2] = 0x7962_2d32;
        x[3] = 0x6b20_6574;

        let mut i: usize = 0;
        while i < 8 {
            let off = i * 4;
            x[4 + i] = u32::from_le_bytes([key[off], key[off + 1], key[off + 2], key[off + 3]]);
            i += 1;
        }

        let mut i: usize = 0;
        while i < 4 {
            let off = i * 4;
            x[12 + i] = u32::from_le_bytes([
                nonce16[off],
                nonce16[off + 1],
                nonce16[off + 2],
                nonce16[off + 3],
            ]);
            i += 1;
        }

        bindings::chacha_state { x }
    }

    #[test]
    fn test_rfc8439_chacha20_block_counter1() {
        let key: [u8; 32] = [
            0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d,
            0x0e, 0x0f, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b,
            0x1c, 0x1d, 0x1e, 0x1f,
        ];
        let nonce: [u8; 12] = [
            0x00, 0x00, 0x00, 0x09, 0x00, 0x00, 0x00, 0x4a, 0x00, 0x00, 0x00, 0x00,
        ];
        let mut state = make_state(&key, 1, &nonce);
        let mut out = [0u8; CHACHA_BLOCK_SIZE];

        // SAFETY: `state` and `out` are valid stack objects with the expected sizes.
        unsafe {
            chacha_block_generic(
                &mut state as *mut bindings::chacha_state,
                out.as_mut_ptr(),
                20,
            );
        }

        let expected: [u8; CHACHA_BLOCK_SIZE] = [
            0x10, 0xf1, 0xe7, 0xe4, 0xd1, 0x3b, 0x59, 0x15, 0x50, 0x0f, 0xdd, 0x1f, 0xa3, 0x20, 0x71, 0xc4,
            0xc7, 0xd1, 0xf4, 0xc7, 0x33, 0xc0, 0x68, 0x03, 0x04, 0x22, 0xaa, 0x9a, 0xc3, 0xd4, 0x6c, 0x4e,
            0xd2, 0x82, 0x64, 0x46, 0x07, 0x9f, 0xaa, 0x09, 0x14, 0xc2, 0xd7, 0x05, 0xd9, 0x8b, 0x02, 0xa2,
            0xb5, 0x12, 0x9c, 0xd1, 0xde, 0x16, 0x4e, 0xb9, 0xcb, 0xd0, 0x83, 0xe8, 0xa2, 0x50, 0x3c, 0x4e,];
        assert_eq!(out, expected);
        assert_eq!(state.x[12], 2);
    }

    #[test]
    fn test_zero_key_zero_nonce_block() {
        let key = [0u8; 32];
        let nonce = [0u8; 12];
        let mut state = make_state(&key, 0, &nonce);
        let mut out = [0u8; CHACHA_BLOCK_SIZE];

        // SAFETY: `state` and `out` are valid stack objects with the expected sizes.
        unsafe {
            chacha_block_generic(
                &mut state as *mut bindings::chacha_state,
                out.as_mut_ptr(),
                20,
            );
        }

        let expected: [u8; CHACHA_BLOCK_SIZE] = [
            0x76, 0xb8, 0xe0, 0xad, 0xa0, 0xf1, 0x3d, 0x90, 0x40, 0x5d, 0x6a, 0xe5, 0x53, 0x86, 0xbd, 0x28,
            0xbd, 0xd2, 0x19, 0xb8, 0xa0, 0x8d, 0xed, 0x1a, 0xa8, 0x36, 0xef, 0xcc, 0x8b, 0x77, 0x0d, 0xc7,
            0xda, 0x41, 0x59, 0x7c, 0x51, 0x57, 0x48, 0x8d, 0x77, 0x24, 0xe0, 0x3f, 0xb8, 0xd8, 0x4a, 0x37,
            0x6a, 0x43, 0xb8, 0xf4, 0x15, 0x18, 0xa1, 0x1c, 0xc3, 0x87, 0xb6, 0x69, 0xb2, 0xee, 0x65, 0x86,];
        assert_eq!(out, expected);
        assert_eq!(state.x[12], 1);
    }

    #[test]
    fn test_round_count_differences() {
        let key = [0u8; 32];
        let nonce = [0u8; 12];

        let mut state20 = make_state(&key, 0, &nonce);
        let mut out20 = [0u8; CHACHA_BLOCK_SIZE];
        // SAFETY: `state20` and `out20` are valid stack objects with the expected sizes.
        unsafe {
            chacha_block_generic(
                &mut state20 as *mut bindings::chacha_state,
                out20.as_mut_ptr(),
                20,
            );
        }

        let mut state12 = make_state(&key, 0, &nonce);
        let mut out12 = [0u8; CHACHA_BLOCK_SIZE];
        // SAFETY: `state12` and `out12` are valid stack objects with the expected sizes.
        unsafe {
            chacha_block_generic(
                &mut state12 as *mut bindings::chacha_state,
                out12.as_mut_ptr(),
                12,
            );
        }

        let same = out20 == out12;
        assert_eq!(same, false);
        assert_eq!(state20.x[12], 1);
        assert_eq!(state12.x[12], 1);
    }

    #[test]
    fn test_hchacha20_vector() {
        let key: [u8; 32] = [
            0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d,
            0x0e, 0x0f, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b,
            0x1c, 0x1d, 0x1e, 0x1f,
        ];
        let nonce16: [u8; 16] = [
            0x00, 0x00, 0x00, 0x09, 0x00, 0x00, 0x00, 0x4a, 0x00, 0x00, 0x00, 0x00, 0x31, 0x41,
            0x59, 0x27,
        ];
        let state = make_hchacha_state(&key, &nonce16);
        let mut out = [0u32; HCHACHA_OUT_WORDS];

        // SAFETY: `state` and `out` are valid stack objects with the expected sizes.
        unsafe {
            hchacha_block_generic(
                &state as *const bindings::chacha_state,
                out.as_mut_ptr(),
                20,
            );
        }

        // HChaCha20 output is a byte sequence; these are the native u32 words that
        // serialize (little-endian) to the standard 82413b42... vector.
        let expected: [u32; HCHACHA_OUT_WORDS] = [
            0x423b_4182,
            0xfe7b_b227,
            0x5042_0ed3,
            0x737d_878a,
            0xd5e4_f9a0,
            0x53a8_748a,
            0x13c4_2ec1,
            0xdcec_d326,
        ];
        assert_eq!(out, expected);
    }
}

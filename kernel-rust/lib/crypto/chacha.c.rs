// SPDX-License-Identifier: GPL-2.0-or-later
//! Pure-Rust migration of `lib/crypto/chacha.c` (ChaCha stream cipher, RFC7539).
//!
//! The ChaCha block core is already migrated to pure Rust and exports
//! `chacha_block_generic` and `hchacha_block_generic`; this module calls those
//! symbols rather than reimplementing the block rounds.
//!
//! `CONFIG_CRYPTO_LIB_CHACHA_ARCH` arch acceleration is not available in this
//! pure-Rust port. The generic path is always used; no arch hook is pretended
//! to exist.

use kernel::ffi::{c_int, c_uint};
use kernel::bindings;
use kernel::prelude::*;

unsafe extern "C" {
    /// Out-of-line xor implementation provided by the kernel crypto utility
    /// translation unit, exactly as upstream's non-constant-size fallback.
    fn __crypto_xor(dst: *mut u8, src1: *const u8, src2: *const u8, len: u32);
}

const CHACHA_BLOCK_SIZE: usize = 64;

type ChachaState = bindings::chacha_state;

unsafe extern "C" {
    fn chacha_block_generic(state: *mut ChachaState, out: *mut u8, nrounds: c_int);
    fn hchacha_block_generic(state: *const ChachaState, out: *mut u32, nrounds: c_int);
}

/// XOR `len` bytes from `src` and `stream` into `dst`.
///
/// # Safety
/// - `dst` must be valid for writes of `len` bytes.
/// - `src` must be valid for reads of `len` bytes.
/// - `stream` must be valid for reads of `len` bytes.
unsafe fn crypto_xor_cpy(dst: *mut u8, src: *const u8, stream: *const u8, len: usize) {
    // Composes upstream `crypto_xor_cpy` exactly: compile-time-constant sizes
    // that are a multiple of `unsigned long` take the unaligned word loop
    // inline; all other sizes tail-call the out-of-line `__crypto_xor`.
    // The two call sites in `chacha_crypt_generic` instantiate each path:
    // `CHACHA_BLOCK_SIZE` (64) is a constant multiple of 8, while the final
    // `bytes` tail is variable.
    if len == CHACHA_BLOCK_SIZE {
        let mut d = dst.cast::<u64>();
        let mut s1 = src.cast::<u64>();
        let mut s2 = stream.cast::<u64>();
        let mut remaining = len;
        while remaining > 0 {
            // SAFETY: the caller guarantees all three buffers are valid for
            // `len` bytes; word-wise access stays within that extent. Reads
            // and writes use unaligned accessors exactly as upstream's
            // `get_unaligned`/`put_unaligned`.
            unsafe {
                let a = core::ptr::read_unaligned(s1);
                let b = core::ptr::read_unaligned(s2);
                core::ptr::write_unaligned(d, a ^ b);
                s1 = s1.add(1);
                s2 = s2.add(1);
                d = d.add(1);
            }
            remaining -= core::mem::size_of::<u64>();
        }
    } else {
        // SAFETY: same validity contract as upstream's fallback path.
        unsafe { __crypto_xor(dst, src, stream, len as u32) };
    }
}

/// Generic ChaCha encryption/decryption, mirroring upstream
/// `chacha_crypt_generic`.
///
/// # Safety
/// - `state` must point to a valid, initialized `ChachaState`.
/// - `dst` must be valid for writes of `bytes` bytes.
/// - `src` must be valid for reads of `bytes` bytes.
#[repr(align(8))]
struct StreamBuf([u8; CHACHA_BLOCK_SIZE]);

unsafe fn chacha_crypt_generic(
    state: *mut ChachaState,
    mut dst: *mut u8,
    mut src: *const u8,
    mut bytes: usize,
    nrounds: c_int,
) {
    let mut stream = StreamBuf([0u8; CHACHA_BLOCK_SIZE]);

    while bytes >= CHACHA_BLOCK_SIZE {
        // SAFETY: `state` is valid per caller contract; `stream` is a valid
        // `CHACHA_BLOCK_SIZE`-byte stack buffer; `dst`/`src` are valid for
        // `CHACHA_BLOCK_SIZE` bytes in this iteration.
        unsafe {
            chacha_block_generic(state, stream.0.as_mut_ptr(), nrounds);
            crypto_xor_cpy(dst, src, stream.0.as_ptr(), CHACHA_BLOCK_SIZE);
            dst = dst.add(CHACHA_BLOCK_SIZE);
            src = src.add(CHACHA_BLOCK_SIZE);
        }
        bytes -= CHACHA_BLOCK_SIZE;
    }

    if bytes != 0 {
        // SAFETY: `state` is valid per caller contract; `stream` is a valid
        // `CHACHA_BLOCK_SIZE`-byte stack buffer; `dst`/`src` are valid for the
        // remaining `bytes` bytes.
        unsafe {
            chacha_block_generic(state, stream.0.as_mut_ptr(), nrounds);
            crypto_xor_cpy(dst, src, stream.0.as_ptr(), bytes);
        }
    }
}

/// Encrypt/decrypt data using ChaCha.
///
/// This always uses the generic Rust block core. `CONFIG_CRYPTO_LIB_CHACHA_ARCH`
/// arch acceleration is not available in this pure-Rust port.
///
/// # Safety
/// - `state` must point to a valid, initialized `ChachaState`.
/// - `dst` must be valid for writes of `bytes` bytes.
/// - `src` must be valid for reads of `bytes` bytes.
#[no_mangle]
pub unsafe extern "C" fn chacha_crypt(
    state: *mut ChachaState,
    dst: *mut u8,
    src: *const u8,
    bytes: c_uint,
    nrounds: c_int,
) {
    // SAFETY: caller guarantees the state and buffer pointers/lengths are valid.
    unsafe {
        chacha_crypt_generic(state, dst, src, bytes as usize, nrounds);
    }
}

/// Generate HChaCha output words.
///
/// This always dispatches to the generic Rust block core.
/// `CONFIG_CRYPTO_LIB_CHACHA_ARCH` arch acceleration is not available in this
/// pure-Rust port.
///
/// # Safety
/// - `state` must point to a valid `ChachaState`.
/// - `out` must point to `HCHACHA_OUT_WORDS` writable `u32` values.
#[no_mangle]
pub unsafe extern "C" fn hchacha_block(
    state: *const ChachaState,
    out: *mut u32,
    nrounds: c_int,
) {
    // SAFETY: caller guarantees `state` and `out` are valid for the required
    // sizes; the generic block core follows the same C ABI contract.
    unsafe {
        hchacha_block_generic(state, out, nrounds);
    }
}

// GPL-only exports, matching upstream `EXPORT_SYMBOL_GPL`.
kernel::export_c_symbol_gpl!(chacha_crypt);
kernel::export_c_symbol_gpl!(hchacha_block);

#[kunit_tests(rust_chacha)]
mod tests {
    use super::*;

    fn make_rfc7539_state() -> ChachaState {
        // RFC 7539 Section 2.4.2: key 00..1f, counter 1, nonce 00:00:00:09:00:00:00:4a:00:00:00:00
        ChachaState {
            x: [
                0x6170_7865,
                0x3320_646e,
                0x7962_2d32,
                0x6b20_6574,
                0x0302_0100,
                0x0706_0504,
                0x0b0a_0908,
                0x0f0e_0d0c,
                0x1312_1110,
                0x1716_1514,
                0x1b1a_1918,
                0x1f1e_1d1c,
                0x0000_0001,
                0x0000_0000,
                0x4a00_0000,
                0x0000_0000,
            ],
        }
    }

    #[test]
    fn chacha20_encrypt_known_vector() {
        let mut state = make_rfc7539_state();
        let plaintext: [u8; 114] = *b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";
        let expected: [u8; 114] = [
            0x6e, 0x2e, 0x35, 0x9a, 0x25, 0x68, 0xf9, 0x80, 0x41, 0xba, 0x07, 0x28, 0xdd, 0x0d,
            0x69, 0x81, 0xe9, 0x7e, 0x7a, 0xec, 0x1d, 0x43, 0x60, 0xc2, 0x0a, 0x27, 0xaf, 0xcc,
            0xfd, 0x9f, 0xae, 0x0b, 0xf9, 0x1b, 0x65, 0xc5, 0x52, 0x47, 0x33, 0xab, 0x8f, 0x59,
            0x3d, 0xab, 0xcd, 0x62, 0xb3, 0x57, 0x16, 0x39, 0xd6, 0x24, 0xe6, 0x51, 0x52, 0xab,
            0x8f, 0x53, 0x0c, 0x35, 0x9f, 0x08, 0x61, 0xd8, 0x07, 0xca, 0x0d, 0xbf, 0x50, 0x0d,
            0x6a, 0x61, 0x56, 0xa3, 0x8e, 0x08, 0x8a, 0x22, 0xb6, 0x5e, 0x52, 0xbc, 0x51, 0x4d,
            0x16, 0xcc, 0xf8, 0x06, 0x81, 0x8c, 0xe9, 0x1a, 0xb7, 0x79, 0x37, 0x36, 0x5a, 0xf9,
            0x0b, 0xbf, 0x74, 0xa3, 0x5b, 0xe6, 0xb4, 0x0b, 0x8e, 0xed, 0xf2, 0x78, 0x5e, 0x42,
            0x87, 0x4d,
        ];
        let mut out = [0u8; 114];

        // SAFETY: `state` is a valid initialized ChaCha state; `out` and
        // `plaintext` are valid for 114 bytes.
        unsafe {
            chacha_crypt(
                &mut state as *mut ChachaState,
                out.as_mut_ptr(),
                plaintext.as_ptr(),
                114 as c_uint,
                20 as c_int,
            );
        }

        assert_eq!(out, expected);
    }

    #[test]
    fn chacha20_decrypt_round_trip() {
        let mut state_enc = make_rfc7539_state();
        let plaintext: [u8; 114] = *b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";
        let mut cipher = [0u8; 114];

        // SAFETY: `state_enc` is a valid initialized ChaCha state; `cipher`
        // and `plaintext` are valid for 114 bytes.
        unsafe {
            chacha_crypt(
                &mut state_enc as *mut ChachaState,
                cipher.as_mut_ptr(),
                plaintext.as_ptr(),
                114 as c_uint,
                20 as c_int,
            );
        }

        let mut state_dec = make_rfc7539_state();
        let mut decrypted = [0u8; 114];

        // SAFETY: `state_dec` is a valid initialized ChaCha state; `decrypted`
        // and `cipher` are valid for 114 bytes.
        unsafe {
            chacha_crypt(
                &mut state_dec as *mut ChachaState,
                decrypted.as_mut_ptr(),
                cipher.as_ptr(),
                114 as c_uint,
                20 as c_int,
            );
        }

        assert_eq!(decrypted, plaintext);
    }
}

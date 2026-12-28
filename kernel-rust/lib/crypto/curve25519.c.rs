// SPDX-License-Identifier: GPL-2.0 OR MIT
/*
 * Copyright (C) 2015-2019 Jason A. Donenfeld <Jason@zx2c4.com>. All Rights Reserved.
 *
 * Rust 1:1 transcription of lib/crypto/curve25519.c.
 *
 * This is an implementation of the Curve25519 ECDH algorithm, using the
 * generic software implementation only. Architecture acceleration is not
 * claimed by this Rust transcription.
 *
 * Information: https://cr.yp.to/ecdh.html
 */

//! Curve25519 public-key agreement wrapper.

use core::ffi::{c_ulong, c_void};
use kernel::prelude::*;

const CURVE25519_KEY_SIZE: usize = 32;

#[repr(align(32))]
struct Aligned32([u8; CURVE25519_KEY_SIZE]);

#[export_name = "curve25519_null_point"]
static CURVE25519_NULL_POINT: Aligned32 = Aligned32([0u8; CURVE25519_KEY_SIZE]);
#[export_name = "curve25519_base_point"]
static CURVE25519_BASE_POINT: Aligned32 = Aligned32([
    9u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0,
]);

extern "C" {
    fn curve25519_generic(
        mypublic: *mut u8,
        secret: *const u8,
        basepoint: *const u8,
    );
}

extern "C" {
    fn __crypto_memneq(a: *const c_void, b: *const c_void, size: usize) -> c_ulong;
}

#[inline(always)]
unsafe fn crypto_memneq(a: *const u8, b: *const u8, size: usize) -> bool {
    unsafe {
    // Matches the C static-inline wrapper: nonzero means different.
    __crypto_memneq(a as *const c_void, b as *const c_void, size) != 0
    }
}

#[inline(always)]
unsafe fn curve25519_arch(
    mypublic: *mut u8,
    secret: *const u8,
    basepoint: *const u8,
) {
    unsafe {
    // Generic software path only; no architecture-optimized path is claimed.
    curve25519_generic(mypublic, secret, basepoint);
    }
}

#[inline(always)]
unsafe fn curve25519_base_arch(pubkey: *mut u8, secret: *const u8) {
    unsafe {
    // Generic software path only; no architecture-optimized path is claimed.
    curve25519_generic(pubkey, secret, CURVE25519_BASE_POINT.0.as_ptr());
    }
}

/// Compute X25519 and report whether the result is non-null.
#[no_mangle]
pub unsafe extern "C" fn curve25519(
    mypublic: *mut u8,
    secret: *const u8,
    basepoint: *const u8,
) -> bool {
    unsafe {
    curve25519_arch(mypublic, secret, basepoint);
    crypto_memneq(
        mypublic as *const u8,
        CURVE25519_NULL_POINT.0.as_ptr(),
        CURVE25519_KEY_SIZE,
    )
    }
}
kernel::export_c_symbol!(curve25519);

/// Generate a public key and report whether inputs/outputs are non-null.
#[no_mangle]
pub unsafe extern "C" fn curve25519_generate_public(
    pubkey: *mut u8,
    secret: *const u8,
) -> bool {
    unsafe {
    if !crypto_memneq(
        secret,
        CURVE25519_NULL_POINT.0.as_ptr(),
        CURVE25519_KEY_SIZE,
    ) {
        return false;
    }
    curve25519_base_arch(pubkey, secret);
    crypto_memneq(
        pubkey as *const u8,
        CURVE25519_NULL_POINT.0.as_ptr(),
        CURVE25519_KEY_SIZE,
    )
    }
}
kernel::export_c_symbol!(curve25519_generate_public);

#[kunit_tests(curve25519_rust)]
mod tests {
    use super::*;

    #[inline(always)]
    fn hex_to_bytes32(hex: &[u8; 64]) -> [u8; 32] {
        fn nibble(c: u8) -> u8 {
            match c {
                b'0'..=b'9' => c - b'0',
                b'a'..=b'f' => c - b'a' + 10,
                b'A'..=b'F' => c - b'A' + 10,
                _ => 0,
            }
        }
        let mut out = [0u8; 32];
        let mut i = 0usize;
        while i < 32 {
            out[i] = (nibble(hex[i * 2]) << 4) | nibble(hex[i * 2 + 1]);
            i += 1;
        }
        out
    }

    #[test]
    fn rfc7748_vector1() {
        // RFC 7748, Section 6.1, first test vector.
        let alice_private = hex_to_bytes32(
            b"77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a",
        );
        let alice_public_expected = hex_to_bytes32(
            b"8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a",
        );
        let bob_public = hex_to_bytes32(
            b"de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f",
        );
        let shared_expected = hex_to_bytes32(
            b"4a5d9d5ba4ce2de1728e3bf480350f25e07e21c947d19e3376f09b3c1e161742",
        );

        let mut alice_public = [0u8; 32];
        let ok = unsafe {
            curve25519_generate_public(alice_public.as_mut_ptr(), alice_private.as_ptr())
        };
        assert!(ok);
        assert_eq!(alice_public, alice_public_expected);

        let mut shared = [0u8; 32];
        let ok = unsafe {
            curve25519(shared.as_mut_ptr(), alice_private.as_ptr(), bob_public.as_ptr())
        };
        assert!(ok);
        assert_eq!(shared, shared_expected);
    }

    #[test]
    fn rfc7748_vector2() {
        // RFC 7748, Section 6.1, second test vector.
        let bob_private = hex_to_bytes32(
            b"5dab087e624a8a4b79e17f8b83800ee66f3bb1292618b6fd1c2f8b27ff88e0eb",
        );
        let bob_public_expected = hex_to_bytes32(
            b"de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f",
        );
        let alice_public = hex_to_bytes32(
            b"8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a",
        );
        let shared_expected = hex_to_bytes32(
            b"4a5d9d5ba4ce2de1728e3bf480350f25e07e21c947d19e3376f09b3c1e161742",
        );

        let mut bob_public = [0u8; 32];
        let ok = unsafe {
            curve25519_generate_public(bob_public.as_mut_ptr(), bob_private.as_ptr())
        };
        assert!(ok);
        assert_eq!(bob_public, bob_public_expected);

        let mut shared = [0u8; 32];
        let ok = unsafe {
            curve25519(shared.as_mut_ptr(), bob_private.as_ptr(), alice_public.as_ptr())
        };
        assert!(ok);
        assert_eq!(shared, shared_expected);
    }

    #[test]
    fn null_secret_rejected() {
        let zero_secret = [0u8; 32];
        let mut pubkey = [0x5au8; 32];
        let ok = unsafe {
            curve25519_generate_public(pubkey.as_mut_ptr(), zero_secret.as_ptr())
        };
        assert!(!ok);
    }

    #[test]
    fn null_basepoint_behavior() {
        // A non-zero secret with an all-zero basepoint should produce the null point
        // and curve25519() must return false.
        let secret = hex_to_bytes32(
            b"77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a",
        );
        let basepoint = [0u8; 32];
        let mut out = [0u8; 32];
        let ok = unsafe { curve25519(out.as_mut_ptr(), secret.as_ptr(), basepoint.as_ptr()) };
        assert!(!ok);
        assert_eq!(out, [0u8; 32]);
    }

    #[test]
    fn basepoint_and_consistency() {
        let secret = hex_to_bytes32(
            b"0900000000000000000000000000000000000000000000000000000000000000",
        );
        let mut pub1 = [0u8; 32];
        let mut pub2 = [0u8; 32];
        let ok1 = unsafe { curve25519_generate_public(pub1.as_mut_ptr(), secret.as_ptr()) };
        let ok2 = unsafe { curve25519_generate_public(pub2.as_mut_ptr(), secret.as_ptr()) };
        assert!(ok1);
        assert!(ok2);
        assert_eq!(pub1, pub2);

        // Repeated scalar multiplication consistency: (secret * base) then
        // (secret2 * pub1) should be deterministic across repeated calls.
        let secret2 = hex_to_bytes32(
            b"0a00000000000000000000000000000000000000000000000000000000000000",
        );
        let mut shared_a = [0u8; 32];
        let mut shared_b = [0u8; 32];
        let ok_a = unsafe { curve25519(shared_a.as_mut_ptr(), secret2.as_ptr(), pub1.as_ptr()) };
        let ok_b = unsafe { curve25519(shared_b.as_mut_ptr(), secret2.as_ptr(), pub1.as_ptr()) };
        assert!(ok_a);
        assert!(ok_b);
        assert_eq!(shared_a, shared_b);
    }
}

// SPDX-License-Identifier: GPL-2.0-or-later
//! SHA-3, as specified in
//! https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.202.pdf
//!
//! SHA-3 code by Jeff Garzik <jeff@garzik.org>
//!               Ard Biesheuvel <ard.biesheuvel@linaro.org>
//!               David Howells <dhowells@redhat.com>
//!
//! See also Documentation/crypto/sha3.rst
//!
//! Rust transcription of `lib/crypto/sha3.c` (generic software path only).
//! Architecture-accelerated `sha3_keccakf` / `sha3_absorb_blocks` / `sha3_*_arch`
//! hooks are not claimed here; this file always uses the generic implementation.

use kernel::prelude::*;

const SHA3_224_DIGEST_SIZE: usize = 224 / 8;
const SHA3_224_BLOCK_SIZE: usize = 200 - 2 * SHA3_224_DIGEST_SIZE;

const SHA3_256_DIGEST_SIZE: usize = 256 / 8;
const SHA3_256_BLOCK_SIZE: usize = 200 - 2 * SHA3_256_DIGEST_SIZE;

const SHA3_384_DIGEST_SIZE: usize = 384 / 8;
const SHA3_384_BLOCK_SIZE: usize = 200 - 2 * SHA3_384_DIGEST_SIZE;

const SHA3_512_DIGEST_SIZE: usize = 512 / 8;
const SHA3_512_BLOCK_SIZE: usize = 200 - 2 * SHA3_512_DIGEST_SIZE;

const SHAKE128_DEFAULT_SIZE: usize = 128 / 8;
const SHAKE128_BLOCK_SIZE: usize = 200 - 2 * SHAKE128_DEFAULT_SIZE;

const SHAKE256_DEFAULT_SIZE: usize = 256 / 8;
const SHAKE256_BLOCK_SIZE: usize = 200 - 2 * SHAKE256_DEFAULT_SIZE;

const SHA3_STATE_SIZE: usize = 200;
const SHA3_KECCAK_ROUNDS: usize = 24;

/// State for the Keccak-f[1600] permutation: 25 64-bit words.
///
/// We usually keep the state words as little-endian, to make absorbing and
/// squeezing easier.  (It means that absorbing and squeezing can just treat the
/// state as a byte array.)  The state words are converted to native-endian only
/// temporarily by implementations of the permutation that need native-endian
/// words.  Of course, that conversion is a no-op on little-endian machines.
#[repr(C)]
#[derive(Copy, Clone)]
pub union Sha3State {
    /// Little-endian state words used for absorb/squeeze byte access.
    pub words: [u64; SHA3_STATE_SIZE / 8],
    /// Byte view of the SHA-3 state.
    pub bytes: [u8; SHA3_STATE_SIZE],
    /// Native-endian words used temporarily by the permutation.
    pub native_words: [u64; SHA3_STATE_SIZE / 8],
}

/// Internal context, shared by the digests (SHA3-*) and the XOFs (SHAKE*).
#[repr(C)]
#[derive(Copy, Clone)]
pub struct Sha3CtxInternal {
    /// Keccak state bytes/words.
    pub state: Sha3State,
    /// Digest output size in bytes for SHA-3 digests.
    pub digest_size: u8,
    /// Sponge rate/block size in bytes.
    pub block_size: u8,
    /// Index of the next state byte to absorb into.
    pub absorb_offset: u8,
    /// Index of the next state byte to extract for XOF squeezing.
    pub squeeze_offset: u8,
}

/// Context for SHA3-224, SHA3-256, SHA3-384, or SHA3-512.
#[repr(C)]
#[derive(Copy, Clone)]
pub struct Sha3Ctx {
    /// Internal SHA-3/SHAKE context.
    pub ctx: Sha3CtxInternal,
}

/// Context for SHAKE128 or SHAKE256.
#[repr(C)]
#[derive(Copy, Clone)]
pub struct ShakeCtx {
    /// Internal SHA-3/SHAKE context.
    pub ctx: Sha3CtxInternal,
}

#[inline(always)]
fn sha3_state_zeroed() -> Sha3State {
    Sha3State {
        bytes: [0u8; SHA3_STATE_SIZE],
    }
}

#[inline(always)]
fn sha3_ctx_internal_zeroed() -> Sha3CtxInternal {
    Sha3CtxInternal {
        state: sha3_state_zeroed(),
        digest_size: 0,
        block_size: 0,
        absorb_offset: 0,
        squeeze_offset: 0,
    }
}

#[inline(always)]
unsafe fn memzero_explicit_bytes(ptr: *mut u8, len: usize) {
    // Volatile byte writes to preserve zeroization against optimization.
    let mut i: usize = 0;
    while i < len {
        // SAFETY: caller provides a valid writable byte range of `len` bytes.
        unsafe {
            core::ptr::write_volatile(ptr.add(i), 0u8);
        }
        i += 1;
    }
}

#[inline(always)]
fn sha3_zeroize_ctx(ctx: *mut Sha3Ctx) {
    // SAFETY: caller provides a valid writable `Sha3Ctx`.
    unsafe {
        memzero_explicit_bytes(ctx.cast::<u8>(), core::mem::size_of::<Sha3Ctx>());
    }
}

#[inline(always)]
fn shake_zeroize_ctx(ctx: *mut ShakeCtx) {
    // SAFETY: caller provides a valid writable `ShakeCtx`.
    unsafe {
        memzero_explicit_bytes(ctx.cast::<u8>(), core::mem::size_of::<ShakeCtx>());
    }
}

#[inline(always)]
fn get_unaligned_le64(ptr: *const u8) -> u64 {
    // Preserves unaligned-access semantics and little-endian load semantics.
    let mut tmp = [0u8; 8];
    // SAFETY: caller provides at least 8 readable bytes; unaligned read is emulated.
    unsafe {
        core::ptr::copy_nonoverlapping(ptr, tmp.as_mut_ptr(), 8);
    }
    u64::from_le_bytes(tmp)
}

#[inline(always)]
fn crypto_xor(dst: *mut u8, src: *const u8, len: usize) {
    let mut i: usize = 0;
    while i < len {
        // SAFETY: caller provides valid readable `src` and writable `dst` for `len` bytes.
        unsafe {
            let d = *dst.add(i);
            let s = *src.add(i);
            *dst.add(i) = d ^ s;
        }
        i += 1;
    }
}

#[inline(always)]
fn rol64(x: u64, n: u32) -> u64 {
    x.rotate_left(n)
}

static SHA3_KECCAKF_RNDC: [u64; SHA3_KECCAK_ROUNDS] = [
    0x0000000000000001u64,
    0x0000000000008082u64,
    0x800000000000808au64,
    0x8000000080008000u64,
    0x000000000000808bu64,
    0x0000000080000001u64,
    0x8000000080008081u64,
    0x8000000000008009u64,
    0x000000000000008au64,
    0x0000000000000088u64,
    0x0000000080008009u64,
    0x000000008000000au64,
    0x000000008000808bu64,
    0x800000000000008bu64,
    0x8000000000008089u64,
    0x8000000000008003u64,
    0x8000000000008002u64,
    0x8000000000000080u64,
    0x000000000000800au64,
    0x800000008000000au64,
    0x8000000080008081u64,
    0x8000000000008080u64,
    0x0000000080000001u64,
    0x8000000080008008u64,
];

/*
 * On some 32-bit architectures, such as h8300, GCC ends up using over 1 KB of
 * stack if the round calculation gets inlined into the loop in
 * sha3_keccakf_generic().  On the other hand, on 64-bit architectures with
 * plenty of [64-bit wide] general purpose registers, not inlining it severely
 * hurts performance.  So let's use 64-bitness as a heuristic to decide whether
 * to inline or not.
 */
#[cfg(target_pointer_width = "64")]
#[inline(always)]
fn sha3_keccakf_one_round_generic(st: &mut [u64; 25], round: usize) {
    sha3_keccakf_one_round_generic_body(st, round);
}

#[cfg(not(target_pointer_width = "64"))]
#[inline(never)]
fn sha3_keccakf_one_round_generic(st: &mut [u64; 25], round: usize) {
    sha3_keccakf_one_round_generic_body(st, round);
}

#[inline(always)]
fn sha3_keccakf_one_round_generic_body(st: &mut [u64; 25], round: usize) {
    let mut t: [u64; 5] = [0; 5];
    let mut bc: [u64; 5] = [0; 5];

    /* Theta */
    bc[0] = st[0] ^ st[5] ^ st[10] ^ st[15] ^ st[20];
    bc[1] = st[1] ^ st[6] ^ st[11] ^ st[16] ^ st[21];
    bc[2] = st[2] ^ st[7] ^ st[12] ^ st[17] ^ st[22];
    bc[3] = st[3] ^ st[8] ^ st[13] ^ st[18] ^ st[23];
    bc[4] = st[4] ^ st[9] ^ st[14] ^ st[19] ^ st[24];

    t[0] = bc[4] ^ rol64(bc[1], 1);
    t[1] = bc[0] ^ rol64(bc[2], 1);
    t[2] = bc[1] ^ rol64(bc[3], 1);
    t[3] = bc[2] ^ rol64(bc[4], 1);
    t[4] = bc[3] ^ rol64(bc[0], 1);

    st[0] ^= t[0];

    /* Rho Pi */
    let tt: u64 = st[1];
    st[1] = rol64(st[6] ^ t[1], 44);
    st[6] = rol64(st[9] ^ t[4], 20);
    st[9] = rol64(st[22] ^ t[2], 61);
    st[22] = rol64(st[14] ^ t[4], 39);
    st[14] = rol64(st[20] ^ t[0], 18);
    st[20] = rol64(st[2] ^ t[2], 62);
    st[2] = rol64(st[12] ^ t[2], 43);
    st[12] = rol64(st[13] ^ t[3], 25);
    st[13] = rol64(st[19] ^ t[4], 8);
    st[19] = rol64(st[23] ^ t[3], 56);
    st[23] = rol64(st[15] ^ t[0], 41);
    st[15] = rol64(st[4] ^ t[4], 27);
    st[4] = rol64(st[24] ^ t[4], 14);
    st[24] = rol64(st[21] ^ t[1], 2);
    st[21] = rol64(st[8] ^ t[3], 55);
    st[8] = rol64(st[16] ^ t[1], 45);
    st[16] = rol64(st[5] ^ t[0], 36);
    st[5] = rol64(st[3] ^ t[3], 28);
    st[3] = rol64(st[18] ^ t[3], 21);
    st[18] = rol64(st[17] ^ t[2], 15);
    st[17] = rol64(st[11] ^ t[1], 10);
    st[11] = rol64(st[7] ^ t[2], 6);
    st[7] = rol64(st[10] ^ t[0], 3);
    st[10] = rol64(tt ^ t[1], 1);

    /* Chi */
    bc[0] = (!st[1]) & st[2];
    bc[1] = (!st[2]) & st[3];
    bc[2] = (!st[3]) & st[4];
    bc[3] = (!st[4]) & st[0];
    bc[4] = (!st[0]) & st[1];
    st[0] ^= bc[0];
    st[1] ^= bc[1];
    st[2] ^= bc[2];
    st[3] ^= bc[3];
    st[4] ^= bc[4];

    bc[0] = (!st[6]) & st[7];
    bc[1] = (!st[7]) & st[8];
    bc[2] = (!st[8]) & st[9];
    bc[3] = (!st[9]) & st[5];
    bc[4] = (!st[5]) & st[6];
    st[5] ^= bc[0];
    st[6] ^= bc[1];
    st[7] ^= bc[2];
    st[8] ^= bc[3];
    st[9] ^= bc[4];

    bc[0] = (!st[11]) & st[12];
    bc[1] = (!st[12]) & st[13];
    bc[2] = (!st[13]) & st[14];
    bc[3] = (!st[14]) & st[10];
    bc[4] = (!st[10]) & st[11];
    st[10] ^= bc[0];
    st[11] ^= bc[1];
    st[12] ^= bc[2];
    st[13] ^= bc[3];
    st[14] ^= bc[4];

    bc[0] = (!st[16]) & st[17];
    bc[1] = (!st[17]) & st[18];
    bc[2] = (!st[18]) & st[19];
    bc[3] = (!st[19]) & st[15];
    bc[4] = (!st[15]) & st[16];
    st[15] ^= bc[0];
    st[16] ^= bc[1];
    st[17] ^= bc[2];
    st[18] ^= bc[3];
    st[19] ^= bc[4];

    bc[0] = (!st[21]) & st[22];
    bc[1] = (!st[22]) & st[23];
    bc[2] = (!st[23]) & st[24];
    bc[3] = (!st[24]) & st[20];
    bc[4] = (!st[20]) & st[21];
    st[20] ^= bc[0];
    st[21] ^= bc[1];
    st[22] ^= bc[2];
    st[23] ^= bc[3];
    st[24] ^= bc[4];

    /* Iota */
    st[0] ^= SHA3_KECCAKF_RNDC[round];
}

/// Generic implementation of the Keccak-f[1600] permutation.
fn sha3_keccakf_generic(state: *mut Sha3State) {
    // SAFETY: caller provides a valid `Sha3State`.
    unsafe {
        /*
         * Temporarily convert the state words from little-endian to native-
         * endian so that they can be operated on.  Note that on little-endian
         * machines this conversion is a no-op and is optimized out.
         */
        let mut i: usize = 0;
        while i < (SHA3_STATE_SIZE / 8) {
            let le = (*state).words[i];
            (*state).native_words[i] = u64::from_le(le);
            i += 1;
        }

        let mut round: usize = 0;
        while round < SHA3_KECCAK_ROUNDS {
            sha3_keccakf_one_round_generic(&mut (*state).native_words, round);
            round += 1;
        }

        let mut j: usize = 0;
        while j < (SHA3_STATE_SIZE / 8) {
            let native = (*state).native_words[j];
            (*state).words[j] = u64::to_le(native);
            j += 1;
        }
    }
}

/*
 * Generic implementation of absorbing the given nonzero number of full blocks
 * into the sponge function Keccak[r=8*block_size, c=1600-8*block_size].
 */
#[allow(dead_code)]
fn sha3_absorb_blocks_generic(
    state: *mut Sha3State,
    mut data: *const u8,
    mut nblocks: usize,
    block_size: usize,
) {
    // SAFETY: caller provides valid state and readable data for `nblocks * block_size`.
    unsafe {
        loop {
            let mut i: usize = 0;
            while i < block_size {
                let w = get_unaligned_le64(data.add(i));
                let idx = i / 8;
                (*state).words[idx] ^= u64::to_le(w);
                i += 8;
            }
            sha3_keccakf_generic(state);
            data = data.add(block_size);
            nblocks -= 1;
            if nblocks == 0 {
                break;
            }
        }
    }
}

// Generic software path only; architecture acceleration is not claimed.
#[inline(always)]
fn sha3_keccakf(state: *mut Sha3State) {
    sha3_keccakf_generic(state);
}

#[inline(always)]
fn sha3_absorb_blocks(state: *mut Sha3State, data: *const u8, nblocks: usize, block_size: usize) {
    sha3_absorb_blocks_generic(state, data, nblocks, block_size);
}

/// Update the internal SHA-3/SHAKE sponge state with input bytes.
#[no_mangle]
pub unsafe extern "C" fn __sha3_update(ctx: *mut Sha3CtxInternal, r#in: *const u8, in_len: usize) {
    // SAFETY: caller provides a valid context and input buffer of `in_len` bytes.
    unsafe {
        let block_size: usize = (*ctx).block_size as usize;
        let mut absorb_offset: usize = (*ctx).absorb_offset as usize;
        let mut input: *const u8 = r#in;
        let mut len: usize = in_len;

        /* Warn if squeezing has already begun. */
        // WARN_ON_ONCE(absorb_offset >= block_size) is not emitted here because
        // no kernel warning binding is asserted for this translation unit.
        if absorb_offset >= block_size {
            // Preserve control flow shape: C only warns; it does not return.
        }

        if absorb_offset != 0 && absorb_offset + len >= block_size {
            crypto_xor(
                (*ctx).state.bytes.as_mut_ptr().add(absorb_offset),
                input,
                block_size - absorb_offset,
            );
            input = input.add(block_size - absorb_offset);
            len -= block_size - absorb_offset;
            sha3_keccakf(&mut (*ctx).state as *mut Sha3State);
            absorb_offset = 0;
        }

        if len >= block_size {
            let nblocks: usize = len / block_size;
            sha3_absorb_blocks(&mut (*ctx).state as *mut Sha3State, input, nblocks, block_size);
            input = input.add(nblocks * block_size);
            len -= nblocks * block_size;
        }

        if len != 0 {
            crypto_xor(
                (*ctx).state.bytes.as_mut_ptr().add(absorb_offset),
                input,
                len,
            );
            absorb_offset += len;
        }
        (*ctx).absorb_offset = absorb_offset as u8;
    }
}
kernel::export_c_symbol_gpl!(__sha3_update);

#[inline(always)]
fn sha3_update(ctx: *mut Sha3Ctx, r#in: *const u8, in_len: usize) {
    // SAFETY: caller provides valid pointers.
    unsafe {
        __sha3_update(&mut (*ctx).ctx as *mut Sha3CtxInternal, r#in, in_len);
    }
}

/// Finish a SHA-3 digest, write the digest, and zeroize the context.
#[no_mangle]
pub unsafe extern "C" fn sha3_final(sha3_ctx: *mut Sha3Ctx, out: *mut u8) {
    // SAFETY: caller provides valid context and output buffer of digest_size bytes.
    unsafe {
        let ctx: *mut Sha3CtxInternal = &mut (*sha3_ctx).ctx as *mut Sha3CtxInternal;
        let absorb_offset = (*ctx).absorb_offset as usize;
        let block_size = (*ctx).block_size as usize;
        let digest_size = (*ctx).digest_size as usize;

        (*ctx).state.bytes[absorb_offset] ^= 0x06;
        (*ctx).state.bytes[block_size - 1] ^= 0x80;
        sha3_keccakf(&mut (*ctx).state as *mut Sha3State);
        core::ptr::copy_nonoverlapping((*ctx).state.bytes.as_ptr(), out, digest_size);
        sha3_zeroize_ctx(sha3_ctx);
    }
}
kernel::export_c_symbol_gpl!(sha3_final);

/// Generate the next bytes of SHAKE output from the sponge state.
#[no_mangle]
pub unsafe extern "C" fn shake_squeeze(shake_ctx: *mut ShakeCtx, mut out: *mut u8, mut out_len: usize) {
    // SAFETY: caller provides valid context and output buffer of `out_len` bytes.
    unsafe {
        let ctx: *mut Sha3CtxInternal = &mut (*shake_ctx).ctx as *mut Sha3CtxInternal;
        let block_size: usize = (*ctx).block_size as usize;
        let mut squeeze_offset: usize = (*ctx).squeeze_offset as usize;

        if ((*ctx).absorb_offset as usize) < block_size {
            /* First squeeze: */

            /* Add the domain separation suffix and padding. */
            let absorb_offset = (*ctx).absorb_offset as usize;
            (*ctx).state.bytes[absorb_offset] ^= 0x1f;
            (*ctx).state.bytes[block_size - 1] ^= 0x80;

            /* Indicate that squeezing has begun. */
            (*ctx).absorb_offset = block_size as u8;

            /*
             * Indicate that no output is pending yet, i.e. sha3_keccakf()
             * will need to be called before the first copy.
             */
            squeeze_offset = block_size;
        }

        while out_len != 0 {
            if squeeze_offset == block_size {
                sha3_keccakf(&mut (*ctx).state as *mut Sha3State);
                squeeze_offset = 0;
            }
            let mut copy: usize = block_size - squeeze_offset;
            if out_len < copy {
                copy = out_len;
            }

            core::ptr::copy_nonoverlapping(
                (*ctx).state.bytes.as_ptr().add(squeeze_offset),
                out,
                copy,
            );
            out = out.add(copy);
            out_len -= copy;
            squeeze_offset += copy;
        }
        (*ctx).squeeze_offset = squeeze_offset as u8;
    }
}
kernel::export_c_symbol_gpl!(shake_squeeze);

#[inline(always)]
fn sha3_224_init(ctx: *mut Sha3Ctx) {
    // SAFETY: caller provides a valid writable context.
    unsafe {
        *ctx = Sha3Ctx {
            ctx: Sha3CtxInternal {
                state: sha3_state_zeroed(),
                digest_size: SHA3_224_DIGEST_SIZE as u8,
                block_size: SHA3_224_BLOCK_SIZE as u8,
                absorb_offset: 0,
                squeeze_offset: 0,
            },
        };
    }
}

#[inline(always)]
fn sha3_256_init(ctx: *mut Sha3Ctx) {
    // SAFETY: caller provides a valid writable context.
    unsafe {
        *ctx = Sha3Ctx {
            ctx: Sha3CtxInternal {
                state: sha3_state_zeroed(),
                digest_size: SHA3_256_DIGEST_SIZE as u8,
                block_size: SHA3_256_BLOCK_SIZE as u8,
                absorb_offset: 0,
                squeeze_offset: 0,
            },
        };
    }
}

#[inline(always)]
fn sha3_384_init(ctx: *mut Sha3Ctx) {
    // SAFETY: caller provides a valid writable context.
    unsafe {
        *ctx = Sha3Ctx {
            ctx: Sha3CtxInternal {
                state: sha3_state_zeroed(),
                digest_size: SHA3_384_DIGEST_SIZE as u8,
                block_size: SHA3_384_BLOCK_SIZE as u8,
                absorb_offset: 0,
                squeeze_offset: 0,
            },
        };
    }
}

#[inline(always)]
fn sha3_512_init(ctx: *mut Sha3Ctx) {
    // SAFETY: caller provides a valid writable context.
    unsafe {
        *ctx = Sha3Ctx {
            ctx: Sha3CtxInternal {
                state: sha3_state_zeroed(),
                digest_size: SHA3_512_DIGEST_SIZE as u8,
                block_size: SHA3_512_BLOCK_SIZE as u8,
                absorb_offset: 0,
                squeeze_offset: 0,
            },
        };
    }
}

#[inline(always)]
fn shake128_init(ctx: *mut ShakeCtx) {
    // SAFETY: caller provides a valid writable context.
    unsafe {
        *ctx = ShakeCtx {
            ctx: Sha3CtxInternal {
                state: sha3_state_zeroed(),
                digest_size: 0,
                block_size: SHAKE128_BLOCK_SIZE as u8,
                absorb_offset: 0,
                squeeze_offset: 0,
            },
        };
    }
}

#[inline(always)]
fn shake256_init(ctx: *mut ShakeCtx) {
    // SAFETY: caller provides a valid writable context.
    unsafe {
        *ctx = ShakeCtx {
            ctx: Sha3CtxInternal {
                state: sha3_state_zeroed(),
                digest_size: 0,
                block_size: SHAKE256_BLOCK_SIZE as u8,
                absorb_offset: 0,
                squeeze_offset: 0,
            },
        };
    }
}

#[inline(always)]
fn shake_update(ctx: *mut ShakeCtx, r#in: *const u8, in_len: usize) {
    // SAFETY: caller provides valid pointers.
    unsafe {
        __sha3_update(&mut (*ctx).ctx as *mut Sha3CtxInternal, r#in, in_len);
    }
}

/// Compute a one-shot SHA3-224 digest.
#[no_mangle]
pub unsafe extern "C" fn sha3_224(r#in: *const u8, in_len: usize, out: *mut u8) {
    // SAFETY: caller provides valid input/output buffers.
    unsafe {
        let mut ctx: Sha3Ctx = Sha3Ctx {
            ctx: sha3_ctx_internal_zeroed(),
        };
        // Generic software path only: sha3_224_arch() is not claimed/used.
        sha3_224_init(&mut ctx as *mut Sha3Ctx);
        sha3_update(&mut ctx as *mut Sha3Ctx, r#in, in_len);
        sha3_final(&mut ctx as *mut Sha3Ctx, out);
    }
}
kernel::export_c_symbol_gpl!(sha3_224);

/// Compute a one-shot SHA3-256 digest.
#[no_mangle]
pub unsafe extern "C" fn sha3_256(r#in: *const u8, in_len: usize, out: *mut u8) {
    // SAFETY: caller provides valid input/output buffers.
    unsafe {
        let mut ctx: Sha3Ctx = Sha3Ctx {
            ctx: sha3_ctx_internal_zeroed(),
        };
        // Generic software path only: sha3_256_arch() is not claimed/used.
        sha3_256_init(&mut ctx as *mut Sha3Ctx);
        sha3_update(&mut ctx as *mut Sha3Ctx, r#in, in_len);
        sha3_final(&mut ctx as *mut Sha3Ctx, out);
    }
}
kernel::export_c_symbol_gpl!(sha3_256);

/// Compute a one-shot SHA3-384 digest.
#[no_mangle]
pub unsafe extern "C" fn sha3_384(r#in: *const u8, in_len: usize, out: *mut u8) {
    // SAFETY: caller provides valid input/output buffers.
    unsafe {
        let mut ctx: Sha3Ctx = Sha3Ctx {
            ctx: sha3_ctx_internal_zeroed(),
        };
        // Generic software path only: sha3_384_arch() is not claimed/used.
        sha3_384_init(&mut ctx as *mut Sha3Ctx);
        sha3_update(&mut ctx as *mut Sha3Ctx, r#in, in_len);
        sha3_final(&mut ctx as *mut Sha3Ctx, out);
    }
}
kernel::export_c_symbol_gpl!(sha3_384);

/// Compute a one-shot SHA3-512 digest.
#[no_mangle]
pub unsafe extern "C" fn sha3_512(r#in: *const u8, in_len: usize, out: *mut u8) {
    // SAFETY: caller provides valid input/output buffers.
    unsafe {
        let mut ctx: Sha3Ctx = Sha3Ctx {
            ctx: sha3_ctx_internal_zeroed(),
        };
        // Generic software path only: sha3_512_arch() is not claimed/used.
        sha3_512_init(&mut ctx as *mut Sha3Ctx);
        sha3_update(&mut ctx as *mut Sha3Ctx, r#in, in_len);
        sha3_final(&mut ctx as *mut Sha3Ctx, out);
    }
}
kernel::export_c_symbol_gpl!(sha3_512);

/// Compute one-shot SHAKE128 output.
#[no_mangle]
pub unsafe extern "C" fn shake128(r#in: *const u8, in_len: usize, out: *mut u8, out_len: usize) {
    // SAFETY: caller provides valid input/output buffers.
    unsafe {
        let mut ctx: ShakeCtx = ShakeCtx {
            ctx: sha3_ctx_internal_zeroed(),
        };
        shake128_init(&mut ctx as *mut ShakeCtx);
        shake_update(&mut ctx as *mut ShakeCtx, r#in, in_len);
        shake_squeeze(&mut ctx as *mut ShakeCtx, out, out_len);
        shake_zeroize_ctx(&mut ctx as *mut ShakeCtx);
    }
}
kernel::export_c_symbol_gpl!(shake128);

/// Compute one-shot SHAKE256 output.
#[no_mangle]
pub unsafe extern "C" fn shake256(r#in: *const u8, in_len: usize, out: *mut u8, out_len: usize) {
    // SAFETY: caller provides valid input/output buffers.
    unsafe {
        let mut ctx: ShakeCtx = ShakeCtx {
            ctx: sha3_ctx_internal_zeroed(),
        };
        shake256_init(&mut ctx as *mut ShakeCtx);
        shake_update(&mut ctx as *mut ShakeCtx, r#in, in_len);
        shake_squeeze(&mut ctx as *mut ShakeCtx, out, out_len);
        shake_zeroize_ctx(&mut ctx as *mut ShakeCtx);
    }
}
kernel::export_c_symbol_gpl!(shake256);

// NOTE: Upstream module init/exit (`sha3_mod_init` / `sha3_mod_exit`) are
// conditional on CONFIG_CRYPTO_FIPS or sha3_mod_init_arch(). They are not
// emitted here because this translation targets the generic library object and
// the prompt forbids module init/exit unless exact upstream semantics require it
// in the target config.

#[kunit_tests(rust_sha3)]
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
    fn sha3_256_empty_vector() {
        // NIST SHA3-256("").
        let expected: [u8; 32] = [
            0xa7, 0xff, 0xc6, 0xf8, 0xbf, 0x1e, 0xd7, 0x66,
            0x51, 0xc1, 0x47, 0x56, 0xa0, 0x61, 0xd6, 0x62,
            0xf5, 0x80, 0xff, 0x4d, 0xe4, 0x3b, 0x49, 0xfa,
            0x82, 0xd8, 0x0a, 0x4b, 0x80, 0xf8, 0x43, 0x4a,
        ];
        let mut out = [0u8; 32];
        // SAFETY: valid pointers and lengths.
        unsafe {
            sha3_256(core::ptr::null(), 0, out.as_mut_ptr());
        }
        assert!(bytes_eq(&out, &expected));
    }

    #[test]
    fn sha3_256_abc_vector() {
        // NIST SHA3-256("abc").
        let msg = b"abc";
        let expected: [u8; 32] = [
            0x3a, 0x98, 0x5d, 0xa7, 0x4f, 0xe2, 0x25, 0xb2,
            0x04, 0x5c, 0x17, 0x2d, 0x6b, 0xd3, 0x90, 0xbd,
            0x85, 0x5f, 0x08, 0x6e, 0x3e, 0x9d, 0x52, 0x5b,
            0x46, 0xbf, 0xe2, 0x45, 0x11, 0x43, 0x15, 0x32,
        ];
        let mut out = [0u8; 32];
        // SAFETY: valid pointers and lengths.
        unsafe {
            sha3_256(msg.as_ptr(), msg.len(), out.as_mut_ptr());
        }
        assert!(bytes_eq(&out, &expected));
    }

    #[test]
    fn sha3_512_empty_vector() {
        // NIST SHA3-512("").
        let expected: [u8; 64] = [
            0xa6, 0x9f, 0x73, 0xcc, 0xa2, 0x3a, 0x9a, 0xc5,
            0xc8, 0xb5, 0x67, 0xdc, 0x18, 0x5a, 0x75, 0x6e,
            0x97, 0xc9, 0x82, 0x16, 0x4f, 0xe2, 0x58, 0x59,
            0xe0, 0xd1, 0xdc, 0xc1, 0x47, 0x5c, 0x80, 0xa6,
            0x15, 0xb2, 0x12, 0x3a, 0xf1, 0xf5, 0xf9, 0x4c,
            0x11, 0xe3, 0xe9, 0x40, 0x2c, 0x3a, 0xc5, 0x58,
            0xf5, 0x00, 0x19, 0x9d, 0x95, 0xb6, 0xd3, 0xe3,
            0x01, 0x75, 0x85, 0x86, 0x28, 0x1d, 0xcd, 0x26,
        ];
        let mut out = [0u8; 64];
        // SAFETY: valid pointers and lengths.
        unsafe {
            sha3_512(core::ptr::null(), 0, out.as_mut_ptr());
        }
        assert!(bytes_eq(&out, &expected));
    }

    #[test]
    fn sha3_256_incremental_chunked_matches_oneshot() {
        let mut msg = [0u8; 300];
        let mut i = 0usize;
        while i < msg.len() {
            msg[i] = (i as u8).wrapping_mul(31).wrapping_add(7);
            i += 1;
        }

        let mut oneshot = [0u8; 32];
        // SAFETY: valid pointers and lengths.
        unsafe {
            sha3_256(msg.as_ptr(), msg.len(), oneshot.as_mut_ptr());
        }

        let mut ctx = Sha3Ctx { ctx: sha3_ctx_internal_zeroed() };
        let mut incremental = [0u8; 32];
        // SAFETY: valid pointers and lengths.
        unsafe {
            sha3_256_init(&mut ctx as *mut Sha3Ctx);
            sha3_update(&mut ctx as *mut Sha3Ctx, msg.as_ptr(), 1);
            sha3_update(&mut ctx as *mut Sha3Ctx, msg.as_ptr().add(1), 135);
            sha3_update(&mut ctx as *mut Sha3Ctx, msg.as_ptr().add(136), 64);
            sha3_update(&mut ctx as *mut Sha3Ctx, msg.as_ptr().add(200), 100);
            sha3_final(&mut ctx as *mut Sha3Ctx, incremental.as_mut_ptr());
        }
        assert!(bytes_eq(&oneshot, &incremental));
    }

    #[test]
    fn shake256_incremental_and_split_squeeze_match() {
        // Deterministic equivalence coverage (incremental/chunked/XOF split squeeze).
        let mut msg = [0u8; 200];
        let mut i = 0usize;
        while i < msg.len() {
            msg[i] = (i as u8) ^ 0x5a;
            i += 1;
        }

        let mut one = [0u8; 64];
        // SAFETY: valid pointers and lengths.
        unsafe {
            shake256(msg.as_ptr(), msg.len(), one.as_mut_ptr(), one.len());
        }

        let mut ctx = ShakeCtx { ctx: sha3_ctx_internal_zeroed() };
        let mut two = [0u8; 64];
        // SAFETY: valid pointers and lengths.
        unsafe {
            shake256_init(&mut ctx as *mut ShakeCtx);
            shake_update(&mut ctx as *mut ShakeCtx, msg.as_ptr(), 17);
            shake_update(&mut ctx as *mut ShakeCtx, msg.as_ptr().add(17), 100);
            shake_update(&mut ctx as *mut ShakeCtx, msg.as_ptr().add(117), 83);
            shake_squeeze(&mut ctx as *mut ShakeCtx, two.as_mut_ptr(), 13);
            shake_squeeze(&mut ctx as *mut ShakeCtx, two.as_mut_ptr().add(13), 7);
            shake_squeeze(&mut ctx as *mut ShakeCtx, two.as_mut_ptr().add(20), 44);
            shake_zeroize_ctx(&mut ctx as *mut ShakeCtx);
        }
        assert!(bytes_eq(&one, &two));
    }

    #[test]
    fn shake128_known_vector_empty() {
        // NIST SHAKE128("", 16 bytes).
        let expected: [u8; 16] = [
            0x7f, 0x9c, 0x2b, 0xa4, 0xe8, 0x8f, 0x82, 0x7d,
            0x61, 0x60, 0x45, 0x50, 0x76, 0x05, 0x85, 0x3e,
        ];
        let mut out = [0u8; 16];
        // SAFETY: valid pointers and lengths.
        unsafe {
            shake128(core::ptr::null(), 0, out.as_mut_ptr(), out.len());
        }
        assert!(bytes_eq(&out, &expected));
    }
}

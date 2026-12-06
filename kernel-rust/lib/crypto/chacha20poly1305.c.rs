// SPDX-License-Identifier: GPL-2.0 OR MIT
//
// Pure-Rust migration of lib/crypto/chacha20poly1305.c.
// No C fallback, shim, or delegation.
//
// Preserves the original control flow, in-place/scatterlist paths, error
// returns, zeroization behavior, and the six non-GPL exports:
//   chacha20poly1305_encrypt
//   xchacha20poly1305_encrypt
//   chacha20poly1305_decrypt
//   xchacha20poly1305_decrypt
//   chacha20poly1305_encrypt_sg_inplace
//   chacha20poly1305_decrypt_sg_inplace
//
// Notes:
// - Composite libchacha20poly1305 member; no `module!`.
// - `bindings::sg_miter_start/next/stop/sg_nents/sg_copy_buffer` and the
//   `bindings::SG_MITER_*` constants are used.
// - The C code uses page_address(ZERO_PAGE(0)) for zero padding. A static
//   zero buffer of the maximum block size is semantically identical for the
//   read-only zero padding performed here and avoids MM/page dependencies.
// - `WARN_ON(src_len > INT_MAX)` is preserved as the same early-return branch;
//   the warning emission itself is not reproduced.
// - `memzero_explicit` is implemented locally with volatile writes and a
//   compiler fence.

//! ChaCha20-Poly1305 AEAD construction (RFC 8439 and XChaCha variant).

use core::ffi::{c_int, c_uint, c_void};
use core::mem::{offset_of, size_of, size_of_val};
use core::ptr;
use core::sync::atomic::{compiler_fence, Ordering};

use kernel::bindings;
use kernel::prelude::*;

const CHACHA_KEY_WORDS: usize = 8;
const CHACHA_STATE_WORDS: usize = 16;
const CHACHA_IV_SIZE: usize = 16;
const CHACHA_BLOCK_SIZE: usize = 64;

const POLY1305_BLOCK_SIZE: usize = 16;
const POLY1305_KEY_SIZE: usize = 32;
const POLY1305_DIGEST_SIZE: usize = 16;

const CHACHA_CONSTANT_EXPA: u32 = 0x6170_7865;
const CHACHA_CONSTANT_ND_3: u32 = 0x3320_646e;
const CHACHA_CONSTANT_2_BY: u32 = 0x7962_2d32;
const CHACHA_CONSTANT_TE_K: u32 = 0x6b20_6574;

// Read-only zero padding source. The largest padding read is one ChaCha block
// (64 bytes) in the scatterlist path.
static PAD0: [u8; CHACHA_BLOCK_SIZE] = [0u8; CHACHA_BLOCK_SIZE];

#[repr(C)]
#[derive(Copy, Clone)]
struct ChachaState {
    x: [u32; CHACHA_STATE_WORDS],
}

#[repr(C)]
#[derive(Copy, Clone)]
union Poly1305H {
    h: [u32; 5],
    h64: [u64; 3],
}

#[repr(C)]
#[derive(Copy, Clone)]
struct Poly1305State {
    h: Poly1305H,
}

#[repr(C)]
#[derive(Copy, Clone)]
union Poly1305Key {
    r: [u32; 5],
    r64: [u64; 3],
}

#[repr(C)]
#[derive(Copy, Clone)]
struct Poly1305CoreKey {
    key: Poly1305Key,
    precomputed_s: Poly1305Key,
}

#[repr(C)]
#[derive(Copy, Clone)]
union Poly1305BlockKey {
    // CONFIG_CRYPTO_LIB_POLY1305_RSIZE == 11
    opaque_r: [Poly1305Key; 11],
    core_r: Poly1305CoreKey,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct Poly1305BlockState {
    h: Poly1305State,
    key: Poly1305BlockKey,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct Poly1305DescCtx {
    buf: [u8; POLY1305_BLOCK_SIZE],
    buflen: c_uint,
    s: [u32; 4],
    state: Poly1305BlockState,
}

const _: () = assert!(size_of::<Poly1305H>() == 24);
const _: () = assert!(size_of::<Poly1305State>() == 24);
const _: () = assert!(size_of::<Poly1305Key>() == 24);
const _: () = assert!(size_of::<Poly1305CoreKey>() == 48);
const _: () = assert!(size_of::<Poly1305BlockKey>() == 264);
const _: () = assert!(size_of::<Poly1305BlockState>() == 288);
const _: () = assert!(size_of::<Poly1305DescCtx>() == 328);
const _: () = assert!(offset_of!(Poly1305DescCtx, state) == 40);

#[repr(C)]
#[derive(Copy, Clone)]
union EncBlock {
    block0: [u8; POLY1305_KEY_SIZE],
    lens: [u64; 2],
}

#[repr(C)]
#[derive(Copy, Clone)]
union DecBlock {
    block0: [u8; POLY1305_KEY_SIZE],
    mac: [u8; POLY1305_DIGEST_SIZE],
    lens: [u64; 2],
}

#[repr(C)]
#[derive(Copy, Clone)]
struct SgKiv {
    k: [u32; CHACHA_KEY_WORDS],
    iv: [u64; 2],
}

#[repr(C, align(16))]
#[derive(Copy, Clone)]
union SgBlock {
    kiv: SgKiv,
    block0: [u8; POLY1305_KEY_SIZE],
    chacha_stream: [u8; CHACHA_BLOCK_SIZE],
    mac: [[u8; POLY1305_DIGEST_SIZE]; 2],
    lens: [u64; 2],
}

extern "C" {
    fn chacha_crypt(
        state: *mut ChachaState,
        dst: *mut u8,
        src: *const u8,
        bytes: c_uint,
        nrounds: c_int,
    );
    fn hchacha_block(state: *const ChachaState, out: *mut u32, nrounds: c_int);

    fn poly1305_init(desc: *mut Poly1305DescCtx, key: *const u8);
    fn poly1305_update(desc: *mut Poly1305DescCtx, src: *const u8, nbytes: c_uint);
    fn poly1305_final(desc: *mut Poly1305DescCtx, digest: *mut u8);
}

#[inline(always)]
fn unlikely(b: bool) -> bool {
    b
}

#[inline(always)]
fn likely(b: bool) -> bool {
    b
}

#[inline(always)]
unsafe fn get_unaligned_le32(p: *const u8) -> u32 {
    let mut tmp = [0u8; 4];
    unsafe {
        ptr::copy_nonoverlapping(p, tmp.as_mut_ptr(), 4);
    }
    u32::from_le_bytes(tmp)
}

#[inline(always)]
unsafe fn memzero_explicit_bytes(ptr: *mut u8, len: usize) {
    let mut i = 0usize;
    while i < len {
        unsafe {
            ptr::write_volatile(ptr.add(i), 0u8);
        }
        i += 1;
    }
    compiler_fence(Ordering::SeqCst);
}

#[inline(always)]
unsafe fn chacha_zeroize_state(state: *mut ChachaState) {
    unsafe {
        memzero_explicit_bytes(state.cast::<u8>(), size_of::<ChachaState>());
    }
}

#[inline(always)]
unsafe fn chacha_init_consts(state: *mut ChachaState) {
    unsafe {
        (*state).x[0] = CHACHA_CONSTANT_EXPA;
        (*state).x[1] = CHACHA_CONSTANT_ND_3;
        (*state).x[2] = CHACHA_CONSTANT_2_BY;
        (*state).x[3] = CHACHA_CONSTANT_TE_K;
    }
}

#[inline(always)]
unsafe fn chacha_init(state: *mut ChachaState, key: *const u32, iv: *const u8) {
    unsafe {
        chacha_init_consts(state);
        (*state).x[4] = *key.add(0);
        (*state).x[5] = *key.add(1);
        (*state).x[6] = *key.add(2);
        (*state).x[7] = *key.add(3);
        (*state).x[8] = *key.add(4);
        (*state).x[9] = *key.add(5);
        (*state).x[10] = *key.add(6);
        (*state).x[11] = *key.add(7);
        (*state).x[12] = get_unaligned_le32(iv.add(0));
        (*state).x[13] = get_unaligned_le32(iv.add(4));
        (*state).x[14] = get_unaligned_le32(iv.add(8));
        (*state).x[15] = get_unaligned_le32(iv.add(12));
    }
}

#[inline(always)]
unsafe fn chacha20_crypt(state: *mut ChachaState, dst: *mut u8, src: *const u8, bytes: usize) {
    unsafe {
        chacha_crypt(state, dst, src, bytes as c_uint, 20);
    }
}

#[inline(always)]
unsafe fn chacha_load_key(k: *mut u32, input: *const u8) {
    let mut i = 0usize;
    while i < CHACHA_KEY_WORDS {
        unsafe {
            *k.add(i) = get_unaligned_le32(input.add(i * 4));
        }
        i += 1;
    }
}

#[inline(always)]
unsafe fn crypto_xor(dst: *mut u8, src: *const u8, size: usize) {
    let mut i = 0usize;
    while i < size {
        unsafe {
            *dst.add(i) ^= *src.add(i);
        }
        i += 1;
    }
}


#[inline(always)]
unsafe fn crypto_memneq(a: *const u8, b: *const u8, size: usize) -> c_int {
    let mut diff: u8 = 0;
    let mut i = 0usize;
    while i < size {
        unsafe {
            diff |= *a.add(i) ^ *b.add(i);
        }
        i += 1;
    }
    // Constant-time accumulation for the compared bytes; black_box discourages
    // the compiler from collapsing the loop into an early-exit comparison.
    let diff = core::hint::black_box(diff);
    if diff != 0 {
        1
    } else {
        0
    }
}

unsafe fn xchacha_init(chacha_state: *mut ChachaState, key: *const u8, nonce: *const u8) {
    let mut k = [0u32; CHACHA_KEY_WORDS];
    let mut iv = [0u8; CHACHA_IV_SIZE];

    unsafe {
        // memset(iv, 0, 8); iv is already zeroed.
        ptr::copy_nonoverlapping(nonce.add(16), iv.as_mut_ptr().add(8), 8);

        chacha_load_key(k.as_mut_ptr(), key);

        // Compute the subkey given the original key and first 128 nonce bits.
        chacha_init(chacha_state, k.as_ptr(), nonce);
        hchacha_block(chacha_state, k.as_mut_ptr(), 20);

        chacha_init(chacha_state, k.as_ptr(), iv.as_ptr());

        memzero_explicit_bytes(k.as_mut_ptr().cast::<u8>(), size_of_val(&k));
        memzero_explicit_bytes(iv.as_mut_ptr(), size_of_val(&iv));
    }
}

unsafe fn __chacha20poly1305_encrypt(
    dst: *mut u8,
    src: *const u8,
    src_len: usize,
    ad: *const u8,
    ad_len: usize,
    chacha_state: *mut ChachaState,
) {
    let pad0 = PAD0.as_ptr();
    let mut poly1305_state: Poly1305DescCtx = unsafe { core::mem::zeroed() };
    let mut b = EncBlock {
        block0: [0u8; POLY1305_KEY_SIZE],
    };

    unsafe {
        chacha20_crypt(
            chacha_state,
            b.block0.as_mut_ptr(),
            pad0,
            size_of_val(&b.block0),
        );
        poly1305_init(&mut poly1305_state, b.block0.as_ptr());

        poly1305_update(&mut poly1305_state, ad, ad_len as c_uint);
        if (ad_len & 0xf) != 0 {
            poly1305_update(
                &mut poly1305_state,
                pad0,
                (0x10 - (ad_len & 0xf)) as c_uint,
            );
        }

        chacha20_crypt(chacha_state, dst, src, src_len);

        poly1305_update(&mut poly1305_state, dst.cast_const(), src_len as c_uint);
        if (src_len & 0xf) != 0 {
            poly1305_update(
                &mut poly1305_state,
                pad0,
                (0x10 - (src_len & 0xf)) as c_uint,
            );
        }

        b.lens = [(ad_len as u64).to_le(), (src_len as u64).to_le()];
        poly1305_update(
            &mut poly1305_state,
            b.lens.as_ptr().cast::<u8>(),
            size_of_val(&b.lens) as c_uint,
        );

        poly1305_final(&mut poly1305_state, dst.add(src_len));

        chacha_zeroize_state(chacha_state);
        memzero_explicit_bytes((&mut b as *mut EncBlock).cast::<u8>(), size_of_val(&b));
    }
}

/// # Safety
///
/// Caller must uphold the pointer, key, nonce and length contract of the C API.
#[no_mangle]
pub unsafe extern "C" fn chacha20poly1305_encrypt(
    dst: *mut u8,
    src: *const u8,
    src_len: usize,
    ad: *const u8,
    ad_len: usize,
    nonce: u64,
    key: *const u8,
) {
    let mut chacha_state = ChachaState {
        x: [0u32; CHACHA_STATE_WORDS],
    };
    let mut k = [0u32; CHACHA_KEY_WORDS];
    let mut iv = [0u64; 2];

    unsafe {
        chacha_load_key(k.as_mut_ptr(), key);

        iv[0] = 0u64.to_le();
        iv[1] = nonce.to_le();

        chacha_init(&mut chacha_state, k.as_ptr(), iv.as_ptr().cast::<u8>());
        __chacha20poly1305_encrypt(dst, src, src_len, ad, ad_len, &mut chacha_state);

        memzero_explicit_bytes(iv.as_mut_ptr().cast::<u8>(), size_of_val(&iv));
        memzero_explicit_bytes(k.as_mut_ptr().cast::<u8>(), size_of_val(&k));
    }
}

/// # Safety
///
/// Caller must uphold the pointer, key, nonce and length contract of the C API.
#[no_mangle]
pub unsafe extern "C" fn xchacha20poly1305_encrypt(
    dst: *mut u8,
    src: *const u8,
    src_len: usize,
    ad: *const u8,
    ad_len: usize,
    nonce: *const u8,
    key: *const u8,
) {
    let mut chacha_state = ChachaState {
        x: [0u32; CHACHA_STATE_WORDS],
    };

    unsafe {
        xchacha_init(&mut chacha_state, key, nonce);
        __chacha20poly1305_encrypt(dst, src, src_len, ad, ad_len, &mut chacha_state);
    }
}

unsafe fn __chacha20poly1305_decrypt(
    dst: *mut u8,
    src: *const u8,
    src_len: usize,
    ad: *const u8,
    ad_len: usize,
    chacha_state: *mut ChachaState,
) -> bool {
    let pad0 = PAD0.as_ptr();
    let mut poly1305_state: Poly1305DescCtx = unsafe { core::mem::zeroed() };
    let mut b = DecBlock {
        block0: [0u8; POLY1305_KEY_SIZE],
    };

    if unlikely(src_len < POLY1305_DIGEST_SIZE) {
        return false;
    }

    unsafe {
        chacha20_crypt(
            chacha_state,
            b.block0.as_mut_ptr(),
            pad0,
            size_of_val(&b.block0),
        );
        poly1305_init(&mut poly1305_state, b.block0.as_ptr());

        poly1305_update(&mut poly1305_state, ad, ad_len as c_uint);
        if (ad_len & 0xf) != 0 {
            poly1305_update(
                &mut poly1305_state,
                pad0,
                (0x10 - (ad_len & 0xf)) as c_uint,
            );
        }

        let dst_len = src_len - POLY1305_DIGEST_SIZE;
        poly1305_update(&mut poly1305_state, src, dst_len as c_uint);
        if (dst_len & 0xf) != 0 {
            poly1305_update(
                &mut poly1305_state,
                pad0,
                (0x10 - (dst_len & 0xf)) as c_uint,
            );
        }

        b.lens = [(ad_len as u64).to_le(), (dst_len as u64).to_le()];
        poly1305_update(
            &mut poly1305_state,
            b.lens.as_ptr().cast::<u8>(),
            size_of_val(&b.lens) as c_uint,
        );

        poly1305_final(&mut poly1305_state, b.mac.as_mut_ptr());

        let ret = crypto_memneq(b.mac.as_ptr(), src.add(dst_len), POLY1305_DIGEST_SIZE);
        if likely(ret == 0) {
            chacha20_crypt(chacha_state, dst, src, dst_len);
        }

        memzero_explicit_bytes((&mut b as *mut DecBlock).cast::<u8>(), size_of_val(&b));

        ret == 0
    }
}

/// # Safety
///
/// Caller must uphold the pointer, key, nonce and length contract of the C API.
#[no_mangle]
pub unsafe extern "C" fn chacha20poly1305_decrypt(
    dst: *mut u8,
    src: *const u8,
    src_len: usize,
    ad: *const u8,
    ad_len: usize,
    nonce: u64,
    key: *const u8,
) -> bool {
    let mut chacha_state = ChachaState {
        x: [0u32; CHACHA_STATE_WORDS],
    };
    let mut k = [0u32; CHACHA_KEY_WORDS];
    let mut iv = [0u64; 2];
    let ret: bool;

    unsafe {
        chacha_load_key(k.as_mut_ptr(), key);

        iv[0] = 0u64.to_le();
        iv[1] = nonce.to_le();

        chacha_init(&mut chacha_state, k.as_ptr(), iv.as_ptr().cast::<u8>());
        ret = __chacha20poly1305_decrypt(dst, src, src_len, ad, ad_len, &mut chacha_state);

        chacha_zeroize_state(&mut chacha_state);
        memzero_explicit_bytes(iv.as_mut_ptr().cast::<u8>(), size_of_val(&iv));
        memzero_explicit_bytes(k.as_mut_ptr().cast::<u8>(), size_of_val(&k));
    }
    ret
}

/// # Safety
///
/// Caller must uphold the pointer, key, nonce and length contract of the C API.
#[no_mangle]
pub unsafe extern "C" fn xchacha20poly1305_decrypt(
    dst: *mut u8,
    src: *const u8,
    src_len: usize,
    ad: *const u8,
    ad_len: usize,
    nonce: *const u8,
    key: *const u8,
) -> bool {
    let mut chacha_state = ChachaState {
        x: [0u32; CHACHA_STATE_WORDS],
    };

    let ret = unsafe {
        xchacha_init(&mut chacha_state, key, nonce);
        __chacha20poly1305_decrypt(dst, src, src_len, ad, ad_len, &mut chacha_state)
    };
    // Upstream's XChaCha decrypt wrapper does not clear the derived subkey
    // state; do it here as a safe hardening improvement.
    unsafe {
        chacha_zeroize_state(&mut chacha_state);
    }
    ret
}

unsafe fn chacha20poly1305_crypt_sg_inplace(
    src: *mut bindings::scatterlist,
    src_len: usize,
    ad: *const u8,
    ad_len: usize,
    nonce: u64,
    key: *const u8,
    encrypt: c_int,
) -> bool {
    let pad0 = PAD0.as_ptr();
    let mut poly1305_state: Poly1305DescCtx = unsafe { core::mem::zeroed() };
    let mut chacha_state = ChachaState {
        x: [0u32; CHACHA_STATE_WORDS],
    };
    let mut miter: bindings::sg_mapping_iter = unsafe { core::mem::zeroed() };
    let mut partial: usize = 0;
    let mut ret: bool = true;
    let mut sl: c_int;
    let mut b: SgBlock = unsafe { core::mem::zeroed() };

    if unlikely(src_len > c_int::MAX as usize) {
        // Mirrors WARN_ON(src_len > INT_MAX): preserve the early-return branch.
        return false;
    }

    unsafe {
        chacha_load_key(b.kiv.k.as_mut_ptr(), key);

        b.kiv.iv[0] = 0u64.to_le();
        b.kiv.iv[1] = nonce.to_le();

        chacha_init(
            &mut chacha_state,
            b.kiv.k.as_ptr(),
            b.kiv.iv.as_ptr().cast::<u8>(),
        );
        chacha20_crypt(
            &mut chacha_state,
            b.block0.as_mut_ptr(),
            pad0,
            size_of_val(&b.block0),
        );
        poly1305_init(&mut poly1305_state, b.block0.as_ptr());

        if unlikely(ad_len != 0) {
            poly1305_update(&mut poly1305_state, ad, ad_len as c_uint);
            if (ad_len & 0xf) != 0 {
                poly1305_update(
                    &mut poly1305_state,
                    pad0,
                    (0x10 - (ad_len & 0xf)) as c_uint,
                );
            }
        }
    }

    let flags: c_uint = (bindings::SG_MITER_TO_SG | bindings::SG_MITER_ATOMIC) as c_uint;

    unsafe {
        bindings::sg_miter_start(&mut miter, src, bindings::sg_nents(src) as c_uint, flags);
    }

    sl = src_len as c_int;
    while sl > 0 && unsafe { bindings::sg_miter_next(&mut miter) } {
        let mut addr = miter.addr as *mut u8;
        let mut length: usize = core::cmp::min(sl as usize, miter.length);

        unsafe {
            if encrypt == 0 {
                poly1305_update(&mut poly1305_state, addr.cast_const(), length as c_uint);
            }

            if unlikely(partial != 0) {
                let l = core::cmp::min(length, CHACHA_BLOCK_SIZE - partial);

                crypto_xor(addr, b.chacha_stream.as_ptr().add(partial), l);
                partial = (partial + l) & (CHACHA_BLOCK_SIZE - 1);

                addr = addr.add(l);
                length -= l;
            }

            if likely(length >= CHACHA_BLOCK_SIZE || length == sl as usize) {
                let mut l = length;

                if unlikely(length < sl as usize) {
                    l &= !(CHACHA_BLOCK_SIZE - 1);
                }
                chacha20_crypt(&mut chacha_state, addr, addr.cast_const(), l);
                addr = addr.add(l);
                length -= l;
            }

            if unlikely(length > 0) {
                chacha20_crypt(
                    &mut chacha_state,
                    b.chacha_stream.as_mut_ptr(),
                    pad0,
                    CHACHA_BLOCK_SIZE,
                );
                crypto_xor(addr, b.chacha_stream.as_ptr(), length);
                partial = length;
            }

            if encrypt != 0 {
                poly1305_update(
                    &mut poly1305_state,
                    miter.addr as *const u8,
                    core::cmp::min(sl as usize, miter.length) as c_uint,
                );
            }

            sl -= miter.length as c_int;
        }
    }

    unsafe {
        if (src_len & 0xf) != 0 {
            poly1305_update(
                &mut poly1305_state,
                pad0,
                (0x10 - (src_len & 0xf)) as c_uint,
            );
        }

        b.lens = [(ad_len as u64).to_le(), (src_len as u64).to_le()];
        poly1305_update(
            &mut poly1305_state,
            b.lens.as_ptr().cast::<u8>(),
            size_of_val(&b.lens) as c_uint,
        );

        if likely(sl <= -(POLY1305_DIGEST_SIZE as c_int)) {
            if encrypt != 0 {
                let tag_ptr = (miter.addr as *mut u8)
                    .add(miter.length)
                    .offset(sl as isize);
                poly1305_final(&mut poly1305_state, tag_ptr);
                ret = true;
            } else {
                poly1305_final(&mut poly1305_state, b.mac[0].as_mut_ptr());
                let tag_ptr = (miter.addr as *mut u8)
                    .add(miter.length)
                    .offset(sl as isize);
                ret = crypto_memneq(b.mac[0].as_ptr(), tag_ptr, POLY1305_DIGEST_SIZE) == 0;
            }
        }

        bindings::sg_miter_stop(&mut miter);

        if unlikely(sl > -(POLY1305_DIGEST_SIZE as c_int)) {
            poly1305_final(&mut poly1305_state, b.mac[1].as_mut_ptr());
            let enc_idx = if encrypt != 0 { 1usize } else { 0usize };
            bindings::sg_copy_buffer(
                src,
                bindings::sg_nents(src) as c_uint,
                b.mac[enc_idx].as_mut_ptr().cast::<c_void>(),
                size_of_val(&b.mac[1]),
                src_len as isize,
                encrypt == 0,
            );
            ret = encrypt != 0
                || crypto_memneq(b.mac[0].as_ptr(), b.mac[1].as_ptr(), POLY1305_DIGEST_SIZE) == 0;
        }

        chacha_zeroize_state(&mut chacha_state);
        memzero_explicit_bytes((&mut b as *mut SgBlock).cast::<u8>(), size_of_val(&b));
    }

    ret
}

/// # Safety
///
/// Caller must uphold the pointer, key, nonce and length contract of the C API.
#[no_mangle]
pub unsafe extern "C" fn chacha20poly1305_encrypt_sg_inplace(
    src: *mut bindings::scatterlist,
    src_len: usize,
    ad: *const u8,
    ad_len: usize,
    nonce: u64,
    key: *const u8,
) -> bool {
    unsafe { chacha20poly1305_crypt_sg_inplace(src, src_len, ad, ad_len, nonce, key, 1) }
}

/// # Safety
///
/// Caller must uphold the pointer, key, nonce and length contract of the C API.
#[no_mangle]
pub unsafe extern "C" fn chacha20poly1305_decrypt_sg_inplace(
    src: *mut bindings::scatterlist,
    src_len: usize,
    ad: *const u8,
    ad_len: usize,
    nonce: u64,
    key: *const u8,
) -> bool {
    if unlikely(src_len < POLY1305_DIGEST_SIZE) {
        return false;
    }

    unsafe {
        chacha20poly1305_crypt_sg_inplace(
            src,
            src_len - POLY1305_DIGEST_SIZE,
            ad,
            ad_len,
            nonce,
            key,
            0,
        )
    }
}

kernel::export_c_symbol!(chacha20poly1305_encrypt);
kernel::export_c_symbol!(xchacha20poly1305_encrypt);
kernel::export_c_symbol!(chacha20poly1305_decrypt);
kernel::export_c_symbol!(xchacha20poly1305_decrypt);
kernel::export_c_symbol!(chacha20poly1305_encrypt_sg_inplace);
kernel::export_c_symbol!(chacha20poly1305_decrypt_sg_inplace);

#[kunit_tests(chacha20poly1305_rust)]
mod tests {
    use super::*;

    #[test]
    fn rfc8439_2_8_2() {
        // RFC 8439 Section 2.8.2 AEAD test vector.
        let key: [u8; 32] = [
            0x80, 0x81, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x8b, 0x8c, 0x8d,
            0x8e, 0x8f, 0x90, 0x91, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0x9b,
            0x9c, 0x9d, 0x9e, 0x9f,
        ];
        let aad: [u8; 12] = [
            0x50, 0x51, 0x52, 0x53, 0xc0, 0xc1, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7,
        ];
        let plaintext: &[u8; 114] = b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";
        let expected_ciphertext: [u8; 114] = [
            0xd3, 0x1a, 0x8d, 0x34, 0x64, 0x8e, 0x60, 0xdb, 0x7b, 0x86, 0xaf, 0xbc, 0x53, 0xef,
            0x7e, 0xc2, 0xa4, 0xad, 0xed, 0x51, 0x29, 0x6e, 0x08, 0xfe, 0xa9, 0xe2, 0xb5, 0xa7,
            0x36, 0xee, 0x62, 0xd6, 0x3d, 0xbe, 0xa4, 0x5e, 0x8c, 0xa9, 0x67, 0x12, 0x82, 0xfa,
            0xfb, 0x69, 0xda, 0x92, 0x72, 0x8b, 0x1a, 0x71, 0xde, 0x0a, 0x9e, 0x06, 0x0b, 0x29,
            0x05, 0xd6, 0xa5, 0xb6, 0x7e, 0xcd, 0x3b, 0x36, 0x92, 0xdd, 0xbd, 0x7f, 0x2d, 0x77,
            0x8b, 0x8c, 0x98, 0x03, 0xae, 0xe3, 0x28, 0x09, 0x1b, 0x58, 0xfa, 0xb3, 0x24, 0xe4,
            0xfa, 0xd6, 0x75, 0x94, 0x55, 0x85, 0x80, 0x8b, 0x48, 0x31, 0xd7, 0xbc, 0x3f, 0xf4,
            0xde, 0xf0, 0x8e, 0x4b, 0x7a, 0x9d, 0xe5, 0x76, 0xd2, 0x65, 0x86, 0xce, 0xc6, 0x4b,
            0x61, 0x16,
        ];
        let expected_tag: [u8; 16] = [
            0x1a, 0xe1, 0x0b, 0x59, 0x4f, 0x09, 0xe2, 0x6a, 0x7e, 0x90, 0x2e, 0xcb, 0xd0, 0x60,
            0x06, 0x91,
        ];

        // chacha_init expects counter(LE32) || 96-bit nonce. The helper uses
        // counter 0 for the Poly1305 key block and counter 1 for the data.
        let mut state = ChachaState {
            x: [0u32; CHACHA_STATE_WORDS],
        };
        let mut k = [0u32; CHACHA_KEY_WORDS];
        unsafe {
            chacha_load_key(k.as_mut_ptr(), key.as_ptr());
        }
        let iv: [u8; 16] = [
            0x00, 0x00, 0x00, 0x00, // counter = 0
            0x07, 0x00, 0x00, 0x00, // nonce[0..4]
            0x40, 0x41, 0x42, 0x43, // nonce[4..8]
            0x44, 0x45, 0x46, 0x47, // nonce[8..12]
        ];
        unsafe {
            chacha_init(&mut state, k.as_ptr(), iv.as_ptr());
        }

        let mut out = [0u8; 114 + 16];
        unsafe {
            __chacha20poly1305_encrypt(
                out.as_mut_ptr(),
                plaintext.as_ptr(),
                plaintext.len(),
                aad.as_ptr(),
                aad.len(),
                &mut state,
            );
        }

        assert_eq!(&out[..114], &expected_ciphertext[..]);
        assert_eq!(&out[114..], &expected_tag[..]);
    }

    #[test]
    fn decrypt_round_trip() {
        let key = [0x42u8; 32];
        let nonce: u64 = 0x1122_3344_5566_7788;
        let aad = b"associated data";
        let plaintext = b"hello chacha20poly1305 from rust";

        let mut ct = [0u8; 32 + 16];
        let mut pt = [0u8; 32];
        unsafe {
            chacha20poly1305_encrypt(
                ct.as_mut_ptr(),
                plaintext.as_ptr(),
                plaintext.len(),
                aad.as_ptr(),
                aad.len(),
                nonce,
                key.as_ptr(),
            );
            let ok = chacha20poly1305_decrypt(
                pt.as_mut_ptr(),
                ct.as_ptr(),
                ct.len(),
                aad.as_ptr(),
                aad.len(),
                nonce,
                key.as_ptr(),
            );
            assert!(ok);
        }
        assert_eq!(&pt[..], &plaintext[..]);
    }

    #[test]
    fn tampered_tag_rejected() {
        let key = [0x11u8; 32];
        let nonce: u64 = 0x0102_0304_0506_0708;
        let aad = b"aad";
        let plaintext = b"secret message";

        let mut ct = [0u8; 14 + 16];
        let mut pt = [0u8; 14];
        unsafe {
            chacha20poly1305_encrypt(
                ct.as_mut_ptr(),
                plaintext.as_ptr(),
                plaintext.len(),
                aad.as_ptr(),
                aad.len(),
                nonce,
                key.as_ptr(),
            );
            // Tamper with the authentication tag.
            ct[14] ^= 0x01;
            let ok = chacha20poly1305_decrypt(
                pt.as_mut_ptr(),
                ct.as_ptr(),
                ct.len(),
                aad.as_ptr(),
                aad.len(),
                nonce,
                key.as_ptr(),
            );
            assert!(!ok);
        }
    }

    #[test]
    fn xchacha_round_trip() {
        let key = [0x55u8; 32];
        let nonce = [0x99u8; 24];
        let aad = b"xchacha aad";
        let plaintext = b"xchacha20poly1305 round trip";

        let mut ct = [0u8; 28 + 16];
        let mut pt = [0u8; 28];
        unsafe {
            xchacha20poly1305_encrypt(
                ct.as_mut_ptr(),
                plaintext.as_ptr(),
                plaintext.len(),
                aad.as_ptr(),
                aad.len(),
                nonce.as_ptr(),
                key.as_ptr(),
            );
            let ok = xchacha20poly1305_decrypt(
                pt.as_mut_ptr(),
                ct.as_ptr(),
                ct.len(),
                aad.as_ptr(),
                aad.len(),
                nonce.as_ptr(),
                key.as_ptr(),
            );
            assert!(ok);
        }
        assert_eq!(&pt[..], &plaintext[..]);
    }

    fn sg_alloc(len: usize) -> *mut u8 {
        unsafe {
            let p = bindings::__kmalloc_noprof(len, bindings::GFP_KERNEL) as *mut u8;
            assert!(!p.is_null());
            p
        }
    }

    unsafe fn sg_free(p: *mut u8) {
        unsafe { bindings::kfree(p.cast::<c_void>()) };
    }

    unsafe fn sg_one(buf: *mut u8, len: usize) -> bindings::scatterlist {
        let mut sg: bindings::scatterlist = unsafe { core::mem::zeroed() };
        unsafe {
            bindings::sg_init_one(&mut sg, buf.cast::<c_void>(), len as c_uint);
        }
        sg
    }

    #[test]
    fn sg_inplace_matches_linear() {
        const PT_LEN: usize = 58;
        const TOTAL: usize = PT_LEN + POLY1305_DIGEST_SIZE;
        let key = [0x80u8; 32];
        let nonce: u64 = 0x4746_4544_4342_4140;
        let aad = b"sg aad";
        let plaintext: &[u8; PT_LEN] =
            b"scatterlist in-place encryption must match the linear path";

        let mut linear = [0u8; TOTAL];
        unsafe {
            chacha20poly1305_encrypt(
                linear.as_mut_ptr(),
                plaintext.as_ptr(),
                PT_LEN,
                aad.as_ptr(),
                aad.len(),
                nonce,
                key.as_ptr(),
            );
        }

        let buf = sg_alloc(TOTAL);
        unsafe {
            core::ptr::copy_nonoverlapping(plaintext.as_ptr(), buf, PT_LEN);
            let mut sg = sg_one(buf, TOTAL);
            let ok = chacha20poly1305_encrypt_sg_inplace(
                &mut sg,
                PT_LEN,
                aad.as_ptr(),
                aad.len(),
                nonce,
                key.as_ptr(),
            );
            assert!(ok);
            let mut got = [0u8; TOTAL];
            core::ptr::copy_nonoverlapping(buf, got.as_mut_ptr(), TOTAL);
            assert_eq!(got, linear);
            sg_free(buf);
        }
    }

    #[test]
    fn sg_inplace_round_trip() {
        const PT_LEN: usize = 30;
        const TOTAL: usize = PT_LEN + POLY1305_DIGEST_SIZE;
        let key = [0x23u8; 32];
        let nonce: u64 = 0x0102_0304_0506_0708;
        let aad = b"sgr";
        let plaintext: &[u8; PT_LEN] = b"scatterlist round trip payload";

        let buf = sg_alloc(TOTAL);
        unsafe {
            core::ptr::copy_nonoverlapping(plaintext.as_ptr(), buf, PT_LEN);
            let mut sg = sg_one(buf, TOTAL);
            assert!(chacha20poly1305_encrypt_sg_inplace(
                &mut sg,
                PT_LEN,
                aad.as_ptr(),
                aad.len(),
                nonce,
                key.as_ptr(),
            ));
            let mut sg = sg_one(buf, TOTAL);
            let ok = chacha20poly1305_decrypt_sg_inplace(
                &mut sg,
                TOTAL,
                aad.as_ptr(),
                aad.len(),
                nonce,
                key.as_ptr(),
            );
            assert!(ok);
            let mut got = [0u8; PT_LEN];
            core::ptr::copy_nonoverlapping(buf, got.as_mut_ptr(), PT_LEN);
            assert_eq!(&got[..], &plaintext[..]);
            sg_free(buf);
        }
    }

    #[test]
    fn sg_inplace_tampered_tag_rejected() {
        const PT_LEN: usize = 16;
        const TOTAL: usize = PT_LEN + POLY1305_DIGEST_SIZE;
        let key = [0x31u8; 32];
        let nonce: u64 = 0xdead_beef_cafe_f00d;
        let aad = b"tamper";
        let plaintext = b"0123456789abcdef";

        let buf = sg_alloc(TOTAL);
        unsafe {
            core::ptr::copy_nonoverlapping(plaintext.as_ptr(), buf, PT_LEN);
            let mut sg = sg_one(buf, TOTAL);
            assert!(chacha20poly1305_encrypt_sg_inplace(
                &mut sg,
                PT_LEN,
                aad.as_ptr(),
                aad.len(),
                nonce,
                key.as_ptr(),
            ));
            *buf.add(PT_LEN) ^= 0x01;
            let mut sg = sg_one(buf, TOTAL);
            let ok = chacha20poly1305_decrypt_sg_inplace(
                &mut sg,
                TOTAL,
                aad.as_ptr(),
                aad.len(),
                nonce,
                key.as_ptr(),
            );
            assert!(!ok);
            sg_free(buf);
        }
    }

    #[test]
    fn sg_inplace_empty_plaintext_matches_linear() {
        // src_len == 0 exercises the sg_copy_buffer tag-placement branch.
        const TOTAL: usize = POLY1305_DIGEST_SIZE;
        let key = [0x77u8; 32];
        let nonce: u64 = 0x1122_3344_5566_7788;
        let aad = b"empty";

        let mut linear = [0u8; TOTAL];
        let empty = [0u8; 1];
        unsafe {
            chacha20poly1305_encrypt(
                linear.as_mut_ptr(),
                empty.as_ptr(),
                0,
                aad.as_ptr(),
                aad.len(),
                nonce,
                key.as_ptr(),
            );
        }

        let buf = sg_alloc(TOTAL);
        unsafe {
            let mut sg = sg_one(buf, TOTAL);
            let ok = chacha20poly1305_encrypt_sg_inplace(
                &mut sg,
                0,
                aad.as_ptr(),
                aad.len(),
                nonce,
                key.as_ptr(),
            );
            assert!(ok);
            let mut got = [0u8; TOTAL];
            core::ptr::copy_nonoverlapping(buf, got.as_mut_ptr(), TOTAL);
            assert_eq!(got, linear);
            sg_free(buf);
        }
    }
}

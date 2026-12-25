// SPDX-License-Identifier: GPL-2.0-or-later
//! crypto/cipher.c — exact Rust transcription (batch 0219).
//!
//! Single-block cipher operations: crypto_cipher_setkey +
//! encrypt_one/decrypt_one with the unaligned bounce-buffer paths.
//!
//! Composition resolutions (object-verified against pristine cipher.o):
//! - crypto_cipher_alg/alignmask/blocksize/tfm accessors compile to pure
//!   offset arithmetic. Struct offsets object-verified: crypto_tfm.__crt_alg
//!   @ 0x18, crypto_alg.cra_blocksize @ 0x24, cra_alignmask @ 0x2c,
//!   cra_u.cipher @ 0x148 (cia_min_keysize 0x148 / cia_max_keysize 0x14c /
//!   cia_setkey 0x150 / cia_encrypt 0x158 / cia_decrypt 0x160 — all match
//!   pristine disassembly). crypto_tfm/crypto_alg/cipher_alg are not
//!   bindgen-exposed: exact-layout repr(C) mirrors below (corpus precedent:
//!   ecdh_helper KppSecret).
//! - crypto_cipher { struct crypto_tfm base; }: base at offset 0 — cipher
//!   pointer == tfm pointer, matching upstream's address-of composition.
//! - kmalloc(absize, GFP_ATOMIC) dynamic-size path: direct __kmalloc_noprof
//!   extern call (no constant-size folding chain). GFP_ATOMIC = 2080
//!   bindgen-verified, matches pristine immediate 0x820.
//! - ALIGN(x, a+1): object-verified add/not/and composition.
//! - cia_setkey/encrypt/decrypt fn-pointer calls: unconditional indirect
//!   calls, no NULL test (corpus rule).
//! - memcpy/kfree_sensitive: extern consumption exactly as upstream.
//! - MAX_CIPHER_BLOCKSIZE 16 / MAX_CIPHER_ALIGNMASK 15 (algapi.h).
//! - setkey_unaligned is upstream-static; LLVM inlines it into setkey in
//!   the pristine object — optimizer-domain, transcribed as a separate
//!   internal fn (corpus precedent).
//!
//! Exports: EXPORT_SYMBOL_NS_GPL ×3 — GPL license + "CRYPTO_INTERNAL"
//! namespace. No macro variant exists in rust/kernel/export.rs; exact
//! upstream record layout emitted via global_asm (precedent: iov_iter).
//! Object-verified record format: asciz license + ascii namespace +
//! balign 8 + quad sym — 0x20 stride, section total 0x60.

#![allow(dead_code)]

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};

// ---------------------------------------------------------------------------
// exact-layout mirrors (crypto types not bindgen-exposed).

/// include/linux/crypto.h — struct crypto_tfm, exact field order.
#[repr(C)]
struct crypto_tfm {
    crt_flags: u32,
    node: c_int,
    fb: *mut crypto_tfm,
    exit: Option<unsafe extern "C" fn(*mut crypto_tfm)>,
    __crt_alg: *mut crypto_alg,
    // __crt_ctx[] trailing — never materialized through this mirror.
}

/// include/linux/crypto.h — struct cipher_alg, exact field order.
/// Non-optional fn pointers: unconditional indirect calls upstream.
#[repr(C)]
#[derive(Copy, Clone)]
struct cipher_alg {
    cia_min_keysize: c_uint,
    cia_max_keysize: c_uint,
    cia_setkey: unsafe extern "C" fn(*mut crypto_tfm, *const u8, c_uint) -> c_int,
    cia_encrypt: unsafe extern "C" fn(*mut crypto_tfm, *mut u8, *const u8),
    cia_decrypt: unsafe extern "C" fn(*mut crypto_tfm, *mut u8, *const u8),
}

#[repr(C)]
#[derive(Copy, Clone)]
union cra_u {
    cipher: cipher_alg,
}

/// include/linux/crypto.h — struct crypto_alg, exact field order through
/// cra_u. Trailing cra_init/cra_exit/cra_destroy/cra_module omitted: never
/// accessed here and the union is the last accessed member — interior
/// layout through cra_u is exact (object-verified offsets).
#[repr(C)]
struct crypto_alg {
    cra_list: bindings::list_head,
    cra_users: bindings::list_head,
    cra_flags: u32,
    cra_blocksize: c_uint,
    cra_ctxsize: c_uint,
    cra_alignmask: c_uint,
    cra_reqsize: c_uint,
    cra_priority: c_int,
    cra_refcnt: bindings::refcount_t,
    cra_name: [core::ffi::c_char; 128], // CRYPTO_MAX_ALG_NAME
    cra_driver_name: [core::ffi::c_char; 128],
    cra_type: *const c_void,
    cra_u: cra_u,
}

/// include/linux/crypto.h — struct crypto_cipher { struct crypto_tfm base; }.
#[repr(C)]
pub struct crypto_cipher {
    base: crypto_tfm,
}

// ---------------------------------------------------------------------------
// upstream inline accessors (crypto/internal/cipher.h, linux/crypto.h) —
// compile to pure offset arithmetic.

/// crypto_cipher_tfm: &tfm->base — address identity at offset 0.
#[inline]
unsafe fn crypto_cipher_tfm(tfm: *mut crypto_cipher) -> *mut crypto_tfm {
    unsafe { &mut (*tfm).base }
}

/// crypto_cipher_alg: &crypto_cipher_tfm(tfm)->__crt_alg->cra_cipher —
/// cra_cipher is the cra_u.cipher union member.
#[inline]
unsafe fn crypto_cipher_alg(tfm: *mut crypto_cipher) -> *mut cipher_alg {
    unsafe { &mut (*(*crypto_cipher_tfm(tfm)).__crt_alg).cra_u.cipher as *mut cipher_alg }
}

/// crypto_cipher_alignmask: crypto_tfm_alg(tfm)->cra_alignmask.
#[inline]
unsafe fn crypto_cipher_alignmask(tfm: *mut crypto_cipher) -> c_ulong {
    unsafe { (*(*crypto_cipher_tfm(tfm)).__crt_alg).cra_alignmask as c_ulong }
}

/// crypto_cipher_blocksize: crypto_tfm_alg(tfm)->cra_blocksize.
#[inline]
unsafe fn crypto_cipher_blocksize(tfm: *mut crypto_cipher) -> c_uint {
    unsafe { (*(*crypto_cipher_tfm(tfm)).__crt_alg).cra_blocksize }
}

// ---------------------------------------------------------------------------

#[allow(improper_ctypes)]
extern "C" {
    fn __kmalloc_noprof(size: usize, flags: c_uint) -> *mut c_void;
    fn kfree_sensitive(p: *const c_void);
    fn memcpy(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void;
}

const GFP_ATOMIC: c_uint = 2080; // bindgen-verified exact value
const MAX_CIPHER_BLOCKSIZE: usize = 16;
const MAX_CIPHER_ALIGNMASK: usize = 15;

/// ALIGN(x, a): (x + (a - 1)) & !(a - 1) — object-verified composition
/// (compiler emits add/not/and on the alignmask form).
#[inline]
fn align_up(x: c_ulong, a: c_ulong) -> c_ulong {
    x.wrapping_add(a - 1) & !(a - 1)
}

/// setkey_unaligned — exact; upstream-static.
unsafe fn setkey_unaligned(
    tfm: *mut crypto_cipher,
    key: *const u8,
    keylen: c_uint,
) -> c_int {
    let cia = unsafe { crypto_cipher_alg(tfm) };
    let alignmask = unsafe { crypto_cipher_alignmask(tfm) };
    let absize = (keylen as c_ulong).wrapping_add(alignmask);
    let buffer = unsafe { __kmalloc_noprof(absize as usize, GFP_ATOMIC) } as *mut u8;
    if buffer.is_null() {
        return -12; // -ENOMEM
    }
    let alignbuffer = align_up(buffer as c_ulong, alignmask.wrapping_add(1)) as *mut u8;
    unsafe {
        memcpy(
            alignbuffer as *mut c_void,
            key as *const c_void,
            keylen as usize,
        )
    };
    let ret = unsafe { ((*cia).cia_setkey)(crypto_cipher_tfm(tfm), alignbuffer, keylen) };
    unsafe { kfree_sensitive(buffer as *const c_void) };
    ret
}

/// crypto_cipher_setkey — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_cipher_setkey(
    tfm: *mut crypto_cipher,
    key: *const u8,
    keylen: c_uint,
) -> c_int {
    let cia = unsafe { crypto_cipher_alg(tfm) };
    let alignmask = unsafe { crypto_cipher_alignmask(tfm) };

    if keylen < unsafe { (*cia).cia_min_keysize } || keylen > unsafe { (*cia).cia_max_keysize } {
        return -22; // -EINVAL
    }

    if (key as c_ulong) & alignmask != 0 {
        return unsafe { setkey_unaligned(tfm, key, keylen) };
    }

    unsafe { ((*cia).cia_setkey)(crypto_cipher_tfm(tfm), key, keylen) }
}

/// cipher_crypt_one — exact; upstream-static-inline, transcribed as an
/// internal fn shared by encrypt_one/decrypt_one (LLVM folding decides
/// inlining exactly as upstream — optimizer domain).
#[inline]
unsafe fn cipher_crypt_one(tfm: *mut crypto_cipher, dst: *mut u8, src: *const u8, enc: bool) {
    let alignmask = unsafe { crypto_cipher_alignmask(tfm) };
    let cia = unsafe { crypto_cipher_alg(tfm) };
    let f = if enc {
        unsafe { (*cia).cia_encrypt }
    } else {
        unsafe { (*cia).cia_decrypt }
    };

    if ((dst as c_ulong) | (src as c_ulong)) & alignmask != 0 {
        let bs = unsafe { crypto_cipher_blocksize(tfm) } as usize;
        let mut buffer = [0u8; MAX_CIPHER_BLOCKSIZE + MAX_CIPHER_ALIGNMASK];
        let tmp = align_up(buffer.as_mut_ptr() as c_ulong, alignmask.wrapping_add(1)) as *mut u8;

        unsafe { memcpy(tmp as *mut c_void, src as *const c_void, bs) };
        unsafe { f(crypto_cipher_tfm(tfm), tmp, tmp) };
        unsafe { memcpy(dst as *mut c_void, tmp as *const c_void, bs) };
    } else {
        unsafe { f(crypto_cipher_tfm(tfm), dst, src) };
    }
}

/// crypto_cipher_encrypt_one — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_cipher_encrypt_one(
    tfm: *mut crypto_cipher,
    dst: *mut u8,
    src: *const u8,
) {
    unsafe { cipher_crypt_one(tfm, dst, src, true) };
}

/// crypto_cipher_decrypt_one — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_cipher_decrypt_one(
    tfm: *mut crypto_cipher,
    dst: *mut u8,
    src: *const u8,
) {
    unsafe { cipher_crypt_one(tfm, dst, src, false) };
}

// EXPORT_SYMBOL_NS_GPL ×3 — exact upstream record layout, object-verified:
// asciz license + ascii namespace + balign 8 + quad — 0x20 stride each.
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_crypto_cipher_setkey:",
    ".asciz \"GPL\"",
    ".ascii \"CRYPTO_INTERNAL\\0\"",
    ".balign 8",
    ".quad crypto_cipher_setkey",
    "__export_symbol_crypto_cipher_encrypt_one:",
    ".asciz \"GPL\"",
    ".ascii \"CRYPTO_INTERNAL\\0\"",
    ".balign 8",
    ".quad crypto_cipher_encrypt_one",
    "__export_symbol_crypto_cipher_decrypt_one:",
    ".asciz \"GPL\"",
    ".ascii \"CRYPTO_INTERNAL\\0\"",
    ".balign 8",
    ".quad crypto_cipher_decrypt_one",
    ".previous",
);

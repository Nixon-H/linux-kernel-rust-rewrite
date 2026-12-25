// SPDX-License-Identifier: GPL-2.0-or-later
//! crypto/ecb.c — exact Rust transcription (batch 0227).
//!
//! ECB mode template: lskcipher instantiation with the simple2 local
//! variants plus the shared-simple fallback composition.
//!
//! Composition resolutions (object-verified against pristine ecb.o):
//! - lskcipher_alg: setkey@0 encrypt@8 decrypt@0x10 init@0x18 exit@0x20,
//!   co@0x28 (min/max/ivsize@0x30/chunksize/statesize), co.base@0x40 —
//!   object-verified: ivsize=0 write at inst+0x38, cra_ctxsize copy at
//!   inst+0x70 (co.base.cra_ctxsize = 0x40+0x28).
//! - crypto_instance sizeof 0x1a0 (alg 0x188 + tmpl 8 + hlist/spawns
//!   union 16); instance ctx at inst+0x1e8 — algebra closes against
//!   init_tfm's movl $0x1a0 constant and create's leaq 0x1e8.
//! - crypto_lskcipher ctx at tfm+0x20 (__crt_ctx); cipher spawn type=1
//!   mask=0xf — init_tfm object-verified immediates.
//! - alloc sizeof(inst)+sizeof(spawn) = 0x218 constant-size cache
//!   composition via rust/helpers/crypto_ecb.c shim.
//! - crypto_ecb_tmpl: 208-byte static — object-verified size.
//! - module_init initcall6 self-relative emission (decompress pattern);
//!   THIS_MODULE NULL for built-in.
//! - alloc_instance_simple2 inlined into create2 (single-caller static —
//!   LLVM reproduces given exact structure).

#![allow(dead_code)]
#![allow(missing_docs)]
#![allow(non_upper_case_globals)]
#![allow(private_interfaces)]

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_void};

// ---------------------------------------------------------------------------
// exact-layout mirrors.

#[repr(C)]
pub struct crypto_tfm {
    crt_flags: u32,
    node: c_int,
    fb: *mut crypto_tfm,
    exit: Option<unsafe extern "C" fn(*mut crypto_tfm)>,
    __crt_alg: *mut crypto_alg,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct cipher_alg {
    cia_min_keysize: c_uint,
    cia_max_keysize: c_uint,
    cia_setkey: unsafe extern "C" fn(*mut crypto_tfm, *const u8, c_uint) -> c_int,
    cia_encrypt: unsafe extern "C" fn(*mut crypto_tfm, *mut u8, *const u8),
    cia_decrypt: unsafe extern "C" fn(*mut crypto_tfm, *mut u8, *const u8),
}

#[repr(C)]
#[derive(Copy, Clone)]
pub union cra_u {
    pub cipher: cipher_alg,
}

#[repr(C)]
pub struct crypto_alg {
    cra_list: bindings::list_head,
    cra_users: bindings::list_head,
    cra_flags: u32,
    cra_blocksize: c_uint,
    cra_ctxsize: c_uint,
    cra_alignmask: c_uint,
    cra_reqsize: c_uint,
    cra_priority: c_int,
    cra_refcnt: bindings::refcount_t,
    cra_name: [core::ffi::c_char; 128],
    cra_driver_name: [core::ffi::c_char; 128],
    cra_type: *const c_void,
    cra_u: cra_u,
    cra_init: Option<unsafe extern "C" fn(*mut crypto_tfm) -> c_int>,
    cra_exit: Option<unsafe extern "C" fn(*mut crypto_tfm)>,
    cra_destroy: Option<unsafe extern "C" fn(*mut crypto_alg)>,
    cra_module: *mut c_void,
}

/// include/crypto/skcipher.h — struct crypto_lskcipher.
#[repr(C)]
pub struct crypto_lskcipher {
    base: crypto_tfm,
}

/// include/crypto/skcipher.h — struct lskcipher_alg exact field order:
/// 5 fn pointers then skcipher_alg_common (5 u32 + crypto_alg base).
#[repr(C)]
pub struct lskcipher_alg {
    setkey: Option<unsafe extern "C" fn(*mut crypto_lskcipher, *const u8, c_uint) -> c_int>,
    encrypt: Option<unsafe extern "C" fn(*mut crypto_lskcipher, *const u8, *mut u8, c_uint, *mut u8, u32) -> c_int>,
    decrypt: Option<unsafe extern "C" fn(*mut crypto_lskcipher, *const u8, *mut u8, c_uint, *mut u8, u32) -> c_int>,
    init: Option<unsafe extern "C" fn(*mut crypto_lskcipher) -> c_int>,
    exit: Option<unsafe extern "C" fn(*mut crypto_lskcipher)>,
    min_keysize: c_uint,
    max_keysize: c_uint,
    ivsize: c_uint,
    chunksize: c_uint,
    statesize: c_uint,
    base: crypto_alg,
}

/// include/crypto/algapi.h — struct crypto_instance (sizeof 0x1a0
/// object-verified: alg 0x188 + tmpl + 16-byte list/spawns union).
#[repr(C)]
pub struct crypto_instance {
    alg: crypto_alg,
    tmpl: *mut crypto_template,
    u: crypto_instance_u,
    // __ctx flexible tail follows.
}

#[repr(C)]
#[derive(Copy, Clone)]
union crypto_instance_u {
    list: core::mem::ManuallyDrop<bindings::hlist_node>,
    spawns: *mut crypto_spawn,
}

#[repr(C)]
pub struct crypto_spawn {
    list: bindings::list_head,
    alg: *mut crypto_alg,
    u: crypto_spawn_u,
    frontend: *const c_void,
    mask: u32,
    dead: bool,
    registered: bool,
}

#[repr(C)]
#[derive(Copy, Clone)]
union crypto_spawn_u {
    inst: *mut crypto_instance,
    next: *mut crypto_spawn,
}

/// include/crypto/internal/cipher.h — struct crypto_cipher_spawn.
#[repr(C)]
pub struct crypto_cipher_spawn {
    base: crypto_spawn,
}

/// include/crypto/internal/skcipher.h — struct lskcipher_instance.
/// union{ s{ head[0x40], base }, alg } at offset 8 — object-verified
/// algebra (s.base at inst+0x48; ctx at inst+0x1e8).
#[repr(C)]
pub struct lskcipher_instance {
    free: Option<unsafe extern "C" fn(*mut lskcipher_instance)>,
    u: lskcipher_instance_u,
}

#[repr(C)]
union lskcipher_instance_u {
    s: core::mem::ManuallyDrop<lskcipher_instance_s>,
    alg: core::mem::ManuallyDrop<lskcipher_alg>,
}

#[repr(C)]
struct lskcipher_instance_s {
    head: [u8; 0x40],
    base: crypto_instance,
}

/// include/crypto/cipher.h — struct crypto_cipher.
#[repr(C)]
pub struct crypto_cipher {
    base: crypto_tfm,
}

/// include/crypto/algapi.h — struct crypto_template (208 bytes object-
/// verified): list 16 + instances/dead hlist 16 + module 8 + work_struct
/// + create 8 + name 128.
#[repr(C)]
pub struct crypto_template {
    list: bindings::list_head,
    instances: bindings::hlist_head,
    dead: bindings::hlist_head,
    module: *mut c_void,
    free_work: work_struct_mirror,
    create: Option<unsafe extern "C" fn(*mut crypto_template, *mut *mut c_void) -> c_int>,
    name: [core::ffi::c_char; 128],
}

/// work_struct mirror — layout consumed opaquely (template static only).
#[repr(C)]
struct work_struct_mirror {
    data: bindings::atomic_long_t,
    entry: bindings::list_head,
    func: Option<unsafe extern "C" fn(*mut c_void)>,
}

// ---------------------------------------------------------------------------

const CRYPTO_ALG_TYPE_MASK: u32 = 0x0000000f;
const CRYPTO_ALG_TYPE_CIPHER: u32 = 0x00000001;
const CRYPTO_ALG_TYPE_LSKCIPHER: u32 = 0x00000004;
const CRYPTO_TFM_REQ_MASK: u32 = 0x000fff00;
const CRYPTO_LSKCIPHER_FLAG_FINAL: u32 = 0x1;

#[allow(improper_ctypes)]
extern "C" {
    fn crypto_attr_alg_name(tb: *mut c_void) -> *const core::ffi::c_char;
    fn crypto_check_attr_type(tb: *mut *mut c_void, type_: u32, mask: *mut u32) -> c_int;
    fn crypto_cipher_setkey(tfm: *mut crypto_cipher, key: *const u8, keylen: c_uint) -> c_int;
    fn crypto_destroy_tfm(mem: *mut c_void, tfm: *mut crypto_tfm);
    fn crypto_drop_spawn(spawn: *mut crypto_spawn);
    fn crypto_grab_spawn(
        spawn: *mut crypto_spawn,
        inst: *mut crypto_instance,
        name: *const core::ffi::c_char,
        type_: u32,
        mask: u32,
    ) -> c_int;
    fn __crypto_inst_setname(
        inst: *mut crypto_instance,
        name: *const core::ffi::c_char,
        alg: *mut crypto_alg,
    ) -> c_int;
    fn crypto_register_template(tmpl: *mut crypto_template) -> c_int;
    fn crypto_unregister_template(tmpl: *mut crypto_template);
    fn crypto_spawn_tfm(spawn: *mut crypto_spawn, type_: u32, mask: u32) -> *mut crypto_tfm;
    fn kfree(p: *const c_void);
    fn lskcipher_alloc_instance_simple(
        tmpl: *mut crypto_template,
        tb: *mut *mut c_void,
    ) -> *mut lskcipher_instance;
    fn lskcipher_register_instance(
        tmpl: *mut crypto_template,
        inst: *mut lskcipher_instance,
    ) -> c_int;
    fn rust_helper_kzalloc_ecb_instance() -> *mut c_void;
}

// ---------------------------------------------------------------------------
// upstream inline compositions.

/// crypto_lskcipher_alg — exact upstream composition:
/// container_of(crt_alg, lskcipher_alg, co.base) — crt_alg points at
/// co.base (the crypto_instance alg overlay), subtract 0x40 —
/// object-verified: pristine init_tfm spawn arithmetic alg+0x1a0
/// resolves exactly (spawn@inst+0x1e8, co.base@inst+0x48).
#[inline]
unsafe fn crypto_lskcipher_alg(tfm: *mut crypto_lskcipher) -> *mut lskcipher_alg {
    let crt_alg = unsafe { (*(&mut (*tfm).base as *mut crypto_tfm)).__crt_alg };
    (crt_alg as *mut u8).wrapping_sub(0x40) as *mut lskcipher_alg
}

/// lskcipher_alg_instance — container_of(alg, lskcipher_instance, alg) —
/// alg at union offset 8: inst = alg - 8 (object-verified).
#[inline]
unsafe fn lskcipher_alg_instance(lsk: *mut crypto_lskcipher) -> *mut lskcipher_instance {
    let alg = unsafe { crypto_lskcipher_alg(lsk) };
    (alg as *mut u8).wrapping_sub(8) as *mut lskcipher_instance
}

/// crypto_tfm_ctx — tfm->__crt_ctx at tfm+0x20.
#[inline]
unsafe fn crypto_tfm_ctx(tfm: *mut crypto_tfm) -> *mut c_void {
    unsafe { (tfm as *mut u8).add(0x20) as *mut c_void }
}

/// crypto_lskcipher_ctx — exact.
#[inline]
unsafe fn crypto_lskcipher_ctx(tfm: *mut crypto_lskcipher) -> *mut c_void {
    unsafe { crypto_tfm_ctx(&mut (*tfm).base) }
}

/// crypto_instance_ctx — inst->__ctx — instance end at +0x1a0 from alg
/// start (object-verified 0x1a0/0x1e8 algebra).
#[inline]
unsafe fn crypto_instance_ctx(inst: *mut crypto_instance) -> *mut c_void {
    unsafe { (inst as *mut u8).add(0x1a0) as *mut c_void }
}

/// lskcipher_crypto_instance — &inst->s.base @ inst+0x48.
#[inline]
unsafe fn lskcipher_crypto_instance(inst: *mut lskcipher_instance) -> *mut crypto_instance {
    (inst as *mut u8).wrapping_add(0x48) as *mut crypto_instance
}

/// lskcipher_instance_ctx — crypto_instance_ctx of s.base.
#[inline]
unsafe fn lskcipher_instance_ctx(inst: *mut lskcipher_instance) -> *mut c_void {
    unsafe { crypto_instance_ctx(lskcipher_crypto_instance(inst)) }
}

/// crypto_lskcipher_spawn_alg — exact upstream composition:
/// container_of(spawn->base.alg, lskcipher_alg, co.base) — spawn alg
/// pointers reference co.base — subtract 0x40.
#[inline]
unsafe fn crypto_lskcipher_spawn_alg(spawn: *mut c_void) -> *mut lskcipher_alg {
    let spawn = spawn as *mut crypto_spawn;
    let alg = unsafe { (*spawn).alg };
    (alg as *mut u8).wrapping_sub(0x40) as *mut lskcipher_alg
}

/// crypto_cipher_tfm — &tfm->base.
#[inline]
unsafe fn crypto_cipher_tfm(tfm: *mut crypto_cipher) -> *mut crypto_tfm {
    unsafe { &mut (*tfm).base }
}

/// crypto_cipher_alg — &crt_alg->cra_cipher (cra_u.cipher @ 0x148).
#[inline]
unsafe fn crypto_cipher_alg(tfm: *mut crypto_cipher) -> *mut cipher_alg {
    let alg = unsafe { (*crypto_cipher_tfm(tfm)).__crt_alg };
    (alg as *mut u8).wrapping_add(0x148) as *mut cipher_alg
}

/// crypto_cipher_blocksize — crt_alg->cra_blocksize @ 0x24.
#[inline]
unsafe fn crypto_cipher_blocksize(tfm: *mut crypto_cipher) -> c_uint {
    unsafe { (*(*crypto_cipher_tfm(tfm)).__crt_alg).cra_blocksize }
}

/// tfm flags inlines — direct crt_flags manipulation (batch-verified).
#[inline]
unsafe fn crypto_tfm_get_flags(tfm: *mut crypto_tfm) -> u32 {
    unsafe { (*tfm).crt_flags }
}

#[inline]
unsafe fn crypto_cipher_clear_flags(tfm: *mut crypto_cipher, flags: u32) {
    unsafe { (*crypto_cipher_tfm(tfm)).crt_flags &= !flags };
}

#[inline]
unsafe fn crypto_cipher_set_flags(tfm: *mut crypto_cipher, flags: u32) {
    unsafe { (*crypto_cipher_tfm(tfm)).crt_flags |= flags };
}

#[inline]
unsafe fn crypto_lskcipher_get_flags(tfm: *mut crypto_lskcipher) -> u32 {
    unsafe { crypto_tfm_get_flags(&mut (*tfm).base) }
}

/// __crypto_cipher_cast — container_of(tfm, crypto_cipher, base) — base@0.
#[inline]
unsafe fn __crypto_cipher_cast(tfm: *mut crypto_tfm) -> *mut crypto_cipher {
    tfm as *mut crypto_cipher
}

/// crypto_spawn_cipher — exact composition (type=1 mask=0xf object-verified).
#[inline]
unsafe fn crypto_spawn_cipher(spawn: *mut crypto_cipher_spawn) -> *mut crypto_cipher {
    unsafe { __crypto_cipher_cast(crypto_spawn_tfm(&mut (*spawn).base, CRYPTO_ALG_TYPE_CIPHER, CRYPTO_ALG_TYPE_MASK)) }
}

/// crypto_free_cipher — crypto_destroy_tfm composition.
#[inline]
unsafe fn crypto_free_cipher(tfm: *mut crypto_cipher) {
    unsafe { crypto_destroy_tfm(tfm as *mut c_void, crypto_cipher_tfm(tfm)) };
}

#[inline]
fn is_err(ptr: *const c_void) -> bool {
    (ptr as usize) >= (-4095isize) as usize
}

#[inline]
fn err_ptr(err: c_int) -> *mut c_void {
    err as isize as usize as *mut c_void
}

#[inline]
fn ptr_err(ptr: *const c_void) -> c_int {
    ptr as usize as c_int
}

// ---------------------------------------------------------------------------

/// crypto_ecb_crypt — exact; upstream-static.
unsafe fn crypto_ecb_crypt(
    cipher: *mut crypto_cipher,
    mut src: *const u8,
    mut dst: *mut u8,
    mut nbytes: c_uint,
    final_: bool,
    f: unsafe extern "C" fn(*mut crypto_tfm, *mut u8, *const u8),
) -> c_int {
    let bsize = unsafe { crypto_cipher_blocksize(cipher) };

    while nbytes >= bsize {
        unsafe { f(crypto_cipher_tfm(cipher), dst, src) };
        src = unsafe { src.add(bsize as usize) };
        dst = unsafe { dst.add(bsize as usize) };
        nbytes = nbytes.wrapping_sub(bsize);
    }

    if nbytes != 0 && final_ {
        -22 // -EINVAL
    } else {
        nbytes as c_int
    }
}

/// crypto_ecb_encrypt2 — exact; upstream-static.
unsafe extern "C" fn crypto_ecb_encrypt2(
    tfm: *mut crypto_lskcipher,
    src: *const u8,
    dst: *mut u8,
    len: c_uint,
    iv: *mut u8,
    flags: u32,
) -> c_int {
    let ctx = unsafe { crypto_lskcipher_ctx(tfm) } as *mut *mut crypto_cipher;
    let cipher = unsafe { *ctx };
    let _ = iv; // upstream ignores iv — parameter part of the exact ABI

    unsafe {
        crypto_ecb_crypt(
            cipher,
            src,
            dst,
            len,
            flags & CRYPTO_LSKCIPHER_FLAG_FINAL != 0,
            (*crypto_cipher_alg(cipher)).cia_encrypt,
        )
    }
}

/// crypto_ecb_decrypt2 — exact; upstream-static.
unsafe extern "C" fn crypto_ecb_decrypt2(
    tfm: *mut crypto_lskcipher,
    src: *const u8,
    dst: *mut u8,
    len: c_uint,
    iv: *mut u8,
    flags: u32,
) -> c_int {
    let ctx = unsafe { crypto_lskcipher_ctx(tfm) } as *mut *mut crypto_cipher;
    let cipher = unsafe { *ctx };
    let _ = iv; // upstream ignores iv — parameter part of the exact ABI

    unsafe {
        crypto_ecb_crypt(
            cipher,
            src,
            dst,
            len,
            flags & CRYPTO_LSKCIPHER_FLAG_FINAL != 0,
            (*crypto_cipher_alg(cipher)).cia_decrypt,
        )
    }
}

/// lskcipher_setkey_simple2 — exact; upstream-static.
unsafe extern "C" fn lskcipher_setkey_simple2(
    tfm: *mut crypto_lskcipher,
    key: *const u8,
    keylen: c_uint,
) -> c_int {
    let ctx = unsafe { crypto_lskcipher_ctx(tfm) } as *mut *mut crypto_cipher;
    let cipher = unsafe { *ctx };

    unsafe { crypto_cipher_clear_flags(cipher, CRYPTO_TFM_REQ_MASK) };
    let f = unsafe { crypto_lskcipher_get_flags(tfm) } & CRYPTO_TFM_REQ_MASK;
    unsafe { crypto_cipher_set_flags(cipher, f) };
    unsafe { crypto_cipher_setkey(cipher, key, keylen) }
}

/// lskcipher_init_tfm_simple2 — exact; upstream-static.
unsafe extern "C" fn lskcipher_init_tfm_simple2(tfm: *mut crypto_lskcipher) -> c_int {
    let inst = unsafe { lskcipher_alg_instance(tfm) };
    let ctx = unsafe { crypto_lskcipher_ctx(tfm) } as *mut *mut crypto_cipher;
    let spawn = unsafe { lskcipher_instance_ctx(inst) } as *mut crypto_cipher_spawn;
    let cipher = unsafe { crypto_spawn_cipher(spawn) };

    if is_err(cipher as *const c_void) {
        return ptr_err(cipher as *const c_void);
    }

    unsafe { *ctx = cipher };
    0
}

/// lskcipher_exit_tfm_simple2 — exact; upstream-static.
unsafe extern "C" fn lskcipher_exit_tfm_simple2(tfm: *mut crypto_lskcipher) {
    let ctx = unsafe { crypto_lskcipher_ctx(tfm) } as *mut *mut crypto_cipher;

    unsafe { crypto_free_cipher(*ctx) };
}

/// lskcipher_free_instance_simple2 — exact; upstream-static.
unsafe extern "C" fn lskcipher_free_instance_simple2(inst: *mut lskcipher_instance) {
    unsafe { crypto_drop_spawn(lskcipher_instance_ctx(inst) as *mut crypto_spawn) };
    unsafe { kfree(inst as *const c_void) };
}

/// lskcipher_alloc_instance_simple2 — exact; upstream-static (inlined
/// into create2 upstream — structure-exact transcription).
unsafe fn lskcipher_alloc_instance_simple2(
    tmpl: *mut crypto_template,
    tb: *mut *mut c_void,
) -> *mut lskcipher_instance {
    let mut mask: u32 = 0;

    let err = unsafe { crypto_check_attr_type(tb, CRYPTO_ALG_TYPE_LSKCIPHER, &mut mask) };
    if err != 0 {
        return err_ptr(err) as *mut lskcipher_instance;
    }

    // kzalloc(sizeof(*inst) + sizeof(*spawn)) — 0x218 cache composition shim.
    let inst = unsafe { rust_helper_kzalloc_ecb_instance() } as *mut lskcipher_instance;
    if inst.is_null() {
        return err_ptr(-12) as *mut lskcipher_instance;
    }

    let spawn = unsafe { lskcipher_instance_ctx(inst) } as *mut crypto_cipher_spawn;
    let name = unsafe { crypto_attr_alg_name(*tb as *mut c_void) };
    let err = unsafe {
        crypto_grab_spawn(
            &mut (*spawn).base,
            lskcipher_crypto_instance(inst),
            name,
            0,
            mask,
        )
    };
    if err != 0 {
        unsafe { lskcipher_free_instance_simple2(inst) };
        return err_ptr(err) as *mut lskcipher_instance;
    }

    let cipher_alg = unsafe { (*spawn).base.alg };
    let err = unsafe {
        __crypto_inst_setname(
            lskcipher_crypto_instance(inst),
            (*tmpl).name.as_ptr(),
            cipher_alg,
        )
    };
    if err != 0 {
        unsafe { lskcipher_free_instance_simple2(inst) };
        return err_ptr(err) as *mut lskcipher_instance;
    }

    unsafe {
        (*inst).free = Some(lskcipher_free_instance_simple2);

        // Default algorithm properties — alg union member at inst+8.
        let alg = &mut (*inst).u as *mut lskcipher_instance_u as *mut lskcipher_alg;
        (*alg).base.cra_blocksize = (*cipher_alg).cra_blocksize;
        (*alg).base.cra_alignmask = (*cipher_alg).cra_alignmask;
        (*alg).base.cra_priority = (*cipher_alg).cra_priority;
        (*alg).min_keysize = (*cipher_alg).cra_u.cipher.cia_min_keysize;
        (*alg).max_keysize = (*cipher_alg).cra_u.cipher.cia_max_keysize;
        (*alg).ivsize = (*cipher_alg).cra_blocksize;
        (*alg).base.cra_ctxsize = core::mem::size_of::<*mut crypto_cipher>() as c_uint;
        (*alg).setkey = Some(lskcipher_setkey_simple2);
        (*alg).init = Some(lskcipher_init_tfm_simple2);
        (*alg).exit = Some(lskcipher_exit_tfm_simple2);
    }

    inst
}

/// crypto_ecb_create2 — exact; upstream-static.
unsafe fn crypto_ecb_create2(tmpl: *mut crypto_template, tb: *mut *mut c_void) -> c_int {
    let inst = unsafe { lskcipher_alloc_instance_simple2(tmpl, tb) };
    if is_err(inst as *const c_void) {
        return ptr_err(inst as *const c_void);
    }

    unsafe {
        let alg = &mut (*inst).u as *mut lskcipher_instance_u as *mut lskcipher_alg;
        // ECB mode doesn't take an IV.
        (*alg).ivsize = 0;
        (*alg).encrypt = Some(crypto_ecb_encrypt2);
        (*alg).decrypt = Some(crypto_ecb_decrypt2);
    }

    let err = unsafe { lskcipher_register_instance(tmpl, inst) };
    if err != 0 {
        let f: unsafe extern "C" fn(*mut lskcipher_instance) =
            unsafe { core::mem::transmute((*inst).free) };
        unsafe { f(inst) };
    }
    err
}

/// crypto_ecb_create — exact; upstream-static.
unsafe extern "C" fn crypto_ecb_create(tmpl: *mut crypto_template, tb: *mut *mut c_void) -> c_int {
    let inst = unsafe { lskcipher_alloc_instance_simple(tmpl, tb) };
    if is_err(inst as *const c_void) {
        return unsafe { crypto_ecb_create2(tmpl, tb) };
    }

    let spawn = unsafe { lskcipher_instance_ctx(inst) };
    let cipher_alg = unsafe { crypto_lskcipher_spawn_alg(spawn) };

    unsafe {
        let alg = &mut (*inst).u as *mut lskcipher_instance_u as *mut lskcipher_alg;
        // ECB mode doesn't take an IV.
        (*alg).ivsize = 0;

        if (*cipher_alg).ivsize != 0 {
            return -22; // -EINVAL
        }

        (*alg).base.cra_ctxsize = (*cipher_alg).base.cra_ctxsize;
        (*alg).setkey = (*cipher_alg).setkey;
        (*alg).encrypt = (*cipher_alg).encrypt;
        (*alg).decrypt = (*cipher_alg).decrypt;
        (*alg).init = (*cipher_alg).init;
        (*alg).exit = (*cipher_alg).exit;
    }

    let err = unsafe { lskcipher_register_instance(tmpl, inst) };
    if err != 0 {
        let f: unsafe extern "C" fn(*mut lskcipher_instance) =
            unsafe { core::mem::transmute((*inst).free) };
        unsafe { f(inst) };
    }
    err
}

// ---------------------------------------------------------------------------
// template static + init/exit + registration machinery.

/// crypto_ecb_tmpl — exact static composition. THIS_MODULE NULL built-in.
static mut crypto_ecb_tmpl: crypto_template = crypto_template {
    list: bindings::list_head {
        next: core::ptr::null_mut(),
        prev: core::ptr::null_mut(),
    },
    instances: bindings::hlist_head {
        first: core::ptr::null_mut(),
    },
    dead: bindings::hlist_head {
        first: core::ptr::null_mut(),
    },
    module: core::ptr::null_mut(),
    free_work: work_struct_mirror {
        data: bindings::atomic_long_t { counter: 0 },
        entry: bindings::list_head {
            next: core::ptr::null_mut(),
            prev: core::ptr::null_mut(),
        },
        func: None,
    },
    create: Some(crypto_ecb_create),
    name: {
        let mut n = [0 as core::ffi::c_char; 128];
        n[0] = b'e' as core::ffi::c_char;
        n[1] = b'c' as core::ffi::c_char;
        n[2] = b'b' as core::ffi::c_char;
        n
    },
};

/// crypto_ecb_module_init — exact. no_mangle for the global_asm
/// initcall reference (decompress precedent); .init.text exact.
#[link_section = ".init.text"]
#[no_mangle]
unsafe extern "C" fn crypto_ecb_module_init() -> c_int {
    unsafe { crypto_register_template(core::ptr::addr_of_mut!(crypto_ecb_tmpl)) }
}

/// crypto_ecb_module_exit — exact; .exit.text emission.
#[link_section = ".exit.text"]
#[no_mangle]
unsafe extern "C" fn crypto_ecb_module_exit() {
    unsafe { crypto_unregister_template(core::ptr::addr_of_mut!(crypto_ecb_tmpl)) }
}

// module_init — exact initcall6 self-relative emission (banked pattern).
core::arch::global_asm!(
    ".section \".initcall6.init\", \"a\"",
    "__initcall__kmod_ecb_crypto_ecb_module_init6:",
    ".long crypto_ecb_module_init - .",
    ".previous",
);

// ---------------------------------------------------------------------------
// MODULE_LICENSE("GPL") / MODULE_DESCRIPTION — exact .modinfo emission.

#[used]
#[link_section = ".modinfo"]
static MODINFO_FILE: [u8; 20] = *b"ecb.file=crypto/ecb\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_LICENSE: [u8; 16] = *b"ecb.license=GPL\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_DESCRIPTION: [u8; 51] = *b"ecb.description=ECB block cipher mode of operation\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_ALIAS1: [u8; 14] = *b"ecb.alias=ecb\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_ALIAS2: [u8; 21] = *b"ecb.alias=crypto-ecb\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_IMPORT_NS: [u8; 30] = *b"ecb.import_ns=CRYPTO_INTERNAL\0";

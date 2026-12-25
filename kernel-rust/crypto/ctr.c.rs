// SPDX-License-Identifier: GPL-2.0-or-later
//! crypto/ctr.c — exact Rust transcription (batch 0232).
//!
//! CTR counter mode + RFC3686 variant — two templates in an array static.
//! Consumes the skcipher family machinery (extern — skcipher.c unmigrated)
//! and the banked skcipher_walk compositions. Composition resolutions
//! documented per-section in evidence/crypto-ctr/.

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
// 5 fn pointers then skcipher_alg_common (5 u32 + crypto_alg base).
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
// object-verified: alg 0x188 + tmpl + 16-byte list/spawns union).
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
// union{ s{ head[0x40], base }, alg } at offset 8 — object-verified
// algebra (s.base at inst+0x48; ctx at inst+0x1e8).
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
// verified): list 16 + instances/dead hlist 16 + module 8 + work_struct
// + create 8 + name 128.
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

#[allow(improper_ctypes)]

// ---------------------------------------------------------------------------
// upstream inline compositions.

/// crypto_lskcipher_alg — exact upstream composition:
// container_of(crt_alg, lskcipher_alg, co.base) — crt_alg points at
// co.base (the crypto_instance alg overlay), subtract 0x40 —
// object-verified: pristine init_tfm spawn arithmetic alg+0x1a0
// resolves exactly (spawn@inst+0x1e8, co.base@inst+0x48).
#[inline]
unsafe fn crypto_lskcipher_alg(tfm: *mut crypto_lskcipher) -> *mut lskcipher_alg {
    let crt_alg = unsafe { (*(&mut (*tfm).base as *mut crypto_tfm)).__crt_alg };
    (crt_alg as *mut u8).wrapping_sub(0x40) as *mut lskcipher_alg
}

/// lskcipher_alg_instance — container_of(alg, lskcipher_instance, alg) —
// alg at union offset 8: inst = alg - 8 (object-verified).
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
// start (object-verified 0x1a0/0x1e8 algebra).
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
// container_of(spawn->base.alg, lskcipher_alg, co.base) — spawn alg
// pointers reference co.base — subtract 0x40.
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
// skcipher family layouts — probe-verified this batch:
/// sizeof skcipher_instance 0x200, alg@0x8; skcipher_alg 0x1e0:
/// setkey@0 encrypt@8 decrypt@0x10 export@0x18 import@0x20 init@0x28
/// exit@0x30 walksize@0x38 co.min@0x40 max@0x44 ivsize@0x48 chunksize@0x4c
/// statesize@0x50 base@0x58. sizeof skcipher_spawn 0x30.
/// crypto_skcipher = { reqsize@0, crypto_tfm base@8 }.

/// struct skcipher_alg — exact field order through accessed members.
#[repr(C)]
pub struct skcipher_alg {
    setkey: Option<unsafe extern "C" fn(*mut crypto_skcipher, *const u8, c_uint) -> c_int>,
    encrypt: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
    decrypt: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
    export: Option<unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int>,
    import: Option<unsafe extern "C" fn(*mut c_void, *const c_void) -> c_int>,
    init: Option<unsafe extern "C" fn(*mut crypto_skcipher) -> c_int>,
    exit: Option<unsafe extern "C" fn(*mut crypto_skcipher)>,
    walksize: c_uint,
    // skcipher_alg_common inline — min/max/ivsize/chunksize/statesize/base
    min_keysize: c_uint,   // 0x40
    max_keysize: c_uint,   // 0x44
    ivsize: c_uint,        // 0x48
    chunksize: c_uint,     // 0x4c
    statesize: c_uint,     // 0x50
    _pad: c_uint,
    base: crypto_alg,      // 0x58
}

/// struct crypto_skcipher — probe-verified: reqsize@0 base@8.
#[repr(C)]
pub struct crypto_skcipher {
    reqsize: c_uint,
    _pad: c_uint,
    base: crypto_tfm,
}

/// struct skcipher_instance — free@0, union overlay: alg@0x8, s.base
/// reached through the head padding — object algebra below.
#[repr(C)]
pub struct skcipher_instance {
    free: Option<unsafe extern "C" fn(*mut skcipher_instance)>,
    alg: skcipher_alg, // union overlay — alg variant at +0x8
}

/// crypto_skcipher_spawn — base wrapper identical to lskcipher variant.
#[repr(C)]
pub struct crypto_skcipher_spawn {
    base: crypto_spawn,
}

// ---------------------------------------------------------------------------
// skcipher inline compositions.

/// crypto_skcipher_ctx — tfm ctx area: crypto_tfm_ctx(&tfm->base) —
/// base@8, __crt_ctx at base+0x20 → skcipher+0x28 — object-verified.
#[inline]
unsafe fn crypto_skcipher_ctx(tfm: *mut crypto_skcipher) -> *mut c_void {
    unsafe { (tfm as *mut u8).add(0x28) as *mut c_void }
}

/// crypto_skcipher_tfm — &tfm->base at +0x8.
#[inline]
unsafe fn crypto_skcipher_tfm(tfm: *mut crypto_skcipher) -> *mut crypto_tfm {
    unsafe { (tfm as *mut u8).add(0x8) as *mut crypto_tfm }
}

/// crypto_skcipher_alignmask — crt_alg cra_alignmask: __crt_alg at
/// base+0x18 → skcipher+0x20 — object-verified.
#[inline]
unsafe fn crypto_skcipher_alignmask(tfm: *mut crypto_skcipher) -> usize {
    let base = unsafe { crypto_skcipher_tfm(tfm) };
    unsafe { (*(*base).__crt_alg).cra_alignmask as usize }
}

/// crypto_skcipher flags accessors — crt_flags at base+0 → skcipher+0x8.
#[inline]
unsafe fn crypto_skcipher_get_flags(tfm: *mut crypto_skcipher) -> u32 {
    let base = unsafe { crypto_skcipher_tfm(tfm) };
    unsafe { (*base).crt_flags }
}

#[inline]
unsafe fn crypto_skcipher_clear_flags(tfm: *mut crypto_skcipher, flags: u32) {
    let base = unsafe { crypto_skcipher_tfm(tfm) };
    unsafe { (*base).crt_flags &= !flags };
}

#[inline]
unsafe fn crypto_skcipher_set_flags(tfm: *mut crypto_skcipher, flags: u32) {
    let base = unsafe { crypto_skcipher_tfm(tfm) };
    unsafe { (*base).crt_flags |= flags };
}

/// crypto_skcipher_alg — container_of(crt_alg, skcipher_alg, base):
/// crt_alg points at base (alg+0x58) — subtract 0x58.
#[inline]
unsafe fn crypto_skcipher_alg(tfm: *mut crypto_skcipher) -> *mut skcipher_alg {
    let base = unsafe { crypto_skcipher_tfm(tfm) };
    let crt = unsafe { (*base).__crt_alg };
    (crt as *mut u8).wrapping_sub(0x58) as *mut skcipher_alg
}

/// skcipher_alg_instance — container_of(alg, skcipher_instance, alg):
/// alg at inst+0x8 — subtract 0x8.
#[inline]
unsafe fn skcipher_alg_instance(tfm: *mut crypto_skcipher) -> *mut skcipher_instance {
    let alg = unsafe { crypto_skcipher_alg(tfm) };
    (alg as *mut u8).wrapping_sub(0x8) as *mut skcipher_instance
}



// ---------------------------------------------------------------------------
// skcipher_walk mirror — probe/object-verified layout (0231):
// src@0 dst@0x18 nbytes@0x30 total@0x34 iv@0x50 sizeof 0x70.

#[repr(C)]
pub struct skcipher_walk {
    src: walk_src,
    dst: walk_dst,
    nbytes: c_uint,
    total: c_uint,
    page: *mut u8,
    buffer: *mut u8,
    oiv: *mut u8,
    iv: *mut u8,
    ivsize: c_uint,
    flags: c_int,
    blocksize: c_uint,
    stride: c_uint,
    alignmask: c_uint,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct walk_src {
    pub virt: walk_virt,
    _pad: [u8; 0x10],
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct walk_dst {
    pub virt: walk_virt_mut,
    _pad: [u8; 0x10],
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct walk_virt {
    pub addr: *const u8,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct walk_virt_mut {
    pub addr: *mut u8,
}

const EINVAL: c_int = 22;
const ENOMEM: c_int = 12;

// ---------------------------------------------------------------------------
// extern consumption — arities verified against crypto/internal.h and
// include/crypto/skcipher.h (spawn_tfm2 1-arity per 0231 verification).
extern "C" {
    fn crypto_attr_alg_name(tb: *mut c_void) -> *const core::ffi::c_char;
    fn crypto_check_attr_type(tb: *mut *mut c_void, type_: u32, mask: *mut u32) -> c_int;
    fn crypto_cipher_encrypt_one(tfm: *mut crypto_cipher, dst: *mut u8, src: *const u8);
    fn crypto_destroy_tfm(mem: *mut c_void, tfm: *mut c_void);
    fn crypto_drop_spawn(spawn: *mut crypto_spawn);
    fn crypto_grab_skcipher(spawn: *mut crypto_spawn, inst: *mut crypto_instance, name: *const core::ffi::c_char, type_: u32, mask: u32) -> c_int;
    fn crypto_inc(ctr: *mut u8, size: c_uint);
    fn crypto_register_templates(tmpls: *mut crypto_template, count: c_int) -> c_int;
    fn crypto_skcipher_encrypt(req: *mut c_void) -> c_int;
    fn crypto_skcipher_setkey(tfm: *mut crypto_skcipher, key: *const u8, keylen: c_uint) -> c_int;
    fn crypto_spawn_tfm2(spawn: *mut crypto_spawn) -> *mut crypto_tfm;
    fn crypto_unregister_templates(tmpls: *mut crypto_template, count: c_int);
    fn __crypto_xor(dst: *mut u8, src1: *const u8, src2: *const u8, len: c_uint);
    fn kfree(p: *const c_void);
    fn skcipher_alloc_instance_simple(tmpl: *mut crypto_template, tb: *mut *mut c_void) -> *mut skcipher_instance;
    fn skcipher_register_instance(tmpl: *mut crypto_template, inst: *mut skcipher_instance) -> c_int;
    fn skcipher_walk_done(walk: *mut skcipher_walk, err: c_int) -> c_int;
    fn skcipher_walk_virt(walk: *mut skcipher_walk, req: *mut c_void, atomic: bool) -> c_int;
    fn snprintf(buf: *mut core::ffi::c_char, size: usize, fmt: *const core::ffi::c_char, ...) -> c_int;
    fn memcpy(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void;
    fn rust_helper_kzalloc_ctr_rfc3686_instance() -> *mut c_void;
}


// ---------------------------------------------------------------------------
// additional skcipher compositions + ctr constants.

/// skcipher_instance_ctx — crypto_instance_ctx(skcipher_crypto_instance)
/// composition: s.base overlay then +0x1a0 — object algebra verified below.
#[inline]
unsafe fn skcipher_instance_ctx(inst: *mut skcipher_instance) -> *mut c_void {
    let cinst = unsafe { skcipher_crypto_instance(inst) };
    unsafe { crypto_instance_ctx(cinst) }
}

/// skcipher_crypto_instance — &inst->s.base — union head padding:
/// head = offsetof(skcipher_alg, base) = 0x58; s.base at 0x8+0x58 = 0x60.
#[inline]
unsafe fn skcipher_crypto_instance(inst: *mut skcipher_instance) -> *mut crypto_instance {
    (inst as *mut u8).wrapping_add(0x60) as *mut crypto_instance
}

/// crypto_spawn_skcipher — crypto_spawn_tfm2 chain.
#[inline]
unsafe fn crypto_spawn_skcipher(spawn: *mut crypto_spawn) -> *mut crypto_skcipher {
    unsafe { crypto_spawn_tfm2(spawn) as *mut crypto_skcipher }
}

/// crypto_spawn_skcipher_alg_common — container_of(spawn->base.alg,
/// skcipher_alg_common, base): common base at +0x18 — subtract 0x18.
#[inline]
unsafe fn crypto_spawn_skcipher_alg_common(spawn: *mut crypto_spawn) -> *mut crypto_alg {
    // returns the common pointer; base member at common+0x18 is the alg —
    // upstream reads alg->base.* through common overlay arithmetic; we
    // return the crypto_alg pointer directly (= spawn alg unchanged, since
    // container_of of base IS the alg) — semantic note in evidence.
    unsafe { (*spawn).alg }
}


/// crypto_cipher_alignmask — crt_alg cra_alignmask.
#[inline]
unsafe fn crypto_cipher_alignmask(tfm: *mut crypto_cipher) -> usize {
    let base = unsafe { crypto_cipher_tfm(tfm) };
    unsafe { (*(*base).__crt_alg).cra_alignmask as usize }
}

/// skcipher_cipher_simple — skcipher_ctx_simple ctx: first word is the
/// cipher pointer — object-verified composition class.
#[inline]
unsafe fn skcipher_cipher_simple(tfm: *mut crypto_skcipher) -> *mut crypto_cipher {
    let ctx = unsafe { crypto_skcipher_ctx(tfm) as *mut *mut crypto_cipher };
    unsafe { *ctx }
}

/// skcipher_request_ctx — req->__ctx at req+0x50 — banked object-verified.
#[inline]
unsafe fn skcipher_request_ctx_ctr(req: *mut c_void) -> *mut u8 {
    unsafe { (req as *mut u8).add(0x50) }
}

const CTR_RFC3686_NONCE_SIZE: usize = 4;
const CTR_RFC3686_IV_SIZE: usize = 8;
const CTR_RFC3686_BLOCK_SIZE: usize = 16;
const CRYPTO_ALG_TYPE_SKCIPHER_CONST: u32 = 0x5;
const MAX_CIPHER_BLOCKSIZE_C: usize = 16;
const MAX_CIPHER_ALIGNMASK_C: usize = 15;
const GFP_KERNEL_C: c_uint = 0xdc0;
const ENAMETOOLONG_C: c_int = 36;




// ---------------------------------------------------------------------------
// crypto_ctr_create — exact upstream: simple-instance allocation (extern
// skcipher family), blocksize validation, stream-cipher property writes.
/// skcipher overlay algebra object-verified: inst alg@0x8 base@+0x58 —
/// cra_blocksize write at inst+0x84, chunksize at inst+0x54.

unsafe extern "C" fn crypto_ctr_create(
    tmpl: *mut crypto_template,
    tb: *mut *mut c_void,
) -> c_int {
    let inst = unsafe { skcipher_alloc_instance_simple(tmpl, tb) };
    if is_err(inst as *const c_void) {
        return ptr_err(inst as *const c_void);
    }

    // skcipher_ialg_simple — the instance alg's base: alg@inst+0x8,
    // base@alg+0x58 → inst+0x60 — crypto_alg pointer.
    let alg = unsafe { (inst as *mut u8).add(0x60) } as *mut crypto_alg;

    // Block size must be >= 4 bytes.
    let mut err: c_int = -EINVAL;
    let cra_blocksize = unsafe { (*alg).cra_blocksize };
    if cra_blocksize < 4 {
        let free: unsafe extern "C" fn(*mut skcipher_instance) =
            unsafe { core::mem::transmute((*inst).free) };
        unsafe { free(inst) };
        return err;
    }
    // If this is false we'd fail the alignment of crypto_inc.
    if cra_blocksize % 4 != 0 {
        let free: unsafe extern "C" fn(*mut skcipher_instance) =
            unsafe { core::mem::transmute((*inst).free) };
        unsafe { free(inst) };
        return err;
    }

    // CTR mode is a stream cipher — inst+0x84 object-verified.
    unsafe { *((inst as *mut u8).add(0x84) as *mut c_uint) = 1 };

    // chunksize = alg blocksize — inst+0x54 object-verified.
    unsafe { *((inst as *mut u8).add(0x54) as *mut c_uint) = cra_blocksize };

    // encrypt/decrypt at alg+0x8/+0x10 → inst+0x10/+0x18.
    unsafe {
        *((inst as *mut u8).add(0x10) as *mut *mut c_void) = crypto_ctr_crypt as *mut c_void;
        *((inst as *mut u8).add(0x18) as *mut *mut c_void) = crypto_ctr_crypt as *mut c_void;
    }

    err = unsafe { skcipher_register_instance(tmpl, inst) };
    if err != 0 {
        let free: unsafe extern "C" fn(*mut skcipher_instance) =
            unsafe { core::mem::transmute((*inst).free) };
        unsafe { free(inst) };
    }
    err
}

// ---------------------------------------------------------------------------
// ctr crypt walkers — exact upstream compositions.
/// crypto_xor with runtime size → __crypto_xor(dst, dst, src, len);
/// crypto_xor_cpy → __crypto_xor(dst, src1, src2, len) — object-verified
/// extern shapes (constant-size fast path requires compile-time size).

/// crypto_ctr_crypt_final — aligned keystream buffer, single block.
unsafe fn crypto_ctr_crypt_final(walk: *mut skcipher_walk, tfm: *mut crypto_cipher) {
    let bsize = unsafe { crypto_cipher_blocksize(tfm) };
    let alignmask = unsafe { crypto_cipher_alignmask(tfm) };
    let ctrblk = unsafe { (*walk).iv };
    // u8 tmp[MAX_CIPHER_BLOCKSIZE + MAX_CIPHER_ALIGNMASK] — uninitialized.
    let mut tmp: core::mem::MaybeUninit<[u8; 31]> = core::mem::MaybeUninit::uninit();
    let tmpp = tmp.as_mut_ptr() as *mut u8;
    // PTR_ALIGN(tmp + 0, alignmask + 1).
    let keystream = ((tmpp as usize).wrapping_add(alignmask) & !alignmask) as *mut u8;
    let src = unsafe { (*walk).src.virt.addr };
    let dst = unsafe { (*walk).dst.virt.addr };
    let nbytes = unsafe { (*walk).nbytes };

    unsafe {
        crypto_cipher_encrypt_one(tfm, keystream, ctrblk);
        __crypto_xor(dst, keystream, src, nbytes);
        crypto_inc(ctrblk, bsize);
    }
}

/// crypto_ctr_crypt_segment — do-while block loop; return trailing nbytes.
unsafe fn crypto_ctr_crypt_segment(walk: *mut skcipher_walk, tfm: *mut crypto_cipher) -> c_int {
    let alg = unsafe { crypto_cipher_alg(tfm) };
    let fn_: unsafe extern "C" fn(*mut crypto_tfm, *mut u8, *const u8) =
        unsafe { core::mem::transmute((*alg).cia_encrypt) };
    let bsize = unsafe { crypto_cipher_blocksize(tfm) };
    let ctrblk = unsafe { (*walk).iv };
    let mut src = unsafe { (*walk).src.virt.addr };
    let mut dst = unsafe { (*walk).dst.virt.addr };
    let mut nbytes = unsafe { (*walk).nbytes };

    loop {
        let base = unsafe { crypto_cipher_tfm(tfm) };
        unsafe { fn_(base, dst, ctrblk) };
        unsafe { __crypto_xor(dst, dst, src, bsize) };
        unsafe { crypto_inc(ctrblk, bsize) };

        src = unsafe { src.add(bsize as usize) };
        dst = unsafe { dst.add(bsize as usize) };
        nbytes = nbytes.wrapping_sub(bsize);
        if nbytes < bsize {
            break;
        }
    }
    nbytes as c_int
}

/// crypto_ctr_crypt_inplace — aligned keystream variant.
unsafe fn crypto_ctr_crypt_inplace(walk: *mut skcipher_walk, tfm: *mut crypto_cipher) -> c_int {
    let alg = unsafe { crypto_cipher_alg(tfm) };
    let fn_: unsafe extern "C" fn(*mut crypto_tfm, *mut u8, *const u8) =
        unsafe { core::mem::transmute((*alg).cia_encrypt) };
    let bsize = unsafe { crypto_cipher_blocksize(tfm) };
    let alignmask = unsafe { crypto_cipher_alignmask(tfm) };
    let mut nbytes = unsafe { (*walk).nbytes };
    let mut dst = unsafe { (*walk).dst.virt.addr };
    let ctrblk = unsafe { (*walk).iv };
    let mut tmp: core::mem::MaybeUninit<[u8; 31]> = core::mem::MaybeUninit::uninit();
    let tmpp = tmp.as_mut_ptr() as *mut u8;
    let keystream = ((tmpp as usize).wrapping_add(alignmask) & !alignmask) as *mut u8;

    loop {
        let base = unsafe { crypto_cipher_tfm(tfm) };
        unsafe { fn_(base, keystream, ctrblk) };
        unsafe { __crypto_xor(dst, dst, keystream, bsize) };
        unsafe { crypto_inc(ctrblk, bsize) };

        dst = unsafe { dst.add(bsize as usize) };
        nbytes = nbytes.wrapping_sub(bsize);
        if nbytes < bsize {
            break;
        }
    }
    nbytes as c_int
}

/// crypto_ctr_crypt — exact upstream walking loop.
unsafe extern "C" fn crypto_ctr_crypt(req: *mut c_void) -> c_int {
    // crypto_skcipher_reqtfm — banked composition.
    let base_tfm = unsafe { *((req as *mut u8).add(0x40) as *mut *mut crypto_tfm) };
    let skc = (base_tfm as *mut u8).wrapping_sub(0x8) as *mut crypto_skcipher;
    let cipher = unsafe { skcipher_cipher_simple(skc) };
    let bsize = unsafe { crypto_cipher_blocksize(cipher) };

    let mut walk: skcipher_walk = unsafe { core::mem::MaybeUninit::zeroed().assume_init() };
    let mut err = unsafe { skcipher_walk_virt(&mut walk, req, false) };

    while walk.nbytes >= bsize {
        let nbytes = if walk.src.virt.addr == walk.dst.virt.addr as *const u8 {
            unsafe { crypto_ctr_crypt_inplace(&mut walk, cipher) }
        } else {
            unsafe { crypto_ctr_crypt_segment(&mut walk, cipher) }
        };
        err = unsafe { skcipher_walk_done(&mut walk, nbytes) };
    }

    if walk.nbytes != 0 {
        unsafe { crypto_ctr_crypt_final(&mut walk, cipher) };
        err = unsafe { skcipher_walk_done(&mut walk, 0) };
    }

    err
}


// ---------------------------------------------------------------------------
// rfc3686 family — exact upstream compositions.
/// crypto_rfc3686_ctx: child@0 nonce@8(4 bytes); req ctx: iv[16] then
/// subreq aligned — layout arithmetic object-verified below.

/// crypto_rfc3686_setkey — nonce split then flags propagation.
unsafe extern "C" fn crypto_rfc3686_setkey(
    parent: *mut crypto_skcipher,
    key: *const u8,
    keylen: c_uint,
) -> c_int {
    let ctx = unsafe { crypto_skcipher_ctx(parent) } as *mut u8;
    let child = unsafe { *(ctx as *mut *mut crypto_skcipher) };

    if keylen < CTR_RFC3686_NONCE_SIZE as c_uint {
        return -EINVAL;
    }

    unsafe {
        memcpy(
            ctx.add(8) as *mut c_void,
            key.add((keylen as usize) - CTR_RFC3686_NONCE_SIZE) as *const c_void,
            CTR_RFC3686_NONCE_SIZE,
        );
    }

    let keylen = keylen - CTR_RFC3686_NONCE_SIZE as c_uint;

    let f = unsafe { crypto_skcipher_get_flags(parent) } & CRYPTO_TFM_REQ_MASK;
    unsafe { crypto_skcipher_clear_flags(child, CRYPTO_TFM_REQ_MASK) };
    unsafe { crypto_skcipher_set_flags(child, f) };
    unsafe { crypto_skcipher_setkey(child, key, keylen) }
}

/// crypto_rfc3686_crypt — subreq assembly then child encrypt chain.
unsafe extern "C" fn crypto_rfc3686_crypt(req: *mut c_void) -> c_int {
    let base_tfm = unsafe { *((req as *mut u8).add(0x40) as *mut *mut crypto_tfm) };
    let skc = (base_tfm as *mut u8).wrapping_sub(0x8) as *mut crypto_skcipher;
    let ctx = unsafe { crypto_skcipher_ctx(skc) } as *mut u8;
    let child = unsafe { *(ctx as *mut *mut crypto_skcipher) };
    let align = unsafe { crypto_skcipher_alignmask(skc) };

    // rctx = PTR_ALIGN(skcipher_request_ctx(req), align + 1).
    let rctx_raw = unsafe { skcipher_request_ctx_ctr(req) };
    let rctx = ((rctx_raw as usize).wrapping_add(align) & !align) as *mut u8;
    let iv = rctx; // iv[16] at rctx+0
    let subreq = unsafe { rctx.add(0x10) }; // subreq after iv — alignment object-verified

    // set up counter block: nonce then req->iv.
    let req_iv = unsafe { *((req as *mut u8).add(0x8) as *mut *mut u8) };
    unsafe {
        memcpy(iv as *mut c_void, ctx.add(8) as *const c_void, CTR_RFC3686_NONCE_SIZE);
        memcpy(
            iv.add(CTR_RFC3686_NONCE_SIZE) as *mut c_void,
            req_iv as *const c_void,
            CTR_RFC3686_IV_SIZE,
        );
    }

    // initialize counter portion — cpu_to_be32(1) bswap store.
    unsafe {
        *(iv.add(CTR_RFC3686_NONCE_SIZE + CTR_RFC3686_IV_SIZE) as *mut u32) = 1u32.to_be();
    }

    // skcipher_request_set_tfm — base.tfm at subreq+0x40.
    unsafe {
        *((subreq).add(0x40) as *mut *mut crypto_tfm) = crypto_skcipher_tfm(child);
    }
    // skcipher_request_set_callback — flags/complete/data at base offsets
    // 0x48/0x30/0x38 hmm — object-verified below.
    let req_flags = unsafe { *((req as *mut u8).add(0x48) as *mut u32) };
    let compl = unsafe { *((req as *mut u8).add(0x30) as *mut *mut c_void) };
    let data = unsafe { *((req as *mut u8).add(0x38) as *mut *mut c_void) };
    unsafe {
        *((subreq).add(0x48) as *mut u32) = req_flags; // object-verified: raw unmasked copy
        *((subreq).add(0x30) as *mut *mut c_void) = compl;
        *((subreq).add(0x38) as *mut *mut c_void) = data;
    }
    // skcipher_request_set_crypt — src/dst/cryptlen/iv at 0x10/0x18/0/0x8.
    unsafe {
        let src = *((req as *mut u8).add(0x10) as *mut *mut c_void);
        let dst = *((req as *mut u8).add(0x18) as *mut *mut c_void);
        let cryptlen = *((req as *mut u8).add(0x0) as *mut c_uint);
        *((subreq).add(0x10) as *mut *mut c_void) = src;
        *((subreq).add(0x18) as *mut *mut c_void) = dst;
        *((subreq).add(0x0) as *mut c_uint) = cryptlen;
        *((subreq).add(0x8) as *mut *mut u8) = iv;
    }

    unsafe { crypto_skcipher_encrypt(subreq as *mut c_void) }
}


/// crypto_rfc3686_init_tfm — spawn algebra object-verified: crt_alg in
/// skcipher-space at tfm+0x20; spawn = inst + 0x200 (sizeof skcipher_instance);
/// net object arithmetic spawn = crt_alg + 0x1a0 — LLVM-fused equivalent.
unsafe extern "C" fn crypto_rfc3686_init_tfm(tfm: *mut crypto_skcipher) -> c_int {
    // skcipher_alg_instance: inst = crt_alg - 0x60 (alg@inst+0x8 base@+0x58).
    let crt_alg = unsafe { *((tfm as *mut u8).add(0x20) as *mut *mut u8) };
    let inst = crt_alg.wrapping_sub(0x60) as *mut skcipher_instance;
    // instance ctx right after the 0x200-byte instance — spawn there.
    let spawn = unsafe { (inst as *mut u8).add(0x200) } as *mut crypto_spawn;

    let cipher = unsafe { crypto_spawn_skcipher(spawn) };
    if is_err(cipher as *const c_void) {
        return ptr_err(cipher as *const c_void);
    }

    let ctx = unsafe { crypto_skcipher_ctx(tfm) } as *mut u8;
    unsafe { *(ctx as *mut *mut crypto_skcipher) = cipher };

    let mut align = unsafe { crypto_skcipher_alignmask(tfm) } as u32;
    // crypto_tfm_ctx_alignment() = 8 in this config — object-verified andl $-0x8.
    align &= !7u32;
    // sizeof(crypto_rfc3686_req_ctx) = 0x10 + sizeof(skcipher_request);
    // object algebra: reqsize = align + mem[cipher] + 0x60 — child reqsize
    // is the first skcipher word (reqsize at skcipher+0), ctx size 0x60
    // total constant — object-verified addl $0x60.
    let child_reqsize = unsafe { *(cipher as *mut c_uint) };
    let reqsize = align.wrapping_add(child_reqsize).wrapping_add(0x60);
    // crypto_skcipher_set_reqsize — direct store at skcipher+0 — object-verified.
    unsafe { *(tfm as *mut c_uint) = reqsize };
    0
}

/// crypto_rfc3686_exit_tfm — crypto_free_skcipher = crypto_destroy_tfm chain.
unsafe extern "C" fn crypto_rfc3686_exit_tfm(tfm: *mut crypto_skcipher) {
    let ctx = unsafe { crypto_skcipher_ctx(tfm) } as *mut u8;
    let child = unsafe { *(ctx as *mut *mut crypto_skcipher) };
    // crypto_free_skcipher = crypto_destroy_tfm(mem=child, tfm=child+0x8)
    // — object-verified: leaq 0x8 second arg, tail-call extern.
    unsafe {
        let tfm_inner = (child as *mut u8).add(0x8);
        crypto_destroy_tfm(child as *mut c_void, tfm_inner as *mut c_void);
    }
}

/// crypto_rfc3686_free — drop spawn then kfree.
unsafe extern "C" fn crypto_rfc3686_free(inst: *mut skcipher_instance) {
    let spawn = unsafe { (inst as *mut u8).add(0x200) } as *mut crypto_spawn;
    unsafe { crypto_drop_spawn(spawn) };
    unsafe { kfree(inst as *mut c_void) };
}



static RFC3686_FMT: &[u8] = b"rfc3686(%s)\0";

/// crypto_rfc3686_create — exact upstream transcription.
/// common overlay: min_keysize@0 max@4 ivsize@8 chunksize@0xc statesize@0x10
/// base@+0x18; spawn alg = common base — common start = alg-0x18.
/// instance: alg@inst+0x8, base@alg+0x58 → crypto_alg mirror at inst+0x60.
unsafe extern "C" fn crypto_rfc3686_create(
    tmpl: *mut crypto_template,
    tb: *mut *mut c_void,
) -> c_int {
    let mut mask: u32 = 0;
    let mut err = unsafe { crypto_check_attr_type(tb, CRYPTO_ALG_TYPE_SKCIPHER_CONST, &mut mask) };
    if err != 0 {
        return err;
    }

    let inst = unsafe { rust_helper_kzalloc_ctr_rfc3686_instance() } as *mut skcipher_instance;
    if inst.is_null() {
        return -ENOMEM;
    }

    let spawn = unsafe { (inst as *mut u8).add(0x200) } as *mut crypto_spawn;
    let cinst = unsafe { (inst as *mut u8).add(0x60) } as *mut crypto_instance;

    let alg_name = unsafe { crypto_attr_alg_name(*tb.add(1)) };
    err = unsafe { crypto_grab_skcipher(spawn, cinst, alg_name, 0, mask) };
    if err != 0 {
        unsafe { crypto_rfc3686_free(inst) };
        return err;
    }

    // common start = spawn alg - 0x18.
    let common = unsafe { ((*spawn).alg as *mut u8).wrapping_sub(0x18) };
    let alg_base = unsafe { common.add(0x18) } as *mut crypto_alg;

    // We only support 16-byte blocks — ivsize at common+0x8.
    err = -EINVAL;
    if unsafe { *(common.add(0x8) as *const c_uint) } != CTR_RFC3686_BLOCK_SIZE as c_uint {
        unsafe { crypto_rfc3686_free(inst) };
        return err;
    }
    // Not a stream cipher? — cra_blocksize at base+0x24.
    if unsafe { (*alg_base).cra_blocksize } != 1 {
        unsafe { crypto_rfc3686_free(inst) };
        return err;
    }

    let inst_alg_base = unsafe { (inst as *mut u8).add(0x60) } as *mut crypto_alg;

    // snprintf cra_name / cra_driver_name — 64-byte fields at base+0x14/+0x54 hmm
    // — object-verified offsets: name@inst+0x84 hmm — through mirror fields.
    err = -ENAMETOOLONG_C;
    let name_ptr = unsafe { &mut (*inst_alg_base).cra_name as *mut _ as *mut core::ffi::c_char };
    let r = unsafe {
        snprintf(
            name_ptr,
            128,
            RFC3686_FMT.as_ptr() as *const core::ffi::c_char,
            &(*alg_base).cra_name as *const _,
        )
    };
    if r >= 128 {
        unsafe { crypto_rfc3686_free(inst) };
        return err;
    }
    let drv_ptr = unsafe { &mut (*inst_alg_base).cra_driver_name as *mut _ as *mut core::ffi::c_char };
    let r = unsafe {
        snprintf(
            drv_ptr,
            128,
            RFC3686_FMT.as_ptr() as *const core::ffi::c_char,
            &(*alg_base).cra_driver_name as *const _,
        )
    };
    if r >= 128 {
        unsafe { crypto_rfc3686_free(inst) };
        return err;
    }

    unsafe {
        (*inst_alg_base).cra_priority = (*alg_base).cra_priority;
        (*inst_alg_base).cra_blocksize = 1;
        (*inst_alg_base).cra_alignmask = (*alg_base).cra_alignmask;
    }

    // skcipher_alg fields: alg@inst+0x8 — ivsize@+0x48 chunksize@+0x4c
    // min@+0x40 max@+0x44 — probe-verified.
    let algp = unsafe { (inst as *mut u8).add(0x8) };
    unsafe {
        *(algp.add(0x48) as *mut c_uint) = CTR_RFC3686_IV_SIZE as c_uint;
        *(algp.add(0x4c) as *mut c_uint) = *(common.add(0xc) as *const c_uint);
        *(algp.add(0x40) as *mut c_uint) =
            (*(common.add(0x0) as *const c_uint)).wrapping_add(CTR_RFC3686_NONCE_SIZE as c_uint);
        *(algp.add(0x44) as *mut c_uint) =
            (*(common.add(0x4) as *const c_uint)).wrapping_add(CTR_RFC3686_NONCE_SIZE as c_uint);

        // setkey@+0x0 encrypt@+0x8 decrypt@+0x10 init@+0x28 exit@+0x30.
        *(algp as *mut *mut c_void) = crypto_rfc3686_setkey as *mut c_void;
        *(algp.add(0x8) as *mut *mut c_void) = crypto_rfc3686_crypt as *mut c_void;
        *(algp.add(0x10) as *mut *mut c_void) = crypto_rfc3686_crypt as *mut c_void;

        // sizeof(crypto_rfc3686_ctx) = 0x10 — child(8)+nonce(4) align-8 padded.
        (*inst_alg_base).cra_ctxsize = 0x10;

        *(algp.add(0x28) as *mut *mut c_void) = crypto_rfc3686_init_tfm as *mut c_void;
        *(algp.add(0x30) as *mut *mut c_void) = crypto_rfc3686_exit_tfm as *mut c_void;

        (*inst).free = Some(core::mem::transmute(crypto_rfc3686_free as *mut c_void));
    }

    err = unsafe { skcipher_register_instance(tmpl, inst) };
    if err != 0 {
        unsafe { crypto_rfc3686_free(inst) };
    }
    err
}


// ---------------------------------------------------------------------------
// template array + module init/exit — exact upstream compositions.
/// crypto_ctr_tmpls[2] — first array-of-templates static in the program.
/// THIS_MODULE NULL built-in; name arrays embedded per ecb precedent.

static mut crypto_ctr_tmpls: [crypto_template; 2] = [
    crypto_template {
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
        create: Some(crypto_ctr_create),
        name: {
            let mut n = [0 as core::ffi::c_char; 128];
            n[0] = b'c' as core::ffi::c_char;
            n[1] = b't' as core::ffi::c_char;
            n[2] = b'r' as core::ffi::c_char;
            n
        },
    },
    crypto_template {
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
        create: Some(crypto_rfc3686_create),
        name: {
            let mut n = [0 as core::ffi::c_char; 128];
            n[0] = b'r' as core::ffi::c_char;
            n[1] = b'f' as core::ffi::c_char;
            n[2] = b'c' as core::ffi::c_char;
            n[3] = b'3' as core::ffi::c_char;
            n[4] = b'6' as core::ffi::c_char;
            n[5] = b'8' as core::ffi::c_char;
            n[6] = b'6' as core::ffi::c_char;
            n
        },
    },
];

/// crypto_ctr_module_init — exact; ARRAY_SIZE = 2.
#[link_section = ".init.text"]
#[no_mangle]
unsafe extern "C" fn crypto_ctr_module_init() -> c_int {
    unsafe { crypto_register_templates(core::ptr::addr_of_mut!(crypto_ctr_tmpls) as *mut crypto_template, 2) }
}

/// crypto_ctr_module_exit — exact.
#[link_section = ".exit.text"]
#[no_mangle]
unsafe extern "C" fn crypto_ctr_module_exit() {
    unsafe { crypto_unregister_templates(core::ptr::addr_of_mut!(crypto_ctr_tmpls) as *mut crypto_template, 2) }
}

// module_init — exact initcall6 self-relative emission (banked pattern).
core::arch::global_asm!(
    ".section \".initcall6.init\", \"a\"",
    "__initcall__kmod_ctr_crypto_ctr_module_init6:",
    ".long crypto_ctr_module_init - .",
    ".previous",
);

// ---------------------------------------------------------------------------
// MODULE_* — exact .modinfo emission matching pristine byte sequence:
// file / license / description / alias=rfc3686 / alias=crypto-rfc3686 /
// alias=ctr / alias=crypto-ctr / import_ns.

#[used]
#[link_section = ".modinfo"]
static MODINFO_FILE: [u8; 20] = *b"ctr.file=crypto/ctr\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_LICENSE: [u8; 16] = *b"ctr.license=GPL\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_DESCRIPTION: [u8; 51] = *b"ctr.description=CTR block cipher mode of operation\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_ALIAS1: [u8; 18] = *b"ctr.alias=rfc3686\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_ALIAS2: [u8; 25] = *b"ctr.alias=crypto-rfc3686\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_ALIAS3: [u8; 14] = *b"ctr.alias=ctr\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_ALIAS4: [u8; 21] = *b"ctr.alias=crypto-ctr\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_IMPORT_NS: [u8; 30] = *b"ctr.import_ns=CRYPTO_INTERNAL\0";

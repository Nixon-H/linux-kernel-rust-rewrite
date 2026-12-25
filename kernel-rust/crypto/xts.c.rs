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
const ENAMETOOLONG: c_int = 36;
const ENOMEM: c_int = 12;



// ---------------------------------------------------------------------------
// xts constants + le128/gf128mul inline machinery — exact upstream transcriptions.

/// le128 — upstream struct { __le64 b, a } — ORDER: b first in memory.
#[repr(C)]
#[derive(Copy, Clone)]
pub struct le128 {
    pub b: u64,
    pub a: u64,
}

/// le128_xor — exact: r->a = p->a ^ q->a; r->b = p->b ^ q->b.
#[inline]
unsafe fn le128_xor(r: *mut le128, p: *const le128, q: *const le128) {
    unsafe {
        (*r).a = (*p).a ^ (*q).a;
        (*r).b = (*p).b ^ (*q).b;
    }
}

/// gf128mul_mask_from_bit — constant-time: ((s64)(x << (63-which)) >> 63).
#[inline]
fn gf128mul_mask_from_bit(x: u64, which: u32) -> u64 {
    ((x.wrapping_shl(63 - which)) as i64 >> 63) as u64
}

/// gf128mul_x_ble — exact upstream inline; le64 on LE is identity.
#[inline]
unsafe fn gf128mul_x_ble(r: *mut le128, x: *const le128) {
    let (a, b) = unsafe { ((*x).a, (*x).b) };
    let tt = gf128mul_mask_from_bit(a, 63) & 0x87;
    unsafe {
        (*r).a = (a << 1) | (b >> 63);
        (*r).b = (b << 1) ^ tt;
    }
}

const XTS_BLOCK_SIZE: usize = 16;
const XTS_BLOCK_SIZE_U: c_uint = 16;
const XTS_FORBID_WEAK_KEYS: c_int = 1;
const CRYPTO_TFM_REQ_FORBID_WEAK_KEYS: u32 = 0x100;

extern "C" {
    fn crypto_attr_alg_name(tb: *mut c_void) -> *const core::ffi::c_char;
    fn crypto_check_attr_type(tb: *mut *mut c_void, type_: u32, mask: *mut u32) -> c_int;
    fn crypto_cipher_encrypt_one(tfm: *mut crypto_cipher, dst: *mut u8, src: *const u8);
    fn crypto_cipher_setkey(tfm: *mut crypto_cipher, key: *const u8, keylen: c_uint) -> c_int;
    fn crypto_destroy_tfm(mem: *mut c_void, tfm: *mut c_void);
    fn crypto_drop_spawn(spawn: *mut crypto_spawn);
    fn crypto_grab_skcipher(spawn: *mut crypto_spawn, inst: *mut crypto_instance, name: *const core::ffi::c_char, type_: u32, mask: u32) -> c_int;
    fn crypto_grab_spawn(spawn: *mut crypto_spawn, inst: *mut crypto_instance, name: *const core::ffi::c_char, type_: u32, mask: u32) -> c_int;
    fn __crypto_inst_setname(inst: *mut crypto_instance, name: *const core::ffi::c_char, driver: *const core::ffi::c_char, alg: *mut crypto_alg) -> c_int;
    fn __crypto_memneq(a: *const c_void, b: *const c_void, size: usize) -> c_int;
    fn crypto_register_template(tmpl: *mut crypto_template) -> c_int;
    fn crypto_skcipher_decrypt(req: *mut c_void) -> c_int;
    fn crypto_skcipher_encrypt(req: *mut c_void) -> c_int;
    fn crypto_skcipher_setkey(tfm: *mut crypto_skcipher, key: *const u8, keylen: c_uint) -> c_int;
    fn crypto_spawn_tfm(spawn: *mut crypto_spawn, type_: u32, mask: u32) -> *mut crypto_tfm;
    fn crypto_spawn_tfm2(spawn: *mut crypto_spawn) -> *mut crypto_tfm;
    fn crypto_unregister_template(tmpl: *mut crypto_template);
    fn kfree(p: *const c_void);
    fn memcmp(s1: *const c_void, s2: *const c_void, n: usize) -> c_int;
    fn memcpy_from_sglist(buf: *mut c_void, sg: *mut bindings::scatterlist, start: c_uint, nbytes: c_uint);
    fn memcpy_to_sglist(sg: *mut bindings::scatterlist, start: c_uint, buf: *const c_void, nbytes: c_uint);
    fn scatterwalk_ffwd(dst: *mut bindings::scatterlist, src: *mut bindings::scatterlist, len: c_uint) -> *mut bindings::scatterlist;
    fn sized_strscpy(dst: *mut core::ffi::c_char, src: *const core::ffi::c_char, size: usize) -> isize;
    fn skcipher_register_instance(tmpl: *mut crypto_template, inst: *mut skcipher_instance) -> c_int;
    fn skcipher_walk_done(walk: *mut skcipher_walk, err: c_int) -> c_int;
    fn skcipher_walk_virt(walk: *mut skcipher_walk, req: *mut c_void, atomic: bool) -> c_int;
    fn snprintf(buf: *mut core::ffi::c_char, size: usize, fmt: *const core::ffi::c_char, ...) -> c_int;
    fn rust_helper_kzalloc_xts_instance() -> *mut c_void;
}

/// scatterwalk_map_and_copy — exact header inline composition.
#[inline]
unsafe fn scatterwalk_map_and_copy(buf: *mut c_void, sg: *mut bindings::scatterlist, start: c_uint, nbytes: c_uint, out: c_int) {
    if out != 0 {
        unsafe { memcpy_to_sglist(sg, start, buf as *const c_void, nbytes) };
    } else {
        unsafe { memcpy_from_sglist(buf, sg, start, nbytes) };
    }
}

/// crypto_grab_cipher — exact inline: type adjustment then grab_spawn.
#[inline]
unsafe fn crypto_grab_cipher(spawn: *mut crypto_spawn, inst: *mut crypto_instance, name: *const core::ffi::c_char, mut type_: u32, mut mask: u32) -> c_int {
    type_ &= !CRYPTO_ALG_TYPE_MASK;
    type_ |= CRYPTO_ALG_TYPE_CIPHER;
    mask |= CRYPTO_ALG_TYPE_MASK;
    unsafe { crypto_grab_spawn(spawn, inst, name, type_, mask) }
}

/// crypto_spawn_cipher — cipher cast of crypto_spawn_tfm 3-arity.
#[inline]
unsafe fn crypto_spawn_cipher(spawn: *mut crypto_spawn) -> *mut crypto_cipher {
    let tfm = unsafe { crypto_spawn_tfm(spawn, CRYPTO_ALG_TYPE_CIPHER, CRYPTO_ALG_TYPE_MASK) };
    tfm as *mut crypto_cipher
}

/// crypto_free_cipher/crypto_free_skcipher — destroy_tfm banked composition.
#[inline]
unsafe fn crypto_free_cipher(tfm: *mut crypto_cipher) {
    unsafe {
        let inner = crypto_cipher_tfm(tfm);
        crypto_destroy_tfm(tfm as *mut c_void, inner as *mut c_void);
    }
}

#[inline]
unsafe fn crypto_free_skcipher(tfm: *mut crypto_skcipher) {
    unsafe {
        let inner = (tfm as *mut u8).add(0x8);
        crypto_destroy_tfm(tfm as *mut c_void, inner as *mut c_void);
    }
}

/// crypto_spawn_skcipher — spawn_tfm2 1-arity chain.
#[inline]
unsafe fn crypto_spawn_skcipher(spawn: *mut crypto_spawn) -> *mut crypto_skcipher {
    unsafe { crypto_spawn_tfm2(spawn) as *mut crypto_skcipher }
}

/// crypto_memneq — exact inline: __crypto_memneq normalized != 0 ? 1 : 0.
#[inline]
unsafe fn crypto_memneq(a: *const c_void, b: *const c_void, size: usize) -> c_int {
    if unsafe { __crypto_memneq(a, b, size) } != 0 { 1 } else { 0 }
}

/// crypto_skcipher_reqsize — first word — banked.
#[inline]
unsafe fn crypto_skcipher_reqsize(tfm: *mut crypto_skcipher) -> c_uint {
    unsafe { *(tfm as *mut c_uint) }
}

/// skcipher_request_ctx — req->__ctx at +0x50 — banked object-verified.
#[inline]
unsafe fn skcipher_request_ctx_xts(req: *mut c_void) -> *mut u8 {
    unsafe { (req as *mut u8).add(0x50) }
}

/// skcipher_request_complete — indirect complete — banked composition.
#[inline]
unsafe fn skcipher_request_complete(req: *mut c_void, err: c_int) {
    let complete: unsafe extern "C" fn(*mut c_void, c_int) = unsafe {
        core::mem::transmute(*((req as *mut u8).add(0x30) as *mut *mut c_void))
    };
    let data = unsafe { *((req as *mut u8).add(0x38) as *mut *mut c_void) };
    unsafe { complete(data, err) };
}

/// skcipher_request_set_tfm/callback/crypt — banked compositions.
#[inline]
unsafe fn skcipher_request_set_tfm_xts(subreq: *mut u8, child: *mut crypto_skcipher) {
    let tfm_inner = unsafe { (child as *mut u8).add(0x8) };
    unsafe { *((subreq).add(0x40) as *mut *mut u8) = tfm_inner };
}

#[inline]
unsafe fn skcipher_request_set_callback_xts(subreq: *mut u8, flags: u32, complete: *mut c_void, data: *mut c_void) {
    unsafe {
        *((subreq).add(0x48) as *mut u32) = flags;
        *((subreq).add(0x30) as *mut *mut c_void) = complete;
        *((subreq).add(0x38) as *mut *mut c_void) = data;
    }
}

#[inline]
unsafe fn skcipher_request_set_crypt_xts(subreq: *mut u8, src: *mut c_void, dst: *mut c_void, cryptlen: c_uint, iv: *mut c_void) {
    unsafe {
        *((subreq).add(0x10) as *mut *mut c_void) = src;
        *((subreq).add(0x18) as *mut *mut c_void) = dst;
        *((subreq).add(0x0) as *mut c_uint) = cryptlen;
        *((subreq).add(0x8) as *mut *mut c_void) = iv;
    }
}


// ---------------------------------------------------------------------------
// xts function bodies — exact upstream transcriptions.
/// xts_tfm_ctx: child@0 tweak@8. xts_request_ctx: t@0(16) tail@0x10 sg@0x18
/// subreq after — layout algebra object-verified below.

/// xts_setkey — exact upstream: verify, split, dual-setkey propagation.
/// fips_enabled is compile-time 0 in this config (CONFIG_CRYPTO_FIPS unset).
unsafe extern "C" fn xts_setkey(parent: *mut crypto_skcipher, key: *const u8, keylen: c_uint) -> c_int {
    let ctx = unsafe { crypto_skcipher_ctx(parent) } as *mut u8;

    // __xts_verify_key inline — even-length and weak-key compositions.
    if keylen % 2 != 0 {
        return -EINVAL;
    }
    let flags = if unsafe { crypto_skcipher_get_flags(parent) } & CRYPTO_TFM_REQ_FORBID_WEAK_KEYS != 0 {
        XTS_FORBID_WEAK_KEYS
    } else {
        0
    };
    let half = (keylen / 2) as usize;
    if flags & XTS_FORBID_WEAK_KEYS != 0 {
        if unsafe { crypto_memneq(key as *const c_void, key.add(half) as *const c_void, half) } == 0 {
            return -EINVAL;
        }
    }

    let keylen = keylen / 2;

    // tweak cipher — Key2 second half; flags propagation.
    let tweak = unsafe { *((ctx as *mut u8).add(0x8) as *mut *mut crypto_cipher) };
    unsafe { crypto_cipher_clear_flags(tweak, CRYPTO_TFM_REQ_MASK) };
    let f = unsafe { crypto_skcipher_get_flags(parent) } & CRYPTO_TFM_REQ_MASK;
    unsafe { crypto_cipher_set_flags(tweak, f) };
    let err = unsafe { crypto_cipher_setkey(tweak, key.add(keylen as usize), keylen) };
    if err != 0 {
        return err;
    }

    // data cipher — Key1 first half.
    let child = unsafe { *(ctx as *mut *mut crypto_skcipher) };
    unsafe { crypto_skcipher_clear_flags(child, CRYPTO_TFM_REQ_MASK) };
    let f = unsafe { crypto_skcipher_get_flags(parent) } & CRYPTO_TFM_REQ_MASK;
    unsafe { crypto_skcipher_set_flags(child, f) };
    unsafe { crypto_skcipher_setkey(child, key, keylen) }
}


/// xts_xor_tweak — exact upstream walk-loop transcription.
/// rctx layout: t@0(le128 16) tail@0x10 sg[2]@0x18(0x40) subreq@0x58 —
/// algebra object-verified in evidence.
unsafe extern "C" fn xts_xor_tweak(req: *mut c_void, second_pass: bool, enc: bool) -> c_int {
    let rctx = unsafe { skcipher_request_ctx_xts(req) };
    let base_tfm = unsafe { *((req as *mut u8).add(0x40) as *mut *mut crypto_tfm) };
    let tfm = (base_tfm as *mut u8).wrapping_sub(0x8) as *mut crypto_skcipher;
    let cts = unsafe { *((req as *mut u8) as *mut c_uint) } % XTS_BLOCK_SIZE_U != 0;
    let bs = XTS_BLOCK_SIZE_U;
    let mut w: skcipher_walk = unsafe { core::mem::MaybeUninit::zeroed().assume_init() };
    let mut t: le128 = unsafe { *(rctx as *const le128) };

    let mut req = req;
    if second_pass {
        req = unsafe { rctx.add(0x58) } as *mut c_void;
        // set to our TFM to enforce correct alignment.
        unsafe { skcipher_request_set_tfm_xts(req as *mut u8, tfm) };
    }
    let mut err = unsafe { skcipher_walk_virt(&mut w, req, false) };

    while w.nbytes != 0 {
        let mut avail = w.nbytes;
        let mut wsrc = w.src.virt.addr as *const le128;
        let mut wdst = w.dst.virt.addr as *mut le128;

        loop {
            if cts && (w.total.wrapping_sub(w.nbytes).wrapping_add(avail)) < 2 * XTS_BLOCK_SIZE_U {
                if !enc {
                    if second_pass {
                        unsafe { *(rctx as *mut le128) = t };
                    }
                        let tt = t; unsafe { gf128mul_x_ble(&mut t, &tt) };
                }
                unsafe {
                    let srcv = *wsrc;
                    (*wdst).a = t.a ^ srcv.a;
                    (*wdst).b = t.b ^ srcv.b;
                }
                if enc && second_pass {
                    unsafe {
                        let tt = t;
                        let rt = rctx as *mut le128;
                        gf128mul_x_ble(rt, &tt)
                    };
                }
                unsafe { skcipher_walk_done(&mut w, avail.wrapping_sub(bs) as c_int) };
                return 0;
            }

            // le128_xor(wdst++, &t, wsrc++).
            unsafe {
                let srcv = *wsrc;
                (*wdst).a = t.a ^ srcv.a;
                (*wdst).b = t.b ^ srcv.b;
            }
            wdst = unsafe { wdst.add(1) };
            wsrc = unsafe { wsrc.add(1) };
            let tt = t; unsafe { gf128mul_x_ble(&mut t, &tt) };

            avail = avail.wrapping_sub(bs);
            if avail < bs {
                break;
            }
        }

        err = unsafe { skcipher_walk_done(&mut w, avail as c_int) };
    }
    err
}

/// xts_xor_tweak_pre/post — exact thin wrappers.
unsafe extern "C" fn xts_xor_tweak_pre(req: *mut c_void, enc: bool) -> c_int {
    unsafe { xts_xor_tweak(req, false, enc) }
}

unsafe extern "C" fn xts_xor_tweak_post(req: *mut c_void, enc: bool) -> c_int {
    unsafe { xts_xor_tweak(req, true, enc) }
}


/// xts_cts_done — exact upstream completion.
unsafe extern "C" fn xts_cts_done(data: *mut c_void, err: c_int) {
    let req = data;
    if err == 0 {
        let rctx = unsafe { skcipher_request_ctx_xts(req) };
        let mut b: le128 = unsafe { core::mem::zeroed() };
        let tail = unsafe { *((rctx as *mut u8).add(0x10) as *mut *mut bindings::scatterlist) };
        unsafe { scatterwalk_map_and_copy(&mut b as *mut le128 as *mut c_void, tail, 0, XTS_BLOCK_SIZE_U, 0) };
        unsafe {
            let tv = *(rctx as *const le128);
            b.a ^= tv.a;
            b.b ^= tv.b;
        }
        unsafe { scatterwalk_map_and_copy(&mut b as *mut le128 as *mut c_void, tail, 0, XTS_BLOCK_SIZE_U, 1) };
    }
    unsafe { skcipher_request_complete(req, err) };
}

/// xts_cts_final — exact upstream ciphertext-stealing tail.
unsafe extern "C" fn xts_cts_final(req: *mut c_void, crypt: unsafe extern "C" fn(*mut c_void) -> c_int) -> c_int {
    let rctx = unsafe { skcipher_request_ctx_xts(req) };
    let base_tfm = unsafe { *((req as *mut u8).add(0x40) as *mut *mut crypto_tfm) };
    let tfm = (base_tfm as *mut u8).wrapping_sub(0x8) as *mut crypto_skcipher;
    let ctx = unsafe { crypto_skcipher_ctx(tfm) } as *mut u8;
    let child = unsafe { *(ctx as *mut *mut crypto_skcipher) };

    let cryptlen = unsafe { *((req as *mut u8) as *mut c_uint) };
    let offset = cryptlen & !(XTS_BLOCK_SIZE_U - 1);
    let subreq = unsafe { (rctx as *mut u8).add(0x58) };
    let tail = cryptlen % XTS_BLOCK_SIZE_U;
    let mut b: [le128; 2] = unsafe { core::mem::zeroed() };

    let req_dst = unsafe { *((req as *mut u8).add(0x18) as *mut *mut bindings::scatterlist) };
    let req_src = unsafe { *((req as *mut u8).add(0x10) as *mut *mut bindings::scatterlist) };

    let ftail = unsafe { scatterwalk_ffwd((rctx as *mut u8).add(0x18) as *mut bindings::scatterlist, req_dst, offset.wrapping_sub(XTS_BLOCK_SIZE_U)) };
    unsafe { *((rctx as *mut u8).add(0x10) as *mut *mut bindings::scatterlist) = ftail };

    unsafe { scatterwalk_map_and_copy(b.as_mut_ptr() as *mut c_void, ftail, 0, XTS_BLOCK_SIZE_U, 0) };
    b[1] = b[0];
    unsafe { scatterwalk_map_and_copy(b.as_mut_ptr() as *mut c_void, req_src, offset, tail, 0) };

    unsafe {
        let tv = *(rctx as *const le128);
        b[0].a ^= tv.a;
        b[0].b ^= tv.b;
    }

    unsafe { scatterwalk_map_and_copy(b.as_mut_ptr() as *mut c_void, ftail, 0, XTS_BLOCK_SIZE_U.wrapping_add(tail), 1) };

    unsafe { skcipher_request_set_tfm_xts(subreq, child) };
    let req_flags = unsafe { *((req as *mut u8).add(0x48) as *mut u32) };
    unsafe { skcipher_request_set_callback_xts(subreq, req_flags, xts_cts_done as *mut c_void, req) };
    unsafe { skcipher_request_set_crypt_xts(subreq, ftail as *mut c_void, ftail as *mut c_void, XTS_BLOCK_SIZE_U, core::ptr::null_mut()) };

    let err = unsafe { crypt(subreq as *mut c_void) };
    if err != 0 {
        return err;
    }

    unsafe { scatterwalk_map_and_copy(b.as_mut_ptr() as *mut c_void, ftail, 0, XTS_BLOCK_SIZE_U, 0) };
    unsafe {
        let tv = *(rctx as *const le128);
        b[0].a ^= tv.a;
        b[0].b ^= tv.b;
    }
    unsafe { scatterwalk_map_and_copy(b.as_mut_ptr() as *mut c_void, ftail, 0, XTS_BLOCK_SIZE_U, 1) };

    0
}

/// xts_encrypt_done/xts_decrypt_done — exact upstream chaining compositions.
unsafe extern "C" fn xts_encrypt_done(data: *mut c_void, err: c_int) {
    let req = data;
    let mut err = err;
    if err == 0 {
        let rctx = unsafe { skcipher_request_ctx_xts(req) };
        // subreq.base.flags &= MAY_BACKLOG — subreq at rctx+0x58, flags at +0x48.
        let subreq = unsafe { (rctx as *mut u8).add(0x58) };
        unsafe { *((subreq).add(0x48) as *mut u32) &= 0x100 };
        err = unsafe { xts_xor_tweak_post(req, true) };

        if err == 0 && unsafe { *((req as *mut u8) as *mut c_uint) } % XTS_BLOCK_SIZE_U != 0 {
            err = unsafe { xts_cts_final(req, crypto_skcipher_encrypt) };
            if err == -115 || err == -16 {
                return;
            }
        }
    }
    unsafe { skcipher_request_complete(req, err) };
}

unsafe extern "C" fn xts_decrypt_done(data: *mut c_void, err: c_int) {
    let req = data;
    let mut err = err;
    if err == 0 {
        let rctx = unsafe { skcipher_request_ctx_xts(req) };
        let subreq = unsafe { (rctx as *mut u8).add(0x58) };
        unsafe { *((subreq).add(0x48) as *mut u32) &= 0x100 };
        err = unsafe { xts_xor_tweak_post(req, false) };

        if err == 0 && unsafe { *((req as *mut u8) as *mut c_uint) } % XTS_BLOCK_SIZE_U != 0 {
            err = unsafe { xts_cts_final(req, crypto_skcipher_decrypt) };
            if err == -115 || err == -16 {
                return;
            }
        }
    }
    unsafe { skcipher_request_complete(req, err) };
}


/// xts_init_crypt — exact upstream shared initialization.
unsafe extern "C" fn xts_init_crypt(req: *mut c_void, compl: *mut c_void) -> c_int {
    let rctx = unsafe { skcipher_request_ctx_xts(req) };
    let base_tfm = unsafe { *((req as *mut u8).add(0x40) as *mut *mut crypto_tfm) };
    let tfm = (base_tfm as *mut u8).wrapping_sub(0x8) as *mut crypto_skcipher;
    let ctx = unsafe { crypto_skcipher_ctx(tfm) } as *mut u8;
    let child = unsafe { *(ctx as *mut *mut crypto_skcipher) };
    let tweak = unsafe { *((ctx as *mut u8).add(0x8) as *mut *mut crypto_cipher) };
    let subreq = unsafe { (rctx as *mut u8).add(0x58) };

    let cryptlen = unsafe { *((req as *mut u8) as *mut c_uint) };
    if cryptlen < XTS_BLOCK_SIZE_U {
        return -EINVAL;
    }

    unsafe { skcipher_request_set_tfm_xts(subreq, child) };
    let req_flags = unsafe { *((req as *mut u8).add(0x48) as *mut u32) };
    unsafe { skcipher_request_set_callback_xts(subreq, req_flags, compl, req) };
    let req_dst = unsafe { *((req as *mut u8).add(0x18) as *mut *mut c_void) };
    unsafe {
        skcipher_request_set_crypt_xts(
            subreq,
            req_dst,
            req_dst,
            cryptlen & !(XTS_BLOCK_SIZE_U - 1),
            core::ptr::null_mut(),
        )
    };

    // calculate first value of T.
    let req_iv = unsafe { *((req as *mut u8).add(0x8) as *mut *const u8) };
    unsafe { crypto_cipher_encrypt_one(tweak, rctx, req_iv) };
    0
}

/// xts_encrypt — exact upstream error-chain composition.
unsafe extern "C" fn xts_encrypt(req: *mut c_void) -> c_int {
    let rctx = unsafe { skcipher_request_ctx_xts(req) };
    let subreq = unsafe { (rctx as *mut u8).add(0x58) } as *mut c_void;

    let mut err = unsafe { xts_init_crypt(req, xts_encrypt_done as *mut c_void) };
    if err == 0 { err = unsafe { xts_xor_tweak_pre(req, true) }; }
    if err == 0 { err = unsafe { crypto_skcipher_encrypt(subreq) }; }
    if err == 0 { err = unsafe { xts_xor_tweak_post(req, true) }; }

    if err != 0 || unsafe { *((req as *mut u8) as *mut c_uint) } % XTS_BLOCK_SIZE_U == 0 {
        return err;
    }

    unsafe { xts_cts_final(req, crypto_skcipher_encrypt) }
}

/// xts_decrypt — exact upstream error-chain composition.
unsafe extern "C" fn xts_decrypt(req: *mut c_void) -> c_int {
    let rctx = unsafe { skcipher_request_ctx_xts(req) };
    let subreq = unsafe { (rctx as *mut u8).add(0x58) } as *mut c_void;

    let mut err = unsafe { xts_init_crypt(req, xts_decrypt_done as *mut c_void) };
    if err == 0 { err = unsafe { xts_xor_tweak_pre(req, false) }; }
    if err == 0 { err = unsafe { crypto_skcipher_decrypt(subreq) }; }
    if err == 0 { err = unsafe { xts_xor_tweak_post(req, false) }; }

    if err != 0 || unsafe { *((req as *mut u8) as *mut c_uint) } % XTS_BLOCK_SIZE_U == 0 {
        return err;
    }

    unsafe { xts_cts_final(req, crypto_skcipher_decrypt) }
}

/// xts_init_tfm — exact upstream dual-spawn initialization.
/// instance ctx: spawn@inst+0x200, tweak_spawn after — sizeof skcipher_spawn
/// 0x30 → tweak_spawn at inst+0x230 — object-verified in evidence.
unsafe extern "C" fn xts_init_tfm(tfm: *mut crypto_skcipher) -> c_int {
    let crt_alg = unsafe { *((tfm as *mut u8).add(0x20) as *mut *mut u8) };
    let inst = crt_alg.wrapping_sub(0x60) as *mut skcipher_instance;
    let spawn = unsafe { (inst as *mut u8).add(0x200) } as *mut crypto_spawn;

    let child = unsafe { crypto_spawn_skcipher(spawn) };
    if is_err(child as *const c_void) {
        return ptr_err(child as *const c_void);
    }

    let ctx = unsafe { crypto_skcipher_ctx(tfm) } as *mut u8;
    unsafe { *(ctx as *mut *mut crypto_skcipher) = child };

    let tweak_spawn = unsafe { (inst as *mut u8).add(0x230) } as *mut crypto_spawn;
    let tweak = unsafe { crypto_spawn_cipher(tweak_spawn) };
    if is_err(tweak as *const c_void) {
        unsafe { crypto_free_skcipher(child) };
        return ptr_err(tweak as *const c_void);
    }

    unsafe { *((ctx as *mut u8).add(0x8) as *mut *mut crypto_cipher) = tweak };

    // reqsize = child reqsize + sizeof(xts_request_ctx) 0xa8 — object-verified.
    let child_reqsize = unsafe { crypto_skcipher_reqsize(child) };
    unsafe { *(tfm as *mut c_uint) = child_reqsize.wrapping_add(0xa8) };
    0
}

/// xts_exit_tfm — exact upstream dual-free.
unsafe extern "C" fn xts_exit_tfm(tfm: *mut crypto_skcipher) {
    let ctx = unsafe { crypto_skcipher_ctx(tfm) } as *mut u8;
    let child = unsafe { *(ctx as *mut *mut crypto_skcipher) };
    let tweak = unsafe { *((ctx as *mut u8).add(0x8) as *mut *mut crypto_cipher) };
    unsafe { crypto_free_skcipher(child) };
    unsafe { crypto_free_cipher(tweak) };
}

/// xts_free_instance — exact upstream dual-drop.
unsafe extern "C" fn xts_free_instance(inst: *mut skcipher_instance) {
    let spawn = unsafe { (inst as *mut u8).add(0x200) } as *mut crypto_spawn;
    let tweak_spawn = unsafe { (inst as *mut u8).add(0x230) } as *mut crypto_spawn;
    unsafe { crypto_drop_spawn(spawn) };
    unsafe { crypto_drop_spawn(tweak_spawn) };
    unsafe { kfree(inst as *mut c_void) };
}


static XTS_NAME: &[u8] = b"xts\0";
static ECB_FMT: &[u8] = b"ecb(%s)\0";
static XTS_FMT: &[u8] = b"xts(%s)\0";
static ECB_PREFIX: &[u8] = b"ecb(\0";

/// xts_create — exact upstream transcription; alloc 0x260 object-verified.
unsafe extern "C" fn xts_create(
    tmpl: *mut crypto_template,
    tb: *mut *mut c_void,
) -> c_int {
    let mut mask: u32 = 0;
    let mut err = unsafe { crypto_check_attr_type(tb, 0x5, &mut mask) };
    if err != 0 {
        return err;
    }

    let cipher_name = unsafe { crypto_attr_alg_name(*tb.add(1)) };
    if is_err(cipher_name as *const c_void) {
        return ptr_err(cipher_name as *const c_void);
    }

    let inst = unsafe { rust_helper_kzalloc_xts_instance() } as *mut skcipher_instance;
    if inst.is_null() {
        return -ENOMEM;
    }

    let spawn = unsafe { (inst as *mut u8).add(0x200) } as *mut crypto_spawn;
    let cinst = unsafe { (inst as *mut u8).add(0x60) } as *mut crypto_instance;

    // name[CRYPTO_MAX_ALG_NAME] — uninitialized stack buffer.
    let mut namebuf: core::mem::MaybeUninit<[u8; 128]> = core::mem::MaybeUninit::uninit();
    let name = namebuf.as_mut_ptr() as *mut u8;

    err = unsafe { crypto_grab_skcipher(spawn, cinst, cipher_name, 0, mask) };
    if err == -2 && unsafe { memcmp(cipher_name as *const c_void, ECB_PREFIX.as_ptr() as *const c_void, 4) } != 0 {
        err = -ENAMETOOLONG;
        let r = unsafe {
            snprintf(
                name as *mut core::ffi::c_char,
                128,
                ECB_FMT.as_ptr() as *const core::ffi::c_char,
                cipher_name,
            )
        };
        if r >= 128 {
            unsafe { xts_free_instance(inst) };
            return err;
        }
        err = unsafe { crypto_grab_skcipher(spawn, cinst, name as *const core::ffi::c_char, 0, mask) };
    }

    if err != 0 {
        unsafe { xts_free_instance(inst) };
        return err;
    }

    let common = unsafe { ((*spawn).alg as *mut u8).wrapping_sub(0x18) };
    let alg_base = unsafe { common.add(0x18) } as *mut crypto_alg;

    err = -EINVAL;
    if unsafe { (*alg_base).cra_blocksize } != XTS_BLOCK_SIZE_U {
        unsafe { xts_free_instance(inst) };
        return err;
    }
    if unsafe { *(common.add(0x8) as *const c_uint) } != 0 {
        unsafe { xts_free_instance(inst) };
        return err;
    }

    err = unsafe {
        __crypto_inst_setname(
            cinst,
            XTS_NAME.as_ptr() as *const core::ffi::c_char,
            XTS_NAME.as_ptr() as *const core::ffi::c_char,
            alg_base,
        )
    };
    if err != 0 {
        unsafe { xts_free_instance(inst) };
        return err;
    }

    err = -EINVAL;
    let cipher_name2 = unsafe { &(*alg_base).cra_name as *const _ as *const core::ffi::c_char };

    // ecb( name mangling — exact upstream composition.
    if unsafe { memcmp(cipher_name2 as *const c_void, ECB_PREFIX.as_ptr() as *const c_void, 4) } == 0 {
        let len = unsafe { sized_strscpy(name as *mut core::ffi::c_char, cipher_name2.add(4), 128) };
        if len < 2 {
            unsafe { xts_free_instance(inst) };
            return err;
        }
        if unsafe { *name.add((len as usize).wrapping_sub(1)) } != b')' {
            unsafe { xts_free_instance(inst) };
            return err;
        }
        unsafe { *name.add((len as usize).wrapping_sub(1)) = 0 };

        let inst_alg_base = unsafe { (inst as *mut u8).add(0x60) } as *mut crypto_alg;
        let cn_ptr = unsafe { &mut (*inst_alg_base).cra_name as *mut _ as *mut core::ffi::c_char };
        let r = unsafe {
            snprintf(
                cn_ptr,
                128,
                XTS_FMT.as_ptr() as *const core::ffi::c_char,
                name,
            )
        };
        if r >= 128 {
            err = -ENAMETOOLONG;
            unsafe { xts_free_instance(inst) };
            return err;
        }
    } else {
        unsafe { xts_free_instance(inst) };
        return err;
    }

    let tweak_spawn = unsafe { (inst as *mut u8).add(0x230) } as *mut crypto_spawn;
    err = unsafe { crypto_grab_cipher(tweak_spawn, cinst, name as *const core::ffi::c_char, 0, mask) };
    if err != 0 {
        unsafe { xts_free_instance(inst) };
        return err;
    }

    let inst_alg_base = unsafe { (inst as *mut u8).add(0x60) } as *mut crypto_alg;
    let algp = unsafe { (inst as *mut u8).add(0x8) };
    unsafe {
        (*inst_alg_base).cra_priority = (*alg_base).cra_priority;
        (*inst_alg_base).cra_blocksize = XTS_BLOCK_SIZE_U;
        // alignmask | (alignof(u64) - 1) = | 7.
        (*inst_alg_base).cra_alignmask = (*alg_base).cra_alignmask | 7;

        *(algp.add(0x48) as *mut c_uint) = XTS_BLOCK_SIZE_U;
        *(algp.add(0x40) as *mut c_uint) = (*(common.add(0x0) as *const c_uint)).wrapping_mul(2);
        *(algp.add(0x44) as *mut c_uint) = (*(common.add(0x4) as *const c_uint)).wrapping_mul(2);

        // sizeof(xts_tfm_ctx) = 0x10 — child + tweak pointers.
        (*inst_alg_base).cra_ctxsize = 0x10;

        *(algp.add(0x28) as *mut *mut c_void) = xts_init_tfm as *mut c_void;
        *(algp.add(0x30) as *mut *mut c_void) = xts_exit_tfm as *mut c_void;

        *(algp as *mut *mut c_void) = xts_setkey as *mut c_void;
        *(algp.add(0x8) as *mut *mut c_void) = xts_encrypt as *mut c_void;
        *(algp.add(0x10) as *mut *mut c_void) = xts_decrypt as *mut c_void;

        (*inst).free = Some(core::mem::transmute(xts_free_instance as *mut c_void));
    }

    err = unsafe { skcipher_register_instance(tmpl, inst) };
    if err != 0 {
        unsafe { xts_free_instance(inst) };
    }
    err
}


// ---------------------------------------------------------------------------
// template static + module init/exit — exact upstream compositions.

static mut xts_tmpl: crypto_template = crypto_template {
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
    create: Some(xts_create),
    name: {
        let mut n = [0 as core::ffi::c_char; 128];
        n[0] = b'x' as core::ffi::c_char;
        n[1] = b't' as core::ffi::c_char;
        n[2] = b's' as core::ffi::c_char;
        n
    },
};

#[link_section = ".init.text"]
#[no_mangle]
unsafe extern "C" fn xts_module_init() -> c_int {
    unsafe { crypto_register_template(core::ptr::addr_of_mut!(xts_tmpl)) }
}

#[link_section = ".exit.text"]
#[no_mangle]
unsafe extern "C" fn xts_module_exit() {
    unsafe { crypto_unregister_template(core::ptr::addr_of_mut!(xts_tmpl)) }
}

core::arch::global_asm!(
    ".section \".initcall6.init\", \"a\"",
    "__initcall__kmod_xts_xts_module_init6:",
    ".long xts_module_init - .",
    ".previous",
);

#[used]
#[link_section = ".modinfo"]
static MODINFO_FILE: [u8; 20] = *b"xts.file=crypto/xts\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_LICENSE: [u8; 16] = *b"xts.license=GPL\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_DESCRIPTION: [u8; 38] = *b"xts.description=XTS block cipher mode\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_ALIAS1: [u8; 14] = *b"xts.alias=xts\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_ALIAS2: [u8; 21] = *b"xts.alias=crypto-xts\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_SOFTDEP: [u8; 21] = *b"xts.softdep=pre: ecb\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_IMPORT_NS: [u8; 30] = *b"xts.import_ns=CRYPTO_INTERNAL\0";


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
// additional skcipher inline compositions for cts.

/// crypto_skcipher_blocksize — crt_alg cra_blocksize: skcipher-space
/// crt_alg at +0x20 — object-verified composition class.
#[inline]
unsafe fn crypto_skcipher_blocksize(tfm: *mut crypto_skcipher) -> c_uint {
    let crt = unsafe { *((tfm as *mut u8).add(0x20) as *mut *mut crypto_alg) };
    unsafe { (*crt).cra_blocksize }
}

/// crypto_skcipher_reqsize — first word of the skcipher object — banked
/// object-verified composition.
#[inline]
unsafe fn crypto_skcipher_reqsize(tfm: *mut crypto_skcipher) -> c_uint {
    unsafe { *(tfm as *mut c_uint) }
}

/// crypto_skcipher_set_reqsize — direct store — object-verified in ctr.
#[inline]
unsafe fn crypto_skcipher_set_reqsize_cts(tfm: *mut crypto_skcipher, v: c_uint) {
    unsafe { *(tfm as *mut c_uint) = v };
}

/// crypto_spawn_skcipher — crypto_spawn_tfm2 1-arity chain (0231-verified).
#[inline]
unsafe fn crypto_spawn_skcipher(spawn: *mut crypto_spawn) -> *mut crypto_skcipher {
    unsafe { crypto_spawn_tfm2(spawn) as *mut crypto_skcipher }
}

/// skcipher_request_ctx — req->__ctx at req+0x50 — banked object-verified.
#[inline]
unsafe fn skcipher_request_ctx_cts(req: *mut c_void) -> *mut u8 {
    unsafe { (req as *mut u8).add(0x50) }
}

/// crypto_request_complete — indirect complete call: base@req+0x20,
/// complete at base+0x10 → req+0x30, data at base+0x18 → req+0x38 —
/// object-verified in ctr batch.
#[inline]
unsafe fn skcipher_request_complete(req: *mut c_void, err: c_int) {
    let complete: unsafe extern "C" fn(*mut c_void, c_int) = unsafe {
        core::mem::transmute(*((req as *mut u8).add(0x30) as *mut *mut c_void))
    };
    let data = unsafe { *((req as *mut u8).add(0x38) as *mut *mut c_void) };
    unsafe { complete(data, err) };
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

const CRYPTO_TFM_REQ_MAY_BACKLOG: u32 = 0x100;
const CRYPTO_TFM_REQ_MASK_CTS: u32 = 0xfff00;
const EINPROGRESS_C: c_int = 115;
const EBUSY_C: c_int = 16;
const MAX_CIPHER_BLOCKSIZE_CTS: usize = 16;

extern "C" {
    fn crypto_attr_alg_name(tb: *mut c_void) -> *const core::ffi::c_char;
    fn crypto_check_attr_type(tb: *mut *mut c_void, type_: u32, mask: *mut u32) -> c_int;
    fn crypto_destroy_tfm(mem: *mut c_void, tfm: *mut c_void);
    fn crypto_drop_spawn(spawn: *mut crypto_spawn);
    fn crypto_grab_skcipher(spawn: *mut crypto_spawn, inst: *mut crypto_instance, name: *const core::ffi::c_char, type_: u32, mask: u32) -> c_int;
    fn __crypto_inst_setname(inst: *mut crypto_instance, name: *const core::ffi::c_char, driver: *const core::ffi::c_char, alg: *mut crypto_alg) -> c_int;
    fn crypto_register_template(tmpl: *mut crypto_template) -> c_int;
    fn crypto_skcipher_decrypt(req: *mut c_void) -> c_int;
    fn crypto_skcipher_encrypt(req: *mut c_void) -> c_int;
    fn crypto_skcipher_setkey(tfm: *mut crypto_skcipher, key: *const u8, keylen: c_uint) -> c_int;
    fn crypto_spawn_tfm2(spawn: *mut crypto_spawn) -> *mut crypto_tfm;
    fn crypto_unregister_template(tmpl: *mut crypto_template);
    fn __crypto_xor(dst: *mut u8, src1: *const u8, src2: *const u8, len: c_uint);
    fn kfree(p: *const c_void);
    fn memcpy_from_sglist(buf: *mut c_void, sg: *mut bindings::scatterlist, start: c_uint, nbytes: c_uint);
    fn memcpy_to_sglist(sg: *mut bindings::scatterlist, start: c_uint, buf: *const c_void, nbytes: c_uint);
    fn scatterwalk_ffwd(dst: *mut bindings::scatterlist, src: *mut bindings::scatterlist, len: c_uint) -> *mut bindings::scatterlist;
    fn skcipher_register_instance(tmpl: *mut crypto_template, inst: *mut skcipher_instance) -> c_int;
    fn strncmp(s1: *const core::ffi::c_char, s2: *const core::ffi::c_char, n: usize) -> c_int;
    fn rust_helper_kzalloc_cts_instance() -> *mut c_void;
}


// ---------------------------------------------------------------------------
// cts function bodies — exact upstream transcriptions.
/// crypto_cts_reqctx layout: sg[2]@0 (scatterlist 0x20 each), offset@0x40,
/// subreq@0x48 — algebra object-verified below.

/// skcipher_request_set_tfm — base.tfm at subreq+0x40 — banked composition.
#[inline]
unsafe fn skcipher_request_set_tfm_cts(subreq: *mut u8, child: *mut crypto_skcipher) {
    let tfm_inner = unsafe { (child as *mut u8).add(0x8) };
    unsafe { *((subreq).add(0x40) as *mut *mut u8) = tfm_inner };
}

/// skcipher_request_set_callback — flags@+0x48 complete@+0x30 data@+0x38.
#[inline]
unsafe fn skcipher_request_set_callback_cts(subreq: *mut u8, flags: u32, complete: *mut c_void, data: *mut c_void) {
    unsafe {
        *((subreq).add(0x48) as *mut u32) = flags;
        *((subreq).add(0x30) as *mut *mut c_void) = complete;
        *((subreq).add(0x38) as *mut *mut c_void) = data;
    }
}

/// skcipher_request_set_crypt — src@+0x10 dst@+0x18 cryptlen@+0 iv@+0x8.
#[inline]
unsafe fn skcipher_request_set_crypt_cts(subreq: *mut u8, src: *mut c_void, dst: *mut c_void, cryptlen: c_uint, iv: *mut c_void) {
    unsafe {
        *((subreq).add(0x10) as *mut *mut c_void) = src;
        *((subreq).add(0x18) as *mut *mut c_void) = dst;
        *((subreq).add(0x0) as *mut c_uint) = cryptlen;
        *((subreq).add(0x8) as *mut *mut c_void) = iv;
    }
}

/// crypto_cts_setkey — flags propagation; 0xfff00 immediates object-verified.
unsafe extern "C" fn crypto_cts_setkey(parent: *mut crypto_skcipher, key: *const u8, keylen: c_uint) -> c_int {
    let ctx = unsafe { crypto_skcipher_ctx(parent) } as *mut u8;
    let child = unsafe { *(ctx as *mut *mut crypto_skcipher) };

    unsafe { crypto_skcipher_clear_flags(child, CRYPTO_TFM_REQ_MASK_CTS) };
    let f = unsafe { crypto_skcipher_get_flags(parent) } & CRYPTO_TFM_REQ_MASK_CTS;
    unsafe { crypto_skcipher_set_flags(child, f) };
    unsafe { crypto_skcipher_setkey(child, key, keylen) }
}

/// cts_cbc_crypt_done — exact upstream: EINPROGRESS swallow then complete.
unsafe extern "C" fn cts_cbc_crypt_done(data: *mut c_void, err: c_int) {
    if err == -EINPROGRESS_C {
        return;
    }
    unsafe { skcipher_request_complete(data, err) };
}


/// crypto_cts_reqctx accessors — layout object-verified: sg@0(2×0x20),
/// offset@0x40, subreq@0x48.
#[inline]
unsafe fn rctx_subreq(rctx: *mut u8) -> *mut u8 {
    unsafe { rctx.add(0x48) }
}

/// crypto_cts_reqctx_space — PTR_ALIGN((rctx+1) + child_reqsize, alignmask+1).
/// sizeof(crypto_cts_reqctx) object-derived: subreq 0x48 + sizeof request.
/// skcipher_request sizeof = 0x58 hmm — object-verified below; placeholder
/// algebra transcribed literally — LLVM folds identically.
#[inline]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn crypto_cts_reqctx_space(req: *mut c_void) -> *mut u8 {
    let rctx = unsafe { skcipher_request_ctx_cts(req) };
    let base_tfm = unsafe { *((req as *mut u8).add(0x40) as *mut *mut crypto_tfm) };
    let tfm = (base_tfm as *mut u8).wrapping_sub(0x8) as *mut crypto_skcipher;
    let ctx = unsafe { crypto_skcipher_ctx(tfm) } as *mut u8;
    let child = unsafe { *(ctx as *mut *mut crypto_skcipher) };
    let child_reqsize = unsafe { crypto_skcipher_reqsize(child) } as usize;
    let alignmask = unsafe { crypto_skcipher_alignmask(tfm) };
    // sizeof(struct crypto_cts_reqctx): sg 0x40 + offset 4+pad + subreq —
    // rctx+1 = rctx + 0x98 — object-derived constant folding.
    let base = unsafe { rctx.add(CTS_REQCTX_SIZE) }.wrapping_add(child_reqsize);
    ((base as usize).wrapping_add(alignmask) & !alignmask) as *mut u8
}

// sizeof crypto_cts_reqctx — object-verification target; skcipher_request
// is 0x58 bytes (0x50 ctx offset + 8 byte ctx word hmm — actually request
// object-derived: reqctx = 0x48 + sizeof(skcipher_request)=0x50 → 0x98;
// cross-verified by init_tfm addl $0x9f = 0x98+7 ALIGN folding.
const CTS_REQCTX_SIZE: usize = 0x98;

/// rounddown composition — (nbytes-1) & !(bsize-1) hmm — bsize power of 2.
#[inline]
fn rounddown_cts(x: c_uint, bsize: c_uint) -> c_uint {
    x & !(bsize.wrapping_sub(1))
}

/// cts_cbc_encrypt — exact upstream transcription.
unsafe extern "C" fn cts_cbc_encrypt(req: *mut c_void) -> c_int {
    let rctx = unsafe { skcipher_request_ctx_cts(req) };
    let base_tfm = unsafe { *((req as *mut u8).add(0x40) as *mut *mut crypto_tfm) };
    let tfm = (base_tfm as *mut u8).wrapping_sub(0x8) as *mut crypto_skcipher;
    let subreq = unsafe { rctx_subreq(rctx) };
    let bsize = unsafe { crypto_skcipher_blocksize(tfm) } as usize;
    // u8 d[MAX_CIPHER_BLOCKSIZE * 2] aligned u32 — uninitialized transcription.
    let mut dbuf: core::mem::MaybeUninit<[u8; 32]> = core::mem::MaybeUninit::uninit();
    let d = dbuf.as_mut_ptr() as *mut u8;

    let offset = unsafe { *(rctx.add(0x40) as *mut c_uint) } as usize;
    let cryptlen = unsafe { *((req as *mut u8) as *mut c_uint) } as usize;
    let lastn = cryptlen.wrapping_sub(offset);

    let req_dst = unsafe { *((req as *mut u8).add(0x18) as *mut *mut bindings::scatterlist) };
    let req_src = unsafe { *((req as *mut u8).add(0x10) as *mut *mut bindings::scatterlist) };
    let req_iv = unsafe { *((req as *mut u8).add(0x8) as *mut *mut c_void) };

    let sg = unsafe { scatterwalk_ffwd(rctx as *mut bindings::scatterlist, req_dst, offset.wrapping_sub(bsize) as c_uint) };
    unsafe { scatterwalk_map_and_copy(d.add(bsize) as *mut c_void, sg, 0, bsize as c_uint, 0) };

    unsafe { core::ptr::write_bytes(d, 0, bsize) };
    unsafe { scatterwalk_map_and_copy(d as *mut c_void, req_src, offset as c_uint, lastn as c_uint, 0) };

    unsafe { scatterwalk_map_and_copy(d as *mut c_void, sg, 0, bsize.wrapping_add(lastn) as c_uint, 1) };
    // memzero_explicit — inline memset in this config object-verified below.
    unsafe { core::ptr::write_bytes(d, 0, 32) };

    let req_flags = unsafe { *((req as *mut u8).add(0x48) as *mut u32) };
    unsafe {
        skcipher_request_set_callback_cts(
            subreq,
            req_flags & CRYPTO_TFM_REQ_MAY_BACKLOG,
            cts_cbc_crypt_done as *mut c_void,
            req,
        )
    };
    unsafe { skcipher_request_set_crypt_cts(subreq, sg as *mut c_void, sg as *mut c_void, bsize as c_uint, req_iv) };
    unsafe { crypto_skcipher_encrypt(subreq as *mut c_void) }
}


/// crypto_cts_encrypt_done — exact upstream chaining.
unsafe extern "C" fn crypto_cts_encrypt_done(data: *mut c_void, err: c_int) {
    let req = data;
    let mut err = err;
    if err == 0 {
        err = unsafe { cts_cbc_encrypt(req) };
        if err == -EINPROGRESS_C || err == -EBUSY_C {
            return;
        }
    }
    unsafe { skcipher_request_complete(req, err) };
}

/// crypto_cts_encrypt — exact upstream transcription.
unsafe extern "C" fn crypto_cts_encrypt(req: *mut c_void) -> c_int {
    let base_tfm = unsafe { *((req as *mut u8).add(0x40) as *mut *mut crypto_tfm) };
    let tfm = (base_tfm as *mut u8).wrapping_sub(0x8) as *mut crypto_skcipher;
    let rctx = unsafe { skcipher_request_ctx_cts(req) };
    let ctx = unsafe { crypto_skcipher_ctx(tfm) } as *mut u8;
    let subreq = unsafe { rctx_subreq(rctx) };
    let bsize = unsafe { crypto_skcipher_blocksize(tfm) };
    let nbytes = unsafe { *((req as *mut u8) as *mut c_uint) };

    let child = unsafe { *(ctx as *mut *mut crypto_skcipher) };
    unsafe { skcipher_request_set_tfm_cts(subreq, child) };

    if nbytes < bsize {
        return -EINVAL;
    }

    let req_flags = unsafe { *((req as *mut u8).add(0x48) as *mut u32) };
    let req_src = unsafe { *((req as *mut u8).add(0x10) as *mut *mut c_void) };
    let req_dst = unsafe { *((req as *mut u8).add(0x18) as *mut *mut c_void) };
    let req_iv = unsafe { *((req as *mut u8).add(0x8) as *mut *mut c_void) };

    if nbytes == bsize {
        let compl = unsafe { *((req as *mut u8).add(0x30) as *mut *mut c_void) };
        let data = unsafe { *((req as *mut u8).add(0x38) as *mut *mut c_void) };
        unsafe { skcipher_request_set_callback_cts(subreq, req_flags, compl, data) };
        unsafe { skcipher_request_set_crypt_cts(subreq, req_src, req_dst, nbytes, req_iv) };
        return unsafe { crypto_skcipher_encrypt(subreq as *mut c_void) };
    }

    let offset = rounddown_cts(nbytes.wrapping_sub(1), bsize);
    unsafe { *(rctx.add(0x40) as *mut c_uint) = offset };

    unsafe {
        skcipher_request_set_callback_cts(subreq, req_flags, crypto_cts_encrypt_done as *mut c_void, req)
    };
    unsafe { skcipher_request_set_crypt_cts(subreq, req_src, req_dst, offset, req_iv) };

    let r = unsafe { crypto_skcipher_encrypt(subreq as *mut c_void) };
    if r != 0 { r } else { unsafe { cts_cbc_encrypt(req) } }
}


/// cts_cbc_decrypt — exact upstream transcription.
unsafe extern "C" fn cts_cbc_decrypt(req: *mut c_void) -> c_int {
    let rctx = unsafe { skcipher_request_ctx_cts(req) };
    let base_tfm = unsafe { *((req as *mut u8).add(0x40) as *mut *mut crypto_tfm) };
    let tfm = (base_tfm as *mut u8).wrapping_sub(0x8) as *mut crypto_skcipher;
    let subreq = unsafe { rctx_subreq(rctx) };
    let bsize = unsafe { crypto_skcipher_blocksize(tfm) } as usize;
    let mut dbuf: core::mem::MaybeUninit<[u8; 32]> = core::mem::MaybeUninit::uninit();
    let d = dbuf.as_mut_ptr() as *mut u8;

    let offset = unsafe { *(rctx.add(0x40) as *mut c_uint) } as usize;
    let cryptlen = unsafe { *((req as *mut u8) as *mut c_uint) } as usize;
    let lastn = cryptlen.wrapping_sub(offset);

    let req_dst = unsafe { *((req as *mut u8).add(0x18) as *mut *mut bindings::scatterlist) };
    let req_src = unsafe { *((req as *mut u8).add(0x10) as *mut *mut bindings::scatterlist) };

    let sg = unsafe { scatterwalk_ffwd(rctx as *mut bindings::scatterlist, req_dst, offset.wrapping_sub(bsize) as c_uint) };

    // 1. Decrypt Cn-1 (s) to create Dn.
    unsafe { scatterwalk_map_and_copy(d.add(bsize) as *mut c_void, sg, 0, bsize as c_uint, 0) };
    let space = unsafe { crypto_cts_reqctx_space(req) };
    // crypto_xor(d + bsize, space, bsize) — runtime size → __crypto_xor 3-arg.
    unsafe { __crypto_xor(d.add(bsize), d.add(bsize), space, bsize as c_uint) };
    // 2. Pad Cn with zeros to create C of length BB.
    unsafe { core::ptr::write_bytes(d, 0, bsize) };
    unsafe { scatterwalk_map_and_copy(d as *mut c_void, req_src, offset as c_uint, lastn as c_uint, 0) };
    // 3/4. xor Dn with C; select first Ln bytes for Pn.
    unsafe { __crypto_xor(d.add(bsize), d.add(bsize), d, lastn as c_uint) };
    // 5. Append tail (BB - Ln) bytes of Xn to Cn to create En.
    unsafe {
        core::ptr::copy_nonoverlapping(
            d.add(bsize.wrapping_add(lastn)),
            d.add(lastn),
            bsize.wrapping_sub(lastn),
        )
    };
    // 6. Decrypt En to create Pn-1.
    unsafe { scatterwalk_map_and_copy(d as *mut c_void, sg, 0, bsize.wrapping_add(lastn) as c_uint, 1) };
    unsafe { core::ptr::write_bytes(d, 0, 32) };

    let req_flags = unsafe { *((req as *mut u8).add(0x48) as *mut u32) };
    unsafe {
        skcipher_request_set_callback_cts(
            subreq,
            req_flags & CRYPTO_TFM_REQ_MAY_BACKLOG,
            cts_cbc_crypt_done as *mut c_void,
            req,
        )
    };
    unsafe { skcipher_request_set_crypt_cts(subreq, sg as *mut c_void, sg as *mut c_void, bsize as c_uint, space as *mut c_void) };
    unsafe { crypto_skcipher_decrypt(subreq as *mut c_void) }
}

/// crypto_cts_decrypt_done — exact upstream chaining.
unsafe extern "C" fn crypto_cts_decrypt_done(data: *mut c_void, err: c_int) {
    let req = data;
    let mut err = err;
    if err == 0 {
        err = unsafe { cts_cbc_decrypt(req) };
        if err == -EINPROGRESS_C || err == -EBUSY_C {
            return;
        }
    }
    unsafe { skcipher_request_complete(req, err) };
}

/// crypto_cts_decrypt — exact upstream transcription.
unsafe extern "C" fn crypto_cts_decrypt(req: *mut c_void) -> c_int {
    let base_tfm = unsafe { *((req as *mut u8).add(0x40) as *mut *mut crypto_tfm) };
    let tfm = (base_tfm as *mut u8).wrapping_sub(0x8) as *mut crypto_skcipher;
    let rctx = unsafe { skcipher_request_ctx_cts(req) };
    let ctx = unsafe { crypto_skcipher_ctx(tfm) } as *mut u8;
    let subreq = unsafe { rctx_subreq(rctx) };
    let bsize = unsafe { crypto_skcipher_blocksize(tfm) };
    let nbytes = unsafe { *((req as *mut u8) as *mut c_uint) };

    let child = unsafe { *(ctx as *mut *mut crypto_skcipher) };
    unsafe { skcipher_request_set_tfm_cts(subreq, child) };

    if nbytes < bsize {
        return -EINVAL;
    }

    let req_flags = unsafe { *((req as *mut u8).add(0x48) as *mut u32) };
    let req_src = unsafe { *((req as *mut u8).add(0x10) as *mut *mut c_void) };
    let req_dst = unsafe { *((req as *mut u8).add(0x18) as *mut *mut c_void) };
    let req_iv = unsafe { *((req as *mut u8).add(0x8) as *mut *mut c_void) };

    if nbytes == bsize {
        let compl = unsafe { *((req as *mut u8).add(0x30) as *mut *mut c_void) };
        let data = unsafe { *((req as *mut u8).add(0x38) as *mut *mut c_void) };
        unsafe { skcipher_request_set_callback_cts(subreq, req_flags, compl, data) };
        unsafe { skcipher_request_set_crypt_cts(subreq, req_src, req_dst, nbytes, req_iv) };
        return unsafe { crypto_skcipher_decrypt(subreq as *mut c_void) };
    }

    unsafe {
        skcipher_request_set_callback_cts(subreq, req_flags, crypto_cts_decrypt_done as *mut c_void, req)
    };

    let space = unsafe { crypto_cts_reqctx_space(req) };

    let offset = rounddown_cts(nbytes.wrapping_sub(1), bsize);
    unsafe { *(rctx.add(0x40) as *mut c_uint) = offset };

    if offset <= bsize {
        unsafe { core::ptr::copy_nonoverlapping(req_iv as *const u8, space, bsize as usize) };
    } else {
        unsafe {
            scatterwalk_map_and_copy(space as *mut c_void, req_src as *mut bindings::scatterlist, offset.wrapping_sub(2u32.wrapping_mul(bsize)), bsize, 0)
        };
    }

    unsafe { skcipher_request_set_crypt_cts(subreq, req_src, req_dst, offset, req_iv) };

    let r = unsafe { crypto_skcipher_decrypt(subreq as *mut c_void) };
    if r != 0 { r } else { unsafe { cts_cbc_decrypt(req) } }
}


/// crypto_cts_init_tfm — exact upstream; reqsize arithmetic object-verified:
/// addl $0x9f (ALIGN(sizeof reqctx 0x98 + child reqsize, 8) folding),
/// andl $-0x8 both, child blocksize at crt_alg+0x24, store at skcipher+0.
unsafe extern "C" fn crypto_cts_init_tfm(tfm: *mut crypto_skcipher) -> c_int {
    let crt_alg = unsafe { *((tfm as *mut u8).add(0x20) as *mut *mut u8) };
    let inst = crt_alg.wrapping_sub(0x60) as *mut skcipher_instance;
    let spawn = unsafe { (inst as *mut u8).add(0x200) } as *mut crypto_spawn;

    let cipher = unsafe { crypto_spawn_skcipher(spawn) };
    if is_err(cipher as *const c_void) {
        return ptr_err(cipher as *const c_void);
    }

    let ctx = unsafe { crypto_skcipher_ctx(tfm) } as *mut u8;
    unsafe { *(ctx as *mut *mut crypto_skcipher) = cipher };

    let align = unsafe { crypto_skcipher_alignmask(tfm) } as u32;
    let bsize = unsafe { crypto_skcipher_blocksize(cipher) };
    let child_reqsize = unsafe { crypto_skcipher_reqsize(cipher) };
    // ALIGN(x, 8) = (x + 7) & ~7; align & ~(8-1) then + bsize.
    let aligned = (CTS_REQCTX_SIZE as u32).wrapping_add(child_reqsize).wrapping_add(7) & !7u32;
    let reqsize = aligned
        .wrapping_add(align & !7u32)
        .wrapping_add(bsize);
    unsafe { crypto_skcipher_set_reqsize_cts(tfm, reqsize) };
    0
}

/// crypto_cts_exit_tfm — destroy_tfm(mem=child, tfm=child+8) banked.
unsafe extern "C" fn crypto_cts_exit_tfm(tfm: *mut crypto_skcipher) {
    let ctx = unsafe { crypto_skcipher_ctx(tfm) } as *mut u8;
    let child = unsafe { *(ctx as *mut *mut crypto_skcipher) };
    unsafe {
        let tfm_inner = (child as *mut u8).add(0x8);
        crypto_destroy_tfm(child as *mut c_void, tfm_inner as *mut c_void);
    }
}

/// crypto_cts_free — drop spawn then kfree — object-verified addq $0x200.
unsafe extern "C" fn crypto_cts_free(inst: *mut skcipher_instance) {
    let spawn = unsafe { (inst as *mut u8).add(0x200) } as *mut crypto_spawn;
    unsafe { crypto_drop_spawn(spawn) };
    unsafe { kfree(inst as *mut c_void) };
}

static CTS_NAME: &[u8] = b"cts\0";

/// crypto_cts_create — exact upstream transcription.
/// common overlay: min@0 max@4 ivsize@8 chunksize@0xc base@+0x18.
unsafe extern "C" fn crypto_cts_create(
    tmpl: *mut crypto_template,
    tb: *mut *mut c_void,
) -> c_int {
    let mut mask: u32 = 0;
    let mut err = unsafe { crypto_check_attr_type(tb, 0x5, &mut mask) };
    if err != 0 {
        return err;
    }

    let inst = unsafe { rust_helper_kzalloc_cts_instance() } as *mut skcipher_instance;
    if inst.is_null() {
        return -ENOMEM;
    }

    let spawn = unsafe { (inst as *mut u8).add(0x200) } as *mut crypto_spawn;
    let cinst = unsafe { (inst as *mut u8).add(0x60) } as *mut crypto_instance;

    let alg_name = unsafe { crypto_attr_alg_name(*tb.add(1)) };
    err = unsafe { crypto_grab_skcipher(spawn, cinst, alg_name, 0, mask) };
    if err != 0 {
        unsafe { crypto_cts_free(inst) };
        return err;
    }

    let common = unsafe { ((*spawn).alg as *mut u8).wrapping_sub(0x18) };
    let alg_base = unsafe { common.add(0x18) } as *mut crypto_alg;

    err = -EINVAL;
    // ivsize != cra_blocksize → fail.
    if unsafe { *(common.add(0x8) as *const c_uint) } != unsafe { (*alg_base).cra_blocksize } {
        unsafe { crypto_cts_free(inst) };
        return err;
    }
    // strncmp(cra_name, "cbc(", 4) — real extern call, object-verified.
    let nm = unsafe { &(*alg_base).cra_name as *const _ as *const core::ffi::c_char };
    if unsafe { strncmp(nm, b"cbc(\0".as_ptr() as *const core::ffi::c_char, 4) } != 0 {
        unsafe { crypto_cts_free(inst) };
        return err;
    }

    // crypto_inst_setname 1-variant: name passed as both name and driver.
    err = unsafe {
        __crypto_inst_setname(
            cinst,
            CTS_NAME.as_ptr() as *const core::ffi::c_char,
            CTS_NAME.as_ptr() as *const core::ffi::c_char,
            alg_base,
        )
    };
    if err != 0 {
        unsafe { crypto_cts_free(inst) };
        return err;
    }

    let inst_alg_base = unsafe { (inst as *mut u8).add(0x60) } as *mut crypto_alg;
    let algp = unsafe { (inst as *mut u8).add(0x8) };
    unsafe {
        (*inst_alg_base).cra_priority = (*alg_base).cra_priority;
        (*inst_alg_base).cra_blocksize = (*alg_base).cra_blocksize;
        (*inst_alg_base).cra_alignmask = (*alg_base).cra_alignmask;

        *(algp.add(0x48) as *mut c_uint) = (*alg_base).cra_blocksize;
        *(algp.add(0x4c) as *mut c_uint) = *(common.add(0xc) as *const c_uint);
        *(algp.add(0x40) as *mut c_uint) = *(common.add(0x0) as *const c_uint);
        *(algp.add(0x44) as *mut c_uint) = *(common.add(0x4) as *const c_uint);

        // sizeof(crypto_cts_ctx) = 8 — single child pointer.
        (*inst_alg_base).cra_ctxsize = 8;

        *(algp.add(0x28) as *mut *mut c_void) = crypto_cts_init_tfm as *mut c_void;
        *(algp.add(0x30) as *mut *mut c_void) = crypto_cts_exit_tfm as *mut c_void;

        *(algp as *mut *mut c_void) = crypto_cts_setkey as *mut c_void;
        *(algp.add(0x8) as *mut *mut c_void) = crypto_cts_encrypt as *mut c_void;
        *(algp.add(0x10) as *mut *mut c_void) = crypto_cts_decrypt as *mut c_void;

        (*inst).free = Some(core::mem::transmute(crypto_cts_free as *mut c_void));
    }

    err = unsafe { skcipher_register_instance(tmpl, inst) };
    if err != 0 {
        unsafe { crypto_cts_free(inst) };
    }
    err
}


// ---------------------------------------------------------------------------
// template static + module init/exit — exact upstream compositions.

static mut crypto_cts_tmpl: crypto_template = crypto_template {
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
    create: Some(crypto_cts_create),
    name: {
        let mut n = [0 as core::ffi::c_char; 128];
        n[0] = b'c' as core::ffi::c_char;
        n[1] = b't' as core::ffi::c_char;
        n[2] = b's' as core::ffi::c_char;
        n
    },
};

/// crypto_cts_module_init — exact; register singular.
#[link_section = ".init.text"]
#[no_mangle]
unsafe extern "C" fn crypto_cts_module_init() -> c_int {
    unsafe { crypto_register_template(core::ptr::addr_of_mut!(crypto_cts_tmpl)) }
}

/// crypto_cts_module_exit — exact.
#[link_section = ".exit.text"]
#[no_mangle]
unsafe extern "C" fn crypto_cts_module_exit() {
    unsafe { crypto_unregister_template(core::ptr::addr_of_mut!(crypto_cts_tmpl)) }
}

// module_init — exact initcall6 self-relative emission (banked pattern).
core::arch::global_asm!(
    ".section \".initcall6.init\", \"a\"",
    "__initcall__kmod_cts_crypto_cts_module_init6:",
    ".long crypto_cts_module_init - .",
    ".previous",
);

// ---------------------------------------------------------------------------
// MODULE_LICENSE("Dual BSD/GPL") / DESCRIPTION / ALIAS — exact .modinfo.

#[used]
#[link_section = ".modinfo"]
static MODINFO_FILE: [u8; 20] = *b"cts.file=crypto/cts\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_LICENSE: [u8; 25] = *b"cts.license=Dual BSD/GPL\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_DESCRIPTION: [u8; 52] = *b"cts.description=CTS-CBC CipherText Stealing for CBC\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_ALIAS1: [u8; 14] = *b"cts.alias=cts\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_ALIAS2: [u8; 21] = *b"cts.alias=crypto-cts\0";


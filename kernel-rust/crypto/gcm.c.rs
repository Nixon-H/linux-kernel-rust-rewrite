// SPDX-License-Identifier: GPL-2.0-or-later
//! crypto/gcm.c — exact Rust transcription (batch D).
//!
//! GCM AEAD template + gcm_base/rfc4106/rfc4543 variants — four templates
//! in an array static. Consumes the migrated aead/algapi/skcipher/
//! scatterwalk Rust machinery (Rust-to-Rust at link time).
//!
//! Composition resolutions (object-verified against pristine gcm.o):
//! - aead_request: base@0(0x30) assoclen@0x30 cryptlen@0x34 iv@0x38
//!   src@0x40 dst@0x48 __ctx@0x50 — sizeof 0x50.
//! - crypto_aead: authsize@0 reqsize@4 base@8 — ctx at aead+0x28
//!   (tfm+0x20 through the request's base.tfm).
//! - aead_instance sizeof 0x1e8; spawn ctx at inst+0x1e8; crypto_instance
//!   s.base at inst+0x48 — spawn_alg at crt_alg+0x1a0 init_tfm algebra.
//! - crypto_alg: cra_blocksize@0x24 cra_ctxsize@0x28 cra_alignmask@0x2c
//!   cra_priority@0x34 cra_name@0x3c cra_driver_name@0xbc sizeof 0x188.
//! - scatterlist sizeof 0x20 (dma_length present); sg_set_buf virt_to_phys
//!   x86 composition: buf >= __START_KERNEL_map(0xffffffff80000000) →
//!   phys = buf - START + phys_base else phys = buf - page_offset_base;
//!   page = vmemmap_base + (phys >> 12) * 64 — object-verified.
//! - crypto_gcm_req_priv_ctx: iv@0(16) auth_tag@0x10 iauth_tag@0x20
//!   src[3]@0x30 dst[3]@0x90 skreq@0xf0 — sizeof 0x140 object-verified
//!   (init_tfm lea 0x140).
//! - setkey data: h@0 iv@0x10 wait@0x20 sg@0x48 req@0x68 sizeof 0xb8
//!   object-verified (add $0xb8); completion.done@wait+0 swait@wait+8
//!   err@wait+0x20; flags 0x600 = MAY_SLEEP|MAY_BACKLOG.
//! - crypto_rfc4106_req_ctx: src[3]@0 dst[3]@0x60 subreq@0xc0 sizeof 0x110
//!   (crypt lea 0x110/0x160 object-verified).
//! - HIGHMEM unset: scatterwalk_map = page_address+offset, clamp limit
//!   PAGE_SIZE, done_src pure advance — per scatterwalk batch 0225.
//! - WARN/VM_WARN zero-machinery per config; BUG_ON in sg_assign_page is
//!   a bare ud2 guard (no __bug_table in pristine).
//! - crypto_tfm_ctx_alignment() = 8 — ALIGN(reqsize,8)/mask ~7 immediates
//!   object-verified in init_tfm bodies.

#![allow(dead_code)]
#![allow(missing_docs)]
#![allow(non_upper_case_globals)]
#![allow(private_interfaces)]

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};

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

/// crypto_alg exact mirror — cra_name@0x3c cra_driver_name@0xbc
/// cra_type@0x140 cra_u@0x148 sizeof 0x188 (object-verified algebra).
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

/// include/crypto/algapi.h — struct crypto_instance with the union tail
/// (sizeof 0x1a0 — object-verified).
#[repr(C)]
pub struct crypto_instance {
    alg: crypto_alg,
    tmpl: *mut crypto_template,
    u: crypto_instance_u,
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

/// include/crypto/internal/skcipher.h — struct crypto_skcipher_spawn.
#[repr(C)]
pub struct crypto_skcipher_spawn {
    base: crypto_spawn,
}

/// include/crypto/internal/aead.h — struct crypto_aead_spawn.
#[repr(C)]
pub struct crypto_aead_spawn {
    base: crypto_spawn,
}

/// include/crypto/aead.h — struct crypto_aead.
#[repr(C)]
pub struct crypto_aead {
    authsize: c_uint,
    reqsize: c_uint,
    base: crypto_tfm,
}

/// include/crypto/aead.h — struct aead_alg, exact field order:
/// setkey@0 setauthsize@8 encrypt@0x10 decrypt@0x18 init@0x20 exit@0x28
/// ivsize@0x30 maxauthsize@0x34 chunksize@0x38 base@0x40.
#[repr(C)]
pub struct aead_alg {
    setkey: Option<unsafe extern "C" fn(*mut crypto_aead, *const u8, c_uint) -> c_int>,
    setauthsize: Option<unsafe extern "C" fn(*mut crypto_aead, c_uint) -> c_int>,
    encrypt: Option<unsafe extern "C" fn(*mut aead_request) -> c_int>,
    decrypt: Option<unsafe extern "C" fn(*mut aead_request) -> c_int>,
    init: Option<unsafe extern "C" fn(*mut crypto_aead) -> c_int>,
    exit: Option<unsafe extern "C" fn(*mut crypto_aead)>,
    ivsize: c_uint,
    maxauthsize: c_uint,
    chunksize: c_uint,
    base: crypto_alg,
}

/// include/crypto/internal/aead.h — struct aead_instance.
/// head length offsetof(aead_alg, base) = 0x40; s.base @ 0x48;
/// sizeof 0x1e8 object-verified.
#[repr(C)]
pub struct aead_instance {
    free: Option<unsafe extern "C" fn(*mut aead_instance)>,
    u: aead_instance_u,
}

#[repr(C)]
union aead_instance_u {
    s: core::mem::ManuallyDrop<aead_instance_s>,
    alg: core::mem::ManuallyDrop<aead_alg>,
}

#[repr(C)]
struct aead_instance_s {
    head: [core::ffi::c_char; 0x40],
    base: crypto_instance,
}

/// include/linux/crypto.h — struct crypto_async_request exact:
/// list@0(0x10) complete@0x10 data@0x18 tfm@0x20 flags@0x28 sizeof 0x30.
#[repr(C)]
pub struct crypto_async_request {
    list: bindings::list_head,
    complete: Option<unsafe extern "C" fn(*mut crypto_async_request, c_int)>,
    data: *mut c_void,
    tfm: *mut crypto_tfm,
    flags: u32,
}

/// include/crypto/aead.h — struct aead_request, exact field order.
#[repr(C)]
pub struct aead_request {
    base: crypto_async_request,
    assoclen: c_uint,
    cryptlen: c_uint,
    iv: *mut u8,
    src: *mut bindings::scatterlist,
    dst: *mut bindings::scatterlist,
}

/// include/crypto/skcipher.h — struct skcipher_request exact:
/// cryptlen@0 iv@8 src@0x10 dst@0x18 base@0x20 sizeof 0x50.
#[repr(C)]
pub struct skcipher_request {
    cryptlen: c_uint,
    _pad: c_uint,
    iv: *mut u8,
    src: *mut bindings::scatterlist,
    dst: *mut bindings::scatterlist,
    base: crypto_async_request,
}

/// include/crypto/skcipher.h — struct crypto_skcipher: reqsize@0 base@8.
#[repr(C)]
pub struct crypto_skcipher {
    reqsize: c_uint,
    _pad: c_uint,
    base: crypto_tfm,
}

/// include/linux/crypto.h — struct crypto_wait — completion
/// bindgen-exposed. completion.done@0 swait@+8 err@0x20 sizeof 0x28.
#[repr(C)]
pub struct crypto_wait {
    completion: bindings::completion,
    err: c_int,
}

/// include/crypto/algapi.h — struct crypto_template (sizeof 0xd0
/// object-verified): list@0(16) instances@0x10 dead@0x18 module@0x20
/// free_work@0x28 create@0x48 name@0x50.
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

#[repr(C)]
struct work_struct_mirror {
    data: bindings::atomic_long_t,
    entry: bindings::list_head,
    func: Option<unsafe extern "C" fn(*mut c_void)>,
}

/// include/crypto/algapi.h — struct scatter_walk: addr@0 sg@8 offset@0x10.
#[repr(C)]
pub struct scatter_walk {
    addr: *mut c_void,
    sg: *mut bindings::scatterlist,
    offset: c_uint,
}

/// include/crypto/gf128hash.h — struct ghash_ctx: key@0 acc@8(16)
/// partial@0x18 sizeof 0x20.
#[repr(C)]
pub struct ghash_ctx {
    key: *const c_void,
    acc: [u8; 16],
    partial: usize,
}

// ---------------------------------------------------------------------------
// gcm.c file-local structs — exact layouts object-verified.

/// crypto_gcm_req_priv_ctx: iv@0 auth_tag@0x10 iauth_tag@0x20 src@0x30
/// dst@0x90 skreq@0xf0 — sizeof 0x140.
#[repr(C)]
struct crypto_gcm_req_priv_ctx {
    iv: [u8; 16],
    auth_tag: [u8; 16],
    iauth_tag: [u8; 16],
    src: [bindings::scatterlist; 3],
    dst: [bindings::scatterlist; 3],
    skreq: skcipher_request,
}

/// crypto_rfc4106_req_ctx: src@0 dst@0x60 subreq@0xc0 — sizeof 0x110.
#[repr(C)]
struct crypto_rfc4106_req_ctx {
    src: [bindings::scatterlist; 3],
    dst: [bindings::scatterlist; 3],
    subreq: aead_request,
}

/// crypto_rfc4543_req_ctx: subreq@0 — sizeof 0x50.
#[repr(C)]
struct crypto_rfc4543_req_ctx {
    subreq: aead_request,
}

/// crypto_gcm_setkey data: h@0 iv@0x10 wait@0x20 sg@0x48 req@0x68 —
/// sizeof 0xb8 object-verified.
#[repr(C)]
struct gcm_setkey_data {
    h: [u8; 16],
    iv: [u8; 16],
    wait: crypto_wait,
    sg: [bindings::scatterlist; 1],
    req: skcipher_request,
}

// ---------------------------------------------------------------------------

const EINVAL: c_int = 22;
const EBADMSG: c_int = 74;
const ENOMEM: c_int = 12;
const ENAMETOOLONG: c_int = 36;
const EINPROGRESS: c_int = 115;
const EBUSY: c_int = 16;

const CRYPTO_ALG_TYPE_MASK: u32 = 0x0000000f;
const CRYPTO_ALG_TYPE_AEAD: u32 = 0x00000003;
const CRYPTO_TFM_REQ_MASK: u32 = 0x000fff00;
const CRYPTO_TFM_REQ_MAY_SLEEP: u32 = 0x00000200;
const CRYPTO_TFM_REQ_MAY_BACKLOG: u32 = 0x00000400;

const GCM_AES_IV_SIZE: c_uint = 12;
const GCM_RFC4106_IV_SIZE: c_uint = 8;
const GCM_RFC4543_IV_SIZE: c_uint = 8;
const GHASH_BLOCK_SIZE: c_uint = 16;
const CRYPTO_MAX_ALG_NAME: c_int = 128;

const GFP_KERNEL: c_uint = 0xcc0;
const __GFP_ZERO: c_uint = 0x100;

const SG_CHAIN: usize = 0x01;
const SG_END: usize = 0x02;

const PAGE_SIZE_U: c_uint = 4096;

#[allow(improper_ctypes)]
extern "C" {
    fn aead_register_instance(tmpl: *mut c_void, inst: *mut aead_instance) -> c_int;
    fn crypto_aead_decrypt(req: *mut aead_request) -> c_int;
    fn crypto_aead_encrypt(req: *mut aead_request) -> c_int;
    fn crypto_aead_setauthsize(tfm: *mut crypto_aead, authsize: c_uint) -> c_int;
    fn crypto_aead_setkey(tfm: *mut crypto_aead, key: *const u8, keylen: c_uint) -> c_int;
    fn crypto_attr_alg_name(tb: *mut c_void) -> *const core::ffi::c_char;
    fn crypto_check_attr_type(tb: *mut *mut c_void, type_: u32, mask: *mut u32) -> c_int;
    fn crypto_destroy_tfm(mem: *mut c_void, tfm: *mut c_void);
    fn crypto_drop_spawn(spawn: *mut crypto_spawn);
    fn crypto_grab_aead(spawn: *mut crypto_aead_spawn, inst: *mut crypto_instance, name: *const core::ffi::c_char, type_: u32, mask: u32) -> c_int;
    fn crypto_grab_skcipher(spawn: *mut crypto_skcipher_spawn, inst: *mut crypto_instance, name: *const core::ffi::c_char, type_: u32, mask: u32) -> c_int;
    fn __crypto_memneq(a: *const c_void, b: *const c_void, size: usize) -> c_int;
    fn crypto_register_templates(tmpls: *mut crypto_template, count: c_int) -> c_int;
    fn crypto_req_done(areq: *mut crypto_async_request, err: c_int);
    fn crypto_skcipher_decrypt(req: *mut skcipher_request) -> c_int;
    fn crypto_skcipher_encrypt(req: *mut skcipher_request) -> c_int;
    fn crypto_skcipher_setkey(tfm: *mut crypto_skcipher, key: *const u8, keylen: c_uint) -> c_int;
    fn crypto_spawn_tfm2(spawn: *mut crypto_spawn) -> *mut crypto_tfm;
    fn crypto_unregister_templates(tmpls: *mut crypto_template, count: c_int);
    fn ghash_final(ctx: *mut ghash_ctx, out: *mut u8);
    fn ghash_preparekey(key: *mut c_void, raw_key: *const u8);
    fn ghash_update(ctx: *mut ghash_ctx, data: *const u8, len: usize);
    fn __init_swait_queue_head(q: *mut c_void, name: *const core::ffi::c_char, key: *mut c_void);
    fn __kmalloc_noprof(size: usize, flags: c_uint) -> *mut c_void;
    fn kfree(p: *const c_void);
    fn kfree_sensitive(p: *const c_void);
    fn memcpy_from_sglist(buf: *mut c_void, sg: *mut bindings::scatterlist, start: c_uint, nbytes: c_uint);
    fn memcpy_sglist(dst: *mut bindings::scatterlist, src: *mut bindings::scatterlist, nbytes: c_uint);
    fn memcpy_to_sglist(sg: *mut bindings::scatterlist, start: c_uint, buf: *const c_void, nbytes: c_uint);
    fn scatterwalk_ffwd(dst: *mut bindings::scatterlist, src: *mut bindings::scatterlist, len: c_uint) -> *mut bindings::scatterlist;
    fn sg_init_one(sg: *mut bindings::scatterlist, buf: *const c_void, len: c_uint);
    fn sg_init_table(sg: *mut bindings::scatterlist, nents: c_uint);
    fn snprintf(buf: *mut core::ffi::c_char, size: usize, fmt: *const core::ffi::c_char, ...) -> c_int;
    fn strcmp(s1: *const core::ffi::c_char, s2: *const core::ffi::c_char) -> c_int;
    fn strncmp(s1: *const core::ffi::c_char, s2: *const core::ffi::c_char, n: usize) -> c_int;
    fn wait_for_completion(x: *mut bindings::completion);
    static vmemmap_base: usize;
    static page_offset_base: usize;
    static phys_base: usize;
}

/// static lock class key for the swait init — zero bss exactly as
/// upstream's static key (DEBUG_LOCK_ALLOC unset composition).
static mut SWAIT_KEY: [u8; 0] = [];

/// ghash_update_sg_and_pad zero-padding static — 16 zero bytes rodata.
static ZEROES: [u8; 16] = [0; 16];

// ---------------------------------------------------------------------------
// upstream inline compositions (object-verified).

#[inline]
fn is_err(ptr: *const c_void) -> bool {
    (ptr as usize) >= (-4095isize) as usize
}

#[inline]
fn ptr_err(ptr: *const c_void) -> c_int {
    ptr as usize as c_int
}

/// crypto_aead_tfm — &tfm->base at +8.
#[inline]
unsafe fn crypto_aead_tfm(tfm: *mut crypto_aead) -> *mut crypto_tfm {
    unsafe { &mut (*tfm).base }
}

/// __crypto_aead_cast — container_of(tfm, crypto_aead, base) — base @ 8.
#[inline]
unsafe fn __crypto_aead_cast(tfm: *mut crypto_tfm) -> *mut crypto_aead {
    (tfm as *mut u8).wrapping_sub(8) as *mut crypto_aead
}

/// crypto_aead_reqtfm — __crypto_aead_cast(req->base.tfm).
#[inline]
unsafe fn crypto_aead_reqtfm(req: *mut aead_request) -> *mut crypto_aead {
    unsafe { __crypto_aead_cast((*req).base.tfm) }
}

/// crypto_aead_ctx — crypto_tfm_ctx(&tfm->base) — aead + 0x28.
#[inline]
unsafe fn crypto_aead_ctx(tfm: *mut crypto_aead) -> *mut c_void {
    unsafe { (tfm as *mut u8).add(0x28) as *mut c_void }
}

/// crypto_aead_flags accessors — crt_flags at base+0 → aead+8.
#[inline]
unsafe fn crypto_aead_get_flags(tfm: *mut crypto_aead) -> u32 {
    unsafe { (*crypto_aead_tfm(tfm)).crt_flags }
}

#[inline]
unsafe fn crypto_aead_set_flags(tfm: *mut crypto_aead, flags: u32) {
    unsafe { (*crypto_aead_tfm(tfm)).crt_flags |= flags };
}

#[inline]
unsafe fn crypto_aead_clear_flags(tfm: *mut crypto_aead, flags: u32) {
    unsafe { (*crypto_aead_tfm(tfm)).crt_flags &= !flags };
}

/// crypto_aead_alignmask — crt_alg cra_alignmask @ 0x2c.
#[inline]
unsafe fn crypto_aead_alignmask(tfm: *mut crypto_aead) -> c_ulong {
    unsafe { (*(*crypto_aead_tfm(tfm)).__crt_alg).cra_alignmask as c_ulong }
}

#[inline]
unsafe fn crypto_aead_authsize(tfm: *mut crypto_aead) -> c_uint {
    unsafe { (*tfm).authsize }
}

#[inline]
unsafe fn crypto_aead_reqsize(tfm: *mut crypto_aead) -> c_uint {
    unsafe { (*tfm).reqsize }
}

#[inline]
unsafe fn crypto_aead_set_reqsize(aead: *mut crypto_aead, reqsize: c_uint) {
    unsafe { (*aead).reqsize = reqsize };
}

/// crypto_free_aead — destroy_tfm composition.
#[inline]
unsafe fn crypto_free_aead(tfm: *mut crypto_aead) {
    unsafe { crypto_destroy_tfm(tfm as *mut c_void, crypto_aead_tfm(tfm) as *mut c_void) };
}

/// aead_alg_instance — container_of chain: crt_alg → instance. crt_alg
/// points at inst+0x48 → inst = crt_alg - 0x48.
#[inline]
unsafe fn aead_alg_instance(aead: *mut crypto_aead) -> *mut aead_instance {
    let crt_alg = unsafe { (*crypto_aead_tfm(aead)).__crt_alg };
    (crt_alg as *mut u8).wrapping_sub(0x48) as *mut aead_instance
}

/// aead_crypto_instance — &inst->s.base @ inst+0x48.
#[inline]
unsafe fn aead_crypto_instance(inst: *mut aead_instance) -> *mut crypto_instance {
    (inst as *mut u8).wrapping_add(0x48) as *mut crypto_instance
}

/// crypto_instance_ctx — inst->__ctx at inst+0x1a0.
#[inline]
unsafe fn crypto_instance_ctx(inst: *mut crypto_instance) -> *mut c_void {
    unsafe { (inst as *mut u8).add(0x1a0) as *mut c_void }
}

/// aead_instance_ctx — crypto_instance_ctx of s.base — inst+0x1e8.
#[inline]
unsafe fn aead_instance_ctx(inst: *mut aead_instance) -> *mut c_void {
    unsafe { crypto_instance_ctx(aead_crypto_instance(inst)) }
}

/// aead_request_ctx — req->__ctx at req+0x50.
#[inline]
unsafe fn aead_request_ctx(req: *mut aead_request) -> *mut c_void {
    unsafe { (req as *mut u8).add(0x50) as *mut c_void }
}

/// aead_request_complete — indirect complete(data, err).
#[inline]
unsafe fn aead_request_complete(req: *mut aead_request, err: c_int) {
    let complete: unsafe extern "C" fn(*mut c_void, c_int) = unsafe {
        core::mem::transmute((*req).base.complete)
    };
    unsafe { complete((*req).base.data, err) };
}

#[inline]
unsafe fn aead_request_flags(req: *mut aead_request) -> u32 {
    unsafe { (*req).base.flags }
}

/// crypto_tfm_ctx_alignment — constant 8 (object-verified immediates).
#[inline]
fn crypto_tfm_ctx_alignment() -> c_ulong {
    8
}

/// crypto_spawn_skcipher — spawn_tfm2 chain.
#[inline]
unsafe fn crypto_spawn_skcipher(spawn: *mut crypto_skcipher_spawn) -> *mut crypto_skcipher {
    unsafe { crypto_spawn_tfm2(&mut (*spawn).base) as *mut crypto_skcipher }
}

/// crypto_spawn_aead — spawn_tfm2 chain.
#[inline]
unsafe fn crypto_spawn_aead(spawn: *mut crypto_aead_spawn) -> *mut crypto_aead {
    unsafe { crypto_spawn_tfm2(&mut (*spawn).base) as *mut crypto_aead }
}

/// crypto_drop_aead/crypto_drop_skcipher — drop_spawn on base.
#[inline]
unsafe fn crypto_drop_aead(spawn: *mut crypto_aead_spawn) {
    unsafe { crypto_drop_spawn(&mut (*spawn).base) };
}

#[inline]
unsafe fn crypto_drop_skcipher(spawn: *mut crypto_skcipher_spawn) {
    unsafe { crypto_drop_spawn(&mut (*spawn).base) };
}

/// crypto_spawn_aead_alg — container_of(spawn->base.alg, aead_alg, base)
/// — base @ 0x40.
#[inline]
unsafe fn crypto_spawn_aead_alg(spawn: *mut crypto_aead_spawn) -> *mut aead_alg {
    let alg = unsafe { (*spawn).base.alg };
    (alg as *mut u8).wrapping_sub(0x40) as *mut aead_alg
}

/// crypto_free_skcipher — destroy_tfm composition.
#[inline]
unsafe fn crypto_free_skcipher(tfm: *mut crypto_skcipher) {
    unsafe {
        let inner = (tfm as *mut u8).add(0x8);
        crypto_destroy_tfm(tfm as *mut c_void, inner as *mut c_void);
    }
}

/// crypto_skcipher flags accessors — crt_flags at base+0 → skcipher+8.
#[inline]
unsafe fn crypto_skcipher_get_flags(tfm: *mut crypto_skcipher) -> u32 {
    unsafe { *((tfm as *mut u8).add(0x8) as *mut u32) }
}

#[inline]
unsafe fn crypto_skcipher_clear_flags(tfm: *mut crypto_skcipher, flags: u32) {
    unsafe { *((tfm as *mut u8).add(0x8) as *mut u32) &= !flags };
}

#[inline]
unsafe fn crypto_skcipher_set_flags(tfm: *mut crypto_skcipher, flags: u32) {
    unsafe { *((tfm as *mut u8).add(0x8) as *mut u32) |= flags };
}

/// crypto_skcipher_reqsize — first word.
#[inline]
unsafe fn crypto_skcipher_reqsize(tfm: *mut crypto_skcipher) -> c_uint {
    unsafe { *(tfm as *mut c_uint) }
}

/// crypto_memneq — exact inline: __crypto_memneq normalized != 0 ? 1 : 0.
#[inline]
unsafe fn crypto_memneq(a: *const c_void, b: *const c_void, size: usize) -> c_int {
    if unsafe { __crypto_memneq(a, b, size) } != 0 { 1 } else { 0 }
}

/// crypto_xor constant-16 composition — two u64 lanes.
#[inline]
unsafe fn crypto_xor_16(dst: *mut u8, src: *const u8) {
    unsafe {
        let d0 = (dst as *mut u64).read();
        let s0 = (src as *const u64).read();
        (dst as *mut u64).write(d0 ^ s0);
        let d1 = (dst as *mut u64).add(1).read();
        let s1 = (src as *const u64).add(1).read();
        (dst as *mut u64).add(1).write(d1 ^ s1);
    }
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

// ---------------------------------------------------------------------------
// scatterlist inline machinery — object-verified compositions.

/// sg_page: page_link & ~3.
#[inline]
unsafe fn sg_page(sg: *mut bindings::scatterlist) -> *mut bindings::page {
    (unsafe { (*sg).page_link } & !0x3usize) as *mut bindings::page
}

/// sg_next — exact upstream inline.
#[inline]
unsafe fn sg_next(sg: *mut bindings::scatterlist) -> *mut bindings::scatterlist {
    if unsafe { (*sg).page_link } & SG_END != 0 {
        return core::ptr::null_mut();
    }
    let next = unsafe { sg.add(1) };
    if unsafe { (*next).page_link } & SG_CHAIN != 0 {
        return (unsafe { (*next).page_link } & !0x3usize) as *mut bindings::scatterlist;
    }
    next
}

/// sg_chain/__sg_chain — exact: offset/length cleared, page_link =
/// (sgl | SG_CHAIN) & ~SG_END at head[nents-1].
#[inline]
unsafe fn sg_chain(head: *mut bindings::scatterlist, nents: c_uint, sgl: *mut bindings::scatterlist) {
    unsafe {
        let tail = head.add(nents as usize).sub(1);
        (*tail).offset = 0;
        (*tail).length = 0;
        (*tail).page_link = ((sgl as usize) | SG_CHAIN) & !SG_END;
    }
}

/// page_address — x86 composition (object-verified):
/// phys = (page - vmemmap_base) << 6 byte arithmetic; virt = phys +
/// page_offset_base. struct page is 64 bytes.
#[inline]
unsafe fn page_address(page: *mut bindings::page) -> *mut c_void {
    let vmemmap = unsafe { vmemmap_base };
    let poff = unsafe { page_offset_base };
    let pfn_bytes = (page as usize).wrapping_sub(vmemmap);
    let phys = pfn_bytes << 6;
    (phys.wrapping_add(poff)) as *mut c_void
}

/// virt_to_page — x86 __phys_addr composition object-verified in
/// pristine sg_set_buf: buf >= __START_KERNEL_map → phys = buf - START +
/// phys_base, else phys = buf - page_offset_base; page = vmemmap_base +
/// pfn * 64.
#[inline]
unsafe fn virt_to_page(buf: *const c_void) -> *mut bindings::page {
    const START_KERNEL_MAP: usize = 0xffffffff80000000;
    let x = buf as usize;
    // buf - START_KERNEL_MAP mod 2^64 is x + 0x80000000.
    let (shifted, no_borrow) = x.overflowing_add(0x80000000usize);
    let adj = if no_borrow {
        unsafe { phys_base }
    } else {
        START_KERNEL_MAP.wrapping_sub(unsafe { page_offset_base })
    };
    let phys = shifted.wrapping_add(adj);
    let pfn = phys >> 12;
    (unsafe { vmemmap_base }.wrapping_add(pfn << 6)) as *mut bindings::page
}

/// sg_assign_page — exact: BUG_ON low bits (bare ud2 guard — no bug
/// table in this config), preserve chain/end bits.
#[inline]
unsafe fn sg_assign_page(sg: *mut bindings::scatterlist, page: *mut bindings::page) {
    unsafe {
        let page_link = (*sg).page_link & (SG_CHAIN | SG_END);
        if (page as usize) & (SG_CHAIN | SG_END) != 0 {
            core::arch::asm!("ud2", options(noreturn));
        }
        (*sg).page_link = page_link | (page as usize);
    }
}

/// sg_set_page — exact. VM_WARN_ON_ONCE zero-machinery in this config.
#[inline]
unsafe fn sg_set_page(sg: *mut bindings::scatterlist, page: *mut bindings::page, len: c_uint, offset: c_uint) {
    unsafe {
        sg_assign_page(sg, page);
        (*sg).offset = offset;
        (*sg).length = len;
    }
}

/// sg_set_buf — exact. CONFIG_DEBUG_SG unset: no virt_addr_valid BUG.
#[inline]
unsafe fn sg_set_buf(sg: *mut bindings::scatterlist, buf: *const c_void, buflen: c_uint) {
    unsafe {
        let page = virt_to_page(buf);
        sg_set_page(sg, page, buflen, (buf as usize as c_uint) & (PAGE_SIZE_U - 1));
    }
}

// ---------------------------------------------------------------------------
// scatterwalk inline machinery — batch-0225 compositions.

#[inline]
unsafe fn scatterwalk_start(walk: *mut scatter_walk, sg: *mut bindings::scatterlist) {
    unsafe {
        (*walk).sg = sg;
        (*walk).offset = (*sg).offset;
    }
}

/// scatterwalk_clamp — exact. HIGHMEM-off: limit = PAGE_SIZE.
#[inline]
unsafe fn scatterwalk_clamp(walk: *mut scatter_walk, nbytes: c_uint) -> c_uint {
    unsafe {
        if (*walk).offset >= (*(*walk).sg).offset.wrapping_add((*(*walk).sg).length) {
            scatterwalk_start(walk, sg_next((*walk).sg));
        }
        let len_this_sg = (*(*walk).sg)
            .offset
            .wrapping_add((*(*walk).sg).length)
            .wrapping_sub((*walk).offset);
        nbytes.min(len_this_sg).min(PAGE_SIZE_U)
    }
}

/// scatterwalk_map — exact. HIGHMEM-off: page_address + offset.
#[inline]
unsafe fn scatterwalk_map(walk: *mut scatter_walk) {
    unsafe {
        let base_page = sg_page((*walk).sg);
        let offset = (*walk).offset;
        (*walk).addr = (page_address(base_page) as *mut u8).add(offset as usize) as *mut c_void;
    }
}

#[inline]
unsafe fn scatterwalk_next(walk: *mut scatter_walk, total: c_uint) -> c_uint {
    let nbytes = unsafe { scatterwalk_clamp(walk, total) };
    unsafe { scatterwalk_map(walk) };
    nbytes
}

/// scatterwalk_done_src — exact. HIGHMEM-off: unmap zero-code.
#[inline]
unsafe fn scatterwalk_done_src(walk: *mut scatter_walk, nbytes: c_uint) {
    unsafe { (*walk).offset = (*walk).offset.wrapping_add(nbytes) };
}

// ---------------------------------------------------------------------------
// crypto_wait machinery — batch-0223 compositions.

/// crypto_init_wait: init_completion inline — done=0 + swait init extern
/// with exact "&x->wait" name composition.
#[inline]
unsafe fn crypto_init_wait(wait: *mut crypto_wait) {
    unsafe {
        (*wait).completion.done = 0;
        __init_swait_queue_head(
            &mut (*wait).completion.wait as *mut bindings::swait_queue_head as *mut c_void,
            b"&x->wait\0".as_ptr() as *const core::ffi::c_char,
            core::ptr::addr_of_mut!(SWAIT_KEY) as *mut c_void,
        );
    }
}

/// crypto_wait_req — exact switch composition.
#[inline]
unsafe fn crypto_wait_req(err: c_int, wait: *mut crypto_wait) -> c_int {
    let mut err = err;
    if err == -EINPROGRESS || err == -EBUSY {
        unsafe { wait_for_completion(&mut (*wait).completion) };
        // reinit_completion inline — done = 0 store.
        unsafe { (*wait).completion.done = 0 };
        err = unsafe { (*wait).err };
    }
    err
}

// ---------------------------------------------------------------------------
// skcipher_request inline machinery — banked offset compositions.

#[inline]
unsafe fn skcipher_request_set_tfm(req: *mut skcipher_request, tfm: *mut crypto_skcipher) {
    unsafe { (*req).base.tfm = &mut (*(tfm as *mut crypto_skcipher)).base as *mut crypto_tfm };
}

#[inline]
unsafe fn skcipher_request_set_callback(req: *mut skcipher_request, flags: u32, complete: *mut c_void, data: *mut c_void) {
    unsafe {
        (*req).base.complete = Some(core::mem::transmute(complete));
        (*req).base.data = data;
        (*req).base.flags = flags;
    }
}

#[inline]
unsafe fn skcipher_request_set_crypt(req: *mut skcipher_request, src: *mut bindings::scatterlist, dst: *mut bindings::scatterlist, cryptlen: c_uint, iv: *mut u8) {
    unsafe {
        (*req).src = src;
        (*req).dst = dst;
        (*req).cryptlen = cryptlen;
        (*req).iv = iv;
    }
}

// ---------------------------------------------------------------------------
// gcm.h inline checkers — exact upstream switch compositions.

/// crypto_gcm_check_authsize — exact: 4,8,12..16 valid.
#[inline]
fn crypto_gcm_check_authsize(authsize: c_uint) -> c_int {
    match authsize {
        4 | 8 | 12 | 13 | 14 | 15 | 16 => 0,
        _ => -EINVAL,
    }
}

/// crypto_rfc4106_check_authsize — exact: 8,12,16 valid.
#[inline]
fn crypto_rfc4106_check_authsize(authsize: c_uint) -> c_int {
    match authsize {
        8 | 12 | 16 => 0,
        _ => -EINVAL,
    }
}

/// crypto_ipsec_check_assoclen — exact: 16,20 valid.
#[inline]
fn crypto_ipsec_check_assoclen(assoclen: c_uint) -> c_int {
    match assoclen {
        16 | 20 => 0,
        _ => -EINVAL,
    }
}

// ---------------------------------------------------------------------------
// gcm function bodies — exact upstream transcriptions.

/// crypto_gcm_reqctx — exact: PTR_ALIGN of req->__ctx by alignmask+1.
#[inline]
unsafe fn crypto_gcm_reqctx(req: *mut aead_request) -> *mut crypto_gcm_req_priv_ctx {
    let align = unsafe { crypto_aead_alignmask(crypto_aead_reqtfm(req)) };
    let ctx = unsafe { aead_request_ctx(req) } as usize;
    let aligned = ctx.wrapping_add(align as usize) & !(align as usize);
    aligned as *mut crypto_gcm_req_priv_ctx
}

/// crypto_gcm_setkey — exact upstream transcription.
unsafe extern "C" fn crypto_gcm_setkey(aead: *mut crypto_aead, key: *const u8, keylen: c_uint) -> c_int {
    let ctx = unsafe { crypto_aead_ctx(aead) };
    let ctr = unsafe { *(ctx as *mut *mut crypto_skcipher) };

    unsafe { crypto_skcipher_clear_flags(ctr, CRYPTO_TFM_REQ_MASK) };
    let f = unsafe { crypto_aead_get_flags(aead) } & CRYPTO_TFM_REQ_MASK;
    unsafe { crypto_skcipher_set_flags(ctr, f) };
    let err = unsafe { crypto_skcipher_setkey(ctr, key, keylen) };
    if err != 0 {
        return err;
    }

    let size = (core::mem::size_of::<gcm_setkey_data>())
        .wrapping_add(unsafe { crypto_skcipher_reqsize(ctr) } as usize);
    let data = unsafe { __kmalloc_noprof(size, GFP_KERNEL | __GFP_ZERO) } as *mut gcm_setkey_data;
    if data.is_null() {
        return -ENOMEM;
    }

    unsafe { crypto_init_wait(&mut (*data).wait) };
    unsafe { sg_init_one((*data).sg.as_mut_ptr(), (*data).h.as_ptr() as *const c_void, 16) };
    unsafe { skcipher_request_set_tfm(&mut (*data).req, ctr) };
    unsafe {
        skcipher_request_set_callback(
            &mut (*data).req,
            CRYPTO_TFM_REQ_MAY_SLEEP | CRYPTO_TFM_REQ_MAY_BACKLOG,
            crypto_req_done as *mut c_void,
            &mut (*data).wait as *mut crypto_wait as *mut c_void,
        )
    };
    unsafe {
        skcipher_request_set_crypt(
            &mut (*data).req,
            (*data).sg.as_mut_ptr(),
            (*data).sg.as_mut_ptr(),
            16,
            (*data).iv.as_mut_ptr(),
        )
    };

    let enc = unsafe { crypto_skcipher_encrypt(&mut (*data).req) };
    let err = unsafe { crypto_wait_req(enc, &mut (*data).wait) };

    if err == 0 {
        // ghash_preparekey(&ctx->ghash, data->h) — ghash at ctx+8.
        unsafe { ghash_preparekey((ctx as *mut u8).add(8) as *mut c_void, (*data).h.as_ptr()) };
    }
    // out: — shared kfree_sensitive exit path exactly as upstream.
    unsafe { kfree_sensitive(data as *const c_void) };
    err
}

/// crypto_gcm_setauthsize — exact.
unsafe extern "C" fn crypto_gcm_setauthsize(_tfm: *mut crypto_aead, authsize: c_uint) -> c_int {
    crypto_gcm_check_authsize(authsize)
}

/// crypto_gcm_init_common — exact upstream transcription.
unsafe extern "C" fn crypto_gcm_init_common(req: *mut aead_request) {
    let pctx = unsafe { crypto_gcm_reqctx(req) };
    let counter: u32 = 1u32.to_be();

    unsafe {
        core::ptr::write_bytes((*pctx).auth_tag.as_mut_ptr(), 0, 16);
        core::ptr::copy_nonoverlapping((*req).iv, (*pctx).iv.as_mut_ptr(), GCM_AES_IV_SIZE as usize);
        core::ptr::copy_nonoverlapping(
            &counter as *const u32 as *const u8,
            (*pctx).iv.as_mut_ptr().add(GCM_AES_IV_SIZE as usize),
            4,
        );
    }

    let src = unsafe { (*pctx).src.as_mut_ptr() };
    unsafe { sg_init_table(src, 3) };
    unsafe { sg_set_buf(src, (*pctx).auth_tag.as_ptr() as *const c_void, 16) };
    let src1 = unsafe { src.add(1) };
    let sg = unsafe { scatterwalk_ffwd(src1, (*req).src, (*req).assoclen) };
    if sg != src1 {
        unsafe { sg_chain(src, 2, sg) };
    }

    if unsafe { (*req).src } != unsafe { (*req).dst } {
        let dst = unsafe { (*pctx).dst.as_mut_ptr() };
        unsafe { sg_init_table(dst, 3) };
        unsafe { sg_set_buf(dst, (*pctx).auth_tag.as_ptr() as *const c_void, 16) };
        let dst1 = unsafe { dst.add(1) };
        let sg = unsafe { scatterwalk_ffwd(dst1, (*req).dst, (*req).assoclen) };
        if sg != dst1 {
            unsafe { sg_chain(dst, 2, sg) };
        }
    }
}

/// crypto_gcm_init_crypt — exact upstream transcription.
unsafe extern "C" fn crypto_gcm_init_crypt(req: *mut aead_request, cryptlen: c_uint) {
    let aead = unsafe { crypto_aead_reqtfm(req) };
    let ctx = unsafe { crypto_aead_ctx(aead) };
    let pctx = unsafe { crypto_gcm_reqctx(req) };
    let skreq = unsafe { &mut (*pctx).skreq as *mut skcipher_request };

    let dst = if unsafe { (*req).src } == unsafe { (*req).dst } {
        unsafe { (*pctx).src.as_mut_ptr() }
    } else {
        unsafe { (*pctx).dst.as_mut_ptr() }
    };

    let ctr = unsafe { *(ctx as *mut *mut crypto_skcipher) };
    unsafe { skcipher_request_set_tfm(skreq, ctr) };
    unsafe {
        skcipher_request_set_crypt(
            skreq,
            (*pctx).src.as_mut_ptr(),
            dst,
            cryptlen.wrapping_add(16),
            (*pctx).iv.as_mut_ptr(),
        )
    };
}

/// ghash_update_sg_and_pad — exact upstream transcription.
unsafe fn ghash_update_sg_and_pad(ghash: *mut ghash_ctx, sg: *mut bindings::scatterlist, len: c_uint) {
    if len != 0 {
        let pad_len = len.wrapping_neg() % GHASH_BLOCK_SIZE;
        let mut walk: scatter_walk = scatter_walk {
            addr: core::ptr::null_mut(),
            sg: core::ptr::null_mut(),
            offset: 0,
        };
        let mut len = len;

        unsafe { scatterwalk_start(&mut walk, sg) };
        loop {
            let n = unsafe { scatterwalk_next(&mut walk, len) };
            unsafe { ghash_update(ghash, walk.addr as *const u8, n as usize) };
            unsafe { scatterwalk_done_src(&mut walk, n) };
            len = len.wrapping_sub(n);
            if len == 0 {
                break;
            }
        }

        if pad_len != 0 {
            unsafe { ghash_update(ghash, ZEROES.as_ptr(), pad_len as usize) };
        }
    }
}

/// gcm_hash — exact upstream transcription.
unsafe fn gcm_hash(req: *mut aead_request, ctext: *mut bindings::scatterlist, datalen: c_uint, out: *mut u8) {
    let ctx = unsafe { crypto_aead_ctx(crypto_aead_reqtfm(req)) };
    let lengths: [u64; 2] = [
        (unsafe { (*req).assoclen } as u64).wrapping_mul(8).to_be(),
        (datalen as u64).wrapping_mul(8).to_be(),
    ];
    // ghash_init(&ghash, &ctx->ghash) — designated-init composition:
    // key stored, acc/partial zeroed. ghash key at ctx+8.
    let mut ghash: ghash_ctx = ghash_ctx {
        key: unsafe { (ctx as *mut u8).add(8) } as *const c_void,
        acc: [0; 16],
        partial: 0,
    };

    unsafe { ghash_update_sg_and_pad(&mut ghash, (*req).src, (*req).assoclen) };
    unsafe { ghash_update_sg_and_pad(&mut ghash, ctext, datalen) };
    unsafe { ghash_update(&mut ghash, lengths.as_ptr() as *const u8, 16) };
    unsafe { ghash_final(&mut ghash, out) };
}

/// gcm_add_auth_tag — exact upstream transcription.
unsafe fn gcm_add_auth_tag(req: *mut aead_request) -> c_int {
    let aead = unsafe { crypto_aead_reqtfm(req) };
    let pctx = unsafe { crypto_gcm_reqctx(req) };

    let base_sg = if unsafe { (*req).src } == unsafe { (*req).dst } {
        unsafe { (*pctx).src.as_mut_ptr() }
    } else {
        unsafe { (*pctx).dst.as_mut_ptr() }
    };
    let ctext = unsafe { sg_next(base_sg) };
    unsafe { gcm_hash(req, ctext, (*req).cryptlen, (*pctx).iauth_tag.as_mut_ptr()) };
    unsafe {
        crypto_xor_16(
            (*pctx).auth_tag.as_mut_ptr(),
            (*pctx).iauth_tag.as_ptr(),
        )
    };
    unsafe {
        memcpy_to_sglist(
            (*req).dst,
            (*req).assoclen.wrapping_add((*req).cryptlen),
            (*pctx).auth_tag.as_ptr() as *const c_void,
            crypto_aead_authsize(aead),
        )
    };
    0
}

/// gcm_encrypt_done — exact upstream completion.
unsafe extern "C" fn gcm_encrypt_done(data: *mut c_void, err: c_int) {
    let req = data as *mut aead_request;
    let mut err = err;
    if err == 0 {
        err = unsafe { gcm_add_auth_tag(req) };
    }
    unsafe { aead_request_complete(req, err) };
}

/// crypto_gcm_encrypt — exact.
unsafe extern "C" fn crypto_gcm_encrypt(req: *mut aead_request) -> c_int {
    let pctx = unsafe { crypto_gcm_reqctx(req) };
    let skreq = unsafe { &mut (*pctx).skreq as *mut skcipher_request };
    let flags = unsafe { aead_request_flags(req) };

    unsafe { crypto_gcm_init_common(req) };
    let cryptlen = unsafe { (*req).cryptlen };
    unsafe { crypto_gcm_init_crypt(req, cryptlen) };
    unsafe { skcipher_request_set_callback(skreq, flags, gcm_encrypt_done as *mut c_void, req as *mut c_void) };

    let err = unsafe { crypto_skcipher_encrypt(skreq) };
    if err != 0 {
        err
    } else {
        unsafe { gcm_add_auth_tag(req) }
    }
}

/// crypto_gcm_verify — exact upstream transcription.
unsafe extern "C" fn crypto_gcm_verify(req: *mut aead_request) -> c_int {
    let pctx = unsafe { crypto_gcm_reqctx(req) };
    let aead = unsafe { crypto_aead_reqtfm(req) };
    let auth_tag = unsafe { (*pctx).auth_tag.as_mut_ptr() };
    let iauth_tag = unsafe { (*pctx).iauth_tag.as_mut_ptr() };
    let authsize = unsafe { crypto_aead_authsize(aead) };
    let cryptlen = unsafe { (*req).cryptlen }.wrapping_sub(authsize);

    unsafe { crypto_xor_16(auth_tag, iauth_tag) };
    unsafe {
        scatterwalk_map_and_copy(
            iauth_tag as *mut c_void,
            (*req).src,
            (*req).assoclen.wrapping_add(cryptlen),
            authsize,
            0,
        )
    };
    if unsafe { crypto_memneq(iauth_tag as *const c_void, auth_tag as *const c_void, authsize as usize) } != 0 {
        -EBADMSG
    } else {
        0
    }
}

/// gcm_decrypt_done — exact upstream completion.
unsafe extern "C" fn gcm_decrypt_done(data: *mut c_void, err: c_int) {
    let req = data as *mut aead_request;
    let mut err = err;
    if err == 0 {
        err = unsafe { crypto_gcm_verify(req) };
    }
    unsafe { aead_request_complete(req, err) };
}

/// crypto_gcm_decrypt — exact.
unsafe extern "C" fn crypto_gcm_decrypt(req: *mut aead_request) -> c_int {
    let aead = unsafe { crypto_aead_reqtfm(req) };
    let pctx = unsafe { crypto_gcm_reqctx(req) };
    let skreq = unsafe { &mut (*pctx).skreq as *mut skcipher_request };
    let datalen = unsafe { (*req).cryptlen }.wrapping_sub(unsafe { crypto_aead_authsize(aead) });

    unsafe { crypto_gcm_init_common(req) };

    let ctext = unsafe { sg_next((*pctx).src.as_mut_ptr()) };
    unsafe { gcm_hash(req, ctext, datalen, (*pctx).iauth_tag.as_mut_ptr()) };

    unsafe { crypto_gcm_init_crypt(req, datalen) };
    let flags = unsafe { aead_request_flags(req) };
    unsafe { skcipher_request_set_callback(skreq, flags, gcm_decrypt_done as *mut c_void, req as *mut c_void) };

    let err = unsafe { crypto_skcipher_decrypt(skreq) };
    if err != 0 {
        err
    } else {
        unsafe { crypto_gcm_verify(req) }
    }
}

/// crypto_gcm_init_tfm — exact. spawn at inst+0x1e8 (crt_alg+0x1a0
/// algebra); reqsize = align + 0x140 + child reqsize.
unsafe extern "C" fn crypto_gcm_init_tfm(tfm: *mut crypto_aead) -> c_int {
    let inst = unsafe { aead_alg_instance(tfm) };
    let ictx = unsafe { aead_instance_ctx(inst) } as *mut crypto_skcipher_spawn;
    let ctx = unsafe { crypto_aead_ctx(tfm) };

    let ctr = unsafe { crypto_spawn_skcipher(ictx) };
    if is_err(ctr as *const c_void) {
        return ptr_err(ctr as *const c_void);
    }

    unsafe { *(ctx as *mut *mut crypto_skcipher) = ctr };

    let mut align = unsafe { crypto_aead_alignmask(tfm) };
    align &= !(crypto_tfm_ctx_alignment() - 1);
    unsafe {
        crypto_aead_set_reqsize(
            tfm,
            (align as c_uint)
                .wrapping_add(core::mem::size_of::<crypto_gcm_req_priv_ctx>() as c_uint)
                .wrapping_add(crypto_skcipher_reqsize(ctr)),
        )
    };
    0
}

/// crypto_gcm_exit_tfm — exact.
unsafe extern "C" fn crypto_gcm_exit_tfm(tfm: *mut crypto_aead) {
    let ctx = unsafe { crypto_aead_ctx(tfm) };
    let ctr = unsafe { *(ctx as *mut *mut crypto_skcipher) };
    unsafe { crypto_free_skcipher(ctr) };
}

/// crypto_gcm_free — exact: drop spawn at inst+0x1e8 then kfree.
unsafe extern "C" fn crypto_gcm_free(inst: *mut aead_instance) {
    let ctx = unsafe { aead_instance_ctx(inst) } as *mut crypto_skcipher_spawn;
    unsafe { crypto_drop_skcipher(ctx) };
    unsafe { kfree(inst as *const c_void) };
}

static GCM_FMT: &[u8] = b"gcm(%s\0";
static GCM_BASE_FMT: &[u8] = b"gcm_base(%s,ghash-lib)\0";
static CTR_PREFIX: &[u8] = b"ctr(\0";
static CTR_FMT: &[u8] = b"ctr(%s)\0";
static GHASH_NAME: &[u8] = b"ghash\0";
static GHASH_LIB_NAME: &[u8] = b"ghash-lib\0";
static RFC4106_FMT: &[u8] = b"rfc4106(%s)\0";
static RFC4543_FMT: &[u8] = b"rfc4543(%s)\0";

/// crypto_gcm_create_common — exact upstream transcription including the
/// shared err_free_inst composition.
unsafe extern "C" fn crypto_gcm_create_common(
    tmpl: *mut crypto_template,
    tb: *mut *mut c_void,
    ctr_name: *const core::ffi::c_char,
) -> c_int {
    let mut mask: u32 = 0;
    let err = unsafe { crypto_check_attr_type(tb, CRYPTO_ALG_TYPE_AEAD, &mut mask) };
    if err != 0 {
        return err;
    }

    let inst = unsafe {
        __kmalloc_noprof(
            core::mem::size_of::<aead_instance>() + core::mem::size_of::<crypto_skcipher_spawn>(),
            GFP_KERNEL | __GFP_ZERO,
        )
    } as *mut aead_instance;
    if inst.is_null() {
        return -ENOMEM;
    }
    let ctx = unsafe { aead_instance_ctx(inst) } as *mut crypto_skcipher_spawn;

    let mut err = unsafe {
        crypto_grab_skcipher(ctx, aead_crypto_instance(inst), ctr_name, 0, mask)
    };
    if err == 0 {
        // crypto_spawn_skcipher_alg_common — spawn->base.alg read; the
        // common/base algebra resolves through the crypto_alg pointer
        // directly (ivsize@-0x10 chunksize@-0xc relative object-verified).
        let alg = unsafe { (*ctx).base.alg };
        let base = alg;

        // The skcipher algorithm must be CTR mode, using 16-byte blocks.
        err = -EINVAL;
        let valid = unsafe {
            strncmp(
                (*base).cra_name.as_ptr(),
                CTR_PREFIX.as_ptr() as *const core::ffi::c_char,
                4,
            ) == 0
                && *((base as *mut u8).wrapping_sub(0x10) as *const c_uint) == 16
                && (*base).cra_blocksize == 1
        };
        if valid {
            err = -ENAMETOOLONG;
            let inst_alg = unsafe { (inst as *mut u8).add(8) } as *mut aead_alg;
            let inst_base = unsafe { &mut (*inst_alg).base as *mut crypto_alg };

            let r = unsafe {
                snprintf(
                    (*inst_base).cra_name.as_mut_ptr(),
                    CRYPTO_MAX_ALG_NAME as usize,
                    GCM_FMT.as_ptr() as *const core::ffi::c_char,
                    (*base).cra_name.as_ptr().add(4),
                )
            };
            if r < CRYPTO_MAX_ALG_NAME {
                let r = unsafe {
                    snprintf(
                        (*inst_base).cra_driver_name.as_mut_ptr(),
                        CRYPTO_MAX_ALG_NAME as usize,
                        GCM_BASE_FMT.as_ptr() as *const core::ffi::c_char,
                        (*base).cra_driver_name.as_ptr(),
                    )
                };
                if r < CRYPTO_MAX_ALG_NAME {
                    unsafe {
                        (*inst_base).cra_priority = (*base).cra_priority;
                        (*inst_base).cra_blocksize = 1;
                        (*inst_base).cra_alignmask = (*base).cra_alignmask;
                        // sizeof(crypto_gcm_ctx) = 0x18 — ctr ptr + ghash key.
                        (*inst_base).cra_ctxsize = 0x18;
                        (*inst_alg).ivsize = GCM_AES_IV_SIZE;
                        (*inst_alg).chunksize =
                            *((base as *mut u8).wrapping_sub(0xc) as *const c_uint);
                        (*inst_alg).maxauthsize = 16;
                        (*inst_alg).init = Some(crypto_gcm_init_tfm);
                        (*inst_alg).exit = Some(crypto_gcm_exit_tfm);
                        (*inst_alg).setkey = Some(crypto_gcm_setkey);
                        (*inst_alg).setauthsize = Some(crypto_gcm_setauthsize);
                        (*inst_alg).encrypt = Some(crypto_gcm_encrypt);
                        (*inst_alg).decrypt = Some(crypto_gcm_decrypt);
                        (*inst).free = Some(crypto_gcm_free);
                    }

                    err = unsafe { aead_register_instance(tmpl as *mut c_void, inst) };
                }
            }
        }
    }
    if err != 0 {
        unsafe { crypto_gcm_free(inst) };
    }
    err
}

/// crypto_gcm_create — exact.
unsafe extern "C" fn crypto_gcm_create(
    tmpl: *mut crypto_template,
    tb: *mut *mut c_void,
) -> c_int {
    let cipher_name = unsafe { crypto_attr_alg_name(*tb.add(1)) };
    if is_err(cipher_name as *const c_void) {
        return ptr_err(cipher_name as *const c_void);
    }

    let mut ctr_name: core::mem::MaybeUninit<[core::ffi::c_char; 128]> = core::mem::MaybeUninit::uninit();
    let r = unsafe {
        snprintf(
            ctr_name.as_mut_ptr() as *mut core::ffi::c_char,
            CRYPTO_MAX_ALG_NAME as usize,
            CTR_FMT.as_ptr() as *const core::ffi::c_char,
            cipher_name,
        )
    };
    if r >= CRYPTO_MAX_ALG_NAME {
        return -ENAMETOOLONG;
    }

    unsafe { crypto_gcm_create_common(tmpl, tb, ctr_name.as_mut_ptr() as *const core::ffi::c_char) }
}

/// crypto_gcm_base_create — exact.
unsafe extern "C" fn crypto_gcm_base_create(
    tmpl: *mut crypto_template,
    tb: *mut *mut c_void,
) -> c_int {
    let ctr_name = unsafe { crypto_attr_alg_name(*tb.add(1)) };
    if is_err(ctr_name as *const c_void) {
        return ptr_err(ctr_name as *const c_void);
    }

    let ghash_name = unsafe { crypto_attr_alg_name(*tb.add(2)) };
    if is_err(ghash_name as *const c_void) {
        return ptr_err(ghash_name as *const c_void);
    }

    /*
     * Originally this parameter allowed requesting a specific
     * implementation of GHASH.  This is no longer supported.  Now the best
     * implementation of GHASH is just always used.
     */
    if unsafe { strcmp(ghash_name, GHASH_NAME.as_ptr() as *const core::ffi::c_char) } != 0
        && unsafe { strcmp(ghash_name, GHASH_LIB_NAME.as_ptr() as *const core::ffi::c_char) } != 0
    {
        return -EINVAL;
    }

    unsafe { crypto_gcm_create_common(tmpl, tb, ctr_name) }
}

// ---------------------------------------------------------------------------
// rfc4106 — exact upstream transcriptions.

unsafe extern "C" fn crypto_rfc4106_setkey(parent: *mut crypto_aead, key: *const u8, keylen: c_uint) -> c_int {
    let ctx = unsafe { crypto_aead_ctx(parent) };
    let child = unsafe { *(ctx as *mut *mut crypto_aead) };

    if keylen < 4 {
        return -EINVAL;
    }

    let keylen = keylen.wrapping_sub(4);
    // nonce at ctx+8.
    unsafe {
        core::ptr::copy_nonoverlapping(
            key.add(keylen as usize),
            (ctx as *mut u8).add(8),
            4,
        )
    };

    unsafe { crypto_aead_clear_flags(child, CRYPTO_TFM_REQ_MASK) };
    let f = unsafe { crypto_aead_get_flags(parent) } & CRYPTO_TFM_REQ_MASK;
    unsafe { crypto_aead_set_flags(child, f) };
    unsafe { crypto_aead_setkey(child, key, keylen) }
}

unsafe extern "C" fn crypto_rfc4106_setauthsize(parent: *mut crypto_aead, authsize: c_uint) -> c_int {
    let ctx = unsafe { crypto_aead_ctx(parent) };

    let err = crypto_rfc4106_check_authsize(authsize);
    if err != 0 {
        return err;
    }

    let child = unsafe { *(ctx as *mut *mut crypto_aead) };
    unsafe { crypto_aead_setauthsize(child, authsize) }
}

/// crypto_rfc4106_crypt — exact upstream transcription.
unsafe fn crypto_rfc4106_crypt(req: *mut aead_request) -> *mut aead_request {
    let rctx = unsafe { aead_request_ctx(req) } as *mut crypto_rfc4106_req_ctx;
    let aead = unsafe { crypto_aead_reqtfm(req) };
    let ctx = unsafe { crypto_aead_ctx(aead) };
    let subreq = unsafe { &mut (*rctx).subreq as *mut aead_request };
    let child = unsafe { *(ctx as *mut *mut crypto_aead) };

    // iv = PTR_ALIGN((u8*)(subreq + 1) + reqsize(child), alignmask(child)+1).
    let child_reqsize = unsafe { crypto_aead_reqsize(child) };
    let child_alignmask = unsafe { crypto_aead_alignmask(child) };
    let base = (subreq as usize)
        .wrapping_add(core::mem::size_of::<aead_request>())
        .wrapping_add(child_reqsize as usize);
    let iv = base.wrapping_add(child_alignmask as usize) & !(child_alignmask as usize);
    let iv = iv as *mut u8;

    let adcopy = unsafe { (*req).assoclen }.wrapping_sub(8);
    unsafe {
        scatterwalk_map_and_copy(
            iv.add(GCM_AES_IV_SIZE as usize) as *mut c_void,
            (*req).src,
            0,
            adcopy,
            0,
        )
    };

    unsafe {
        // memcpy(iv, ctx->nonce, 4) — nonce at ctx+8.
        core::ptr::copy_nonoverlapping((ctx as *mut u8).add(8), iv, 4);
        core::ptr::copy_nonoverlapping((*req).iv, iv.add(4), 8);
    }

    let src = unsafe { (*rctx).src.as_mut_ptr() };
    unsafe { sg_init_table(src, 3) };
    unsafe { sg_set_buf(src, iv.add(GCM_AES_IV_SIZE as usize) as *const c_void, adcopy) };
    let src1 = unsafe { src.add(1) };
    let sg = unsafe { scatterwalk_ffwd(src1, (*req).src, (*req).assoclen) };
    if sg != src1 {
        unsafe { sg_chain(src, 2, sg) };
    }

    if unsafe { (*req).src } != unsafe { (*req).dst } {
        let dst = unsafe { (*rctx).dst.as_mut_ptr() };
        unsafe { sg_init_table(dst, 3) };
        unsafe { sg_set_buf(dst, iv.add(GCM_AES_IV_SIZE as usize) as *const c_void, adcopy) };
        let dst1 = unsafe { dst.add(1) };
        let sg = unsafe { scatterwalk_ffwd(dst1, (*req).dst, (*req).assoclen) };
        if sg != dst1 {
            unsafe { sg_chain(dst, 2, sg) };
        }
    }

    unsafe {
        (*subreq).base.tfm = crypto_aead_tfm(child);
        (*subreq).base.complete = (*req).base.complete;
        (*subreq).base.data = (*req).base.data;
        (*subreq).base.flags = (*req).base.flags;
        (*subreq).src = src;
        (*subreq).dst = if (*req).src == (*req).dst {
            src
        } else {
            (*rctx).dst.as_mut_ptr()
        };
        (*subreq).cryptlen = (*req).cryptlen;
        (*subreq).iv = iv;
        (*subreq).assoclen = (*req).assoclen.wrapping_sub(8);
    }

    subreq
}

unsafe extern "C" fn crypto_rfc4106_encrypt(req: *mut aead_request) -> c_int {
    let err = crypto_ipsec_check_assoclen(unsafe { (*req).assoclen });
    if err != 0 {
        return err;
    }

    let req = unsafe { crypto_rfc4106_crypt(req) };

    unsafe { crypto_aead_encrypt(req) }
}

unsafe extern "C" fn crypto_rfc4106_decrypt(req: *mut aead_request) -> c_int {
    let err = crypto_ipsec_check_assoclen(unsafe { (*req).assoclen });
    if err != 0 {
        return err;
    }

    let req = unsafe { crypto_rfc4106_crypt(req) };

    unsafe { crypto_aead_decrypt(req) }
}

/// crypto_rfc4106_init_tfm — exact. reqsize = 0x110 +
/// ALIGN(child reqsize, 8) + align + 24 (object-verified lea 0x128
/// composition).
unsafe extern "C" fn crypto_rfc4106_init_tfm(tfm: *mut crypto_aead) -> c_int {
    let inst = unsafe { aead_alg_instance(tfm) };
    let spawn = unsafe { aead_instance_ctx(inst) } as *mut crypto_aead_spawn;
    let ctx = unsafe { crypto_aead_ctx(tfm) };

    let aead = unsafe { crypto_spawn_aead(spawn) };
    if is_err(aead as *const c_void) {
        return ptr_err(aead as *const c_void);
    }

    unsafe { *(ctx as *mut *mut crypto_aead) = aead };

    let mut align = unsafe { crypto_aead_alignmask(aead) };
    align &= !(crypto_tfm_ctx_alignment() - 1);
    let child_reqsize = unsafe { crypto_aead_reqsize(aead) };
    let aligned_reqsize = (child_reqsize as c_ulong)
        .wrapping_add(crypto_tfm_ctx_alignment() - 1)
        & !(crypto_tfm_ctx_alignment() - 1);
    unsafe {
        crypto_aead_set_reqsize(
            tfm,
            (core::mem::size_of::<crypto_rfc4106_req_ctx>() as c_ulong)
                .wrapping_add(aligned_reqsize)
                .wrapping_add(align)
                .wrapping_add(24) as c_uint,
        )
    };

    0
}

unsafe extern "C" fn crypto_rfc4106_exit_tfm(tfm: *mut crypto_aead) {
    let ctx = unsafe { crypto_aead_ctx(tfm) };
    let child = unsafe { *(ctx as *mut *mut crypto_aead) };
    unsafe { crypto_free_aead(child) };
}

unsafe extern "C" fn crypto_rfc4106_free(inst: *mut aead_instance) {
    let spawn = unsafe { aead_instance_ctx(inst) } as *mut crypto_aead_spawn;
    unsafe { crypto_drop_aead(spawn) };
    unsafe { kfree(inst as *const c_void) };
}

/// crypto_rfc4106_create — exact upstream transcription.
unsafe extern "C" fn crypto_rfc4106_create(
    tmpl: *mut crypto_template,
    tb: *mut *mut c_void,
) -> c_int {
    let mut mask: u32 = 0;
    let err = unsafe { crypto_check_attr_type(tb, CRYPTO_ALG_TYPE_AEAD, &mut mask) };
    if err != 0 {
        return err;
    }

    let inst = unsafe {
        __kmalloc_noprof(
            core::mem::size_of::<aead_instance>() + core::mem::size_of::<crypto_aead_spawn>(),
            GFP_KERNEL | __GFP_ZERO,
        )
    } as *mut aead_instance;
    if inst.is_null() {
        return -ENOMEM;
    }

    let spawn = unsafe { aead_instance_ctx(inst) } as *mut crypto_aead_spawn;
    let name = unsafe { crypto_attr_alg_name(*tb.add(1)) };
    let mut err = unsafe {
        crypto_grab_aead(spawn, aead_crypto_instance(inst), name, 0, mask)
    };
    if err == 0 {
        let alg = unsafe { crypto_spawn_aead_alg(spawn) };

        err = -EINVAL;
        // crypto_aead_alg_ivsize(alg) — aead_alg ivsize @ 0x30.
        let valid = unsafe { (*alg).ivsize } == GCM_AES_IV_SIZE
            && unsafe { (*alg).base.cra_blocksize } == 1;
        if valid {
            err = -ENAMETOOLONG;
            let inst_alg = unsafe { (inst as *mut u8).add(8) } as *mut aead_alg;
            let inst_base = unsafe { &mut (*inst_alg).base as *mut crypto_alg };

            // upstream `snprintf() >= MAX || snprintf() >= MAX` — the
            // short-circuit composition: driver snprintf only runs when
            // the name snprintf fits.
            let r1 = unsafe {
                snprintf(
                    (*inst_base).cra_name.as_mut_ptr(),
                    CRYPTO_MAX_ALG_NAME as usize,
                    RFC4106_FMT.as_ptr() as *const core::ffi::c_char,
                    (*alg).base.cra_name.as_ptr(),
                )
            };
            if r1 < CRYPTO_MAX_ALG_NAME {
                let r2 = unsafe {
                    snprintf(
                        (*inst_base).cra_driver_name.as_mut_ptr(),
                        CRYPTO_MAX_ALG_NAME as usize,
                        RFC4106_FMT.as_ptr() as *const core::ffi::c_char,
                        (*alg).base.cra_driver_name.as_ptr(),
                    )
                };
                if r2 < CRYPTO_MAX_ALG_NAME {
                    unsafe {
                        (*inst_base).cra_priority = (*alg).base.cra_priority;
                        (*inst_base).cra_blocksize = 1;
                        (*inst_base).cra_alignmask = (*alg).base.cra_alignmask;
                        // sizeof(crypto_rfc4106_ctx) = 0x10 — child ptr + nonce.
                        (*inst_base).cra_ctxsize = 0x10;
                        (*inst_alg).ivsize = GCM_RFC4106_IV_SIZE;
                        (*inst_alg).chunksize = (*alg).chunksize;
                        (*inst_alg).maxauthsize = (*alg).maxauthsize;
                        (*inst_alg).init = Some(crypto_rfc4106_init_tfm);
                        (*inst_alg).exit = Some(crypto_rfc4106_exit_tfm);
                        (*inst_alg).setkey = Some(crypto_rfc4106_setkey);
                        (*inst_alg).setauthsize = Some(crypto_rfc4106_setauthsize);
                        (*inst_alg).encrypt = Some(crypto_rfc4106_encrypt);
                        (*inst_alg).decrypt = Some(crypto_rfc4106_decrypt);
                        (*inst).free = Some(crypto_rfc4106_free);
                    }

                    err = unsafe { aead_register_instance(tmpl as *mut c_void, inst) };
                }
            }
        }
    }
    if err != 0 {
        unsafe { crypto_rfc4106_free(inst) };
    }
    err
}

// ---------------------------------------------------------------------------
// rfc4543 — exact upstream transcriptions.

unsafe extern "C" fn crypto_rfc4543_setkey(parent: *mut crypto_aead, key: *const u8, keylen: c_uint) -> c_int {
    let ctx = unsafe { crypto_aead_ctx(parent) };
    let child = unsafe { *(ctx as *mut *mut crypto_aead) };

    if keylen < 4 {
        return -EINVAL;
    }

    let keylen = keylen.wrapping_sub(4);
    unsafe {
        core::ptr::copy_nonoverlapping(
            key.add(keylen as usize),
            (ctx as *mut u8).add(8),
            4,
        )
    };

    unsafe { crypto_aead_clear_flags(child, CRYPTO_TFM_REQ_MASK) };
    let f = unsafe { crypto_aead_get_flags(parent) } & CRYPTO_TFM_REQ_MASK;
    unsafe { crypto_aead_set_flags(child, f) };
    unsafe { crypto_aead_setkey(child, key, keylen) }
}

unsafe extern "C" fn crypto_rfc4543_setauthsize(parent: *mut crypto_aead, authsize: c_uint) -> c_int {
    let ctx = unsafe { crypto_aead_ctx(parent) };

    if authsize != 16 {
        return -EINVAL;
    }

    let child = unsafe { *(ctx as *mut *mut crypto_aead) };
    unsafe { crypto_aead_setauthsize(child, authsize) }
}

/// crypto_rfc4543_crypt — exact upstream transcription.
unsafe fn crypto_rfc4543_crypt(req: *mut aead_request, enc: bool) -> c_int {
    let aead = unsafe { crypto_aead_reqtfm(req) };
    let ctx = unsafe { crypto_aead_ctx(aead) };
    let rctx = unsafe { aead_request_ctx(req) } as *mut crypto_rfc4543_req_ctx;
    let subreq = unsafe { &mut (*rctx).subreq as *mut aead_request };
    let authsize = unsafe { crypto_aead_authsize(aead) };
    let child = unsafe { *(ctx as *mut *mut crypto_aead) };

    // iv = PTR_ALIGN((u8*)(rctx + 1) + reqsize(child), alignmask(child)+1).
    let child_reqsize = unsafe { crypto_aead_reqsize(child) };
    let child_alignmask = unsafe { crypto_aead_alignmask(child) };
    let base = (rctx as usize)
        .wrapping_add(core::mem::size_of::<crypto_rfc4543_req_ctx>())
        .wrapping_add(child_reqsize as usize);
    let iv = base.wrapping_add(child_alignmask as usize) & !(child_alignmask as usize);
    let iv = iv as *mut u8;

    if unsafe { (*req).src } != unsafe { (*req).dst } {
        let sub = if enc { 0 } else { authsize };
        let nbytes = unsafe { (*req).assoclen }
            .wrapping_add(unsafe { (*req).cryptlen })
            .wrapping_sub(sub);
        unsafe { memcpy_sglist((*req).dst, (*req).src, nbytes) };
    }

    unsafe {
        core::ptr::copy_nonoverlapping((ctx as *mut u8).add(8), iv, 4);
        core::ptr::copy_nonoverlapping((*req).iv, iv.add(4), 8);

        (*subreq).base.tfm = crypto_aead_tfm(child);
        (*subreq).base.complete = (*req).base.complete;
        (*subreq).base.data = (*req).base.data;
        (*subreq).base.flags = (*req).base.flags;
        (*subreq).src = (*req).src;
        (*subreq).dst = (*req).dst;
        (*subreq).cryptlen = if enc { 0 } else { authsize };
        (*subreq).iv = iv;
        (*subreq).assoclen = (*req)
            .assoclen
            .wrapping_add((*req).cryptlen)
            .wrapping_sub((*subreq).cryptlen);
    }

    if enc {
        unsafe { crypto_aead_encrypt(subreq) }
    } else {
        unsafe { crypto_aead_decrypt(subreq) }
    }
}

unsafe extern "C" fn crypto_rfc4543_encrypt(req: *mut aead_request) -> c_int {
    let err = crypto_ipsec_check_assoclen(unsafe { (*req).assoclen });
    if err != 0 {
        return err;
    }
    unsafe { crypto_rfc4543_crypt(req, true) }
}

unsafe extern "C" fn crypto_rfc4543_decrypt(req: *mut aead_request) -> c_int {
    let err = crypto_ipsec_check_assoclen(unsafe { (*req).assoclen });
    if err != 0 {
        return err;
    }
    unsafe { crypto_rfc4543_crypt(req, false) }
}

/// crypto_rfc4543_init_tfm — exact. reqsize = 0x50 +
/// ALIGN(child reqsize, 8) + align + GCM_AES_IV_SIZE (object-verified
/// lea 0x5c composition).
unsafe extern "C" fn crypto_rfc4543_init_tfm(tfm: *mut crypto_aead) -> c_int {
    let inst = unsafe { aead_alg_instance(tfm) };
    let ictx = unsafe { aead_instance_ctx(inst) };
    let spawn = ictx as *mut crypto_aead_spawn;
    let ctx = unsafe { crypto_aead_ctx(tfm) };

    let aead = unsafe { crypto_spawn_aead(spawn) };
    if is_err(aead as *const c_void) {
        return ptr_err(aead as *const c_void);
    }

    unsafe { *(ctx as *mut *mut crypto_aead) = aead };

    let mut align = unsafe { crypto_aead_alignmask(aead) };
    align &= !(crypto_tfm_ctx_alignment() - 1);
    let child_reqsize = unsafe { crypto_aead_reqsize(aead) };
    let aligned_reqsize = (child_reqsize as c_ulong)
        .wrapping_add(crypto_tfm_ctx_alignment() - 1)
        & !(crypto_tfm_ctx_alignment() - 1);
    unsafe {
        crypto_aead_set_reqsize(
            tfm,
            (core::mem::size_of::<crypto_rfc4543_req_ctx>() as c_ulong)
                .wrapping_add(aligned_reqsize)
                .wrapping_add(align)
                .wrapping_add(GCM_AES_IV_SIZE as c_ulong) as c_uint,
        )
    };

    0
}

unsafe extern "C" fn crypto_rfc4543_exit_tfm(tfm: *mut crypto_aead) {
    let ctx = unsafe { crypto_aead_ctx(tfm) };
    let child = unsafe { *(ctx as *mut *mut crypto_aead) };
    unsafe { crypto_free_aead(child) };
}

unsafe extern "C" fn crypto_rfc4543_free(inst: *mut aead_instance) {
    let spawn = unsafe { aead_instance_ctx(inst) } as *mut crypto_aead_spawn;
    unsafe { crypto_drop_aead(spawn) };
    unsafe { kfree(inst as *const c_void) };
}

/// crypto_rfc4543_create — exact upstream transcription.
unsafe extern "C" fn crypto_rfc4543_create(
    tmpl: *mut crypto_template,
    tb: *mut *mut c_void,
) -> c_int {
    let mut mask: u32 = 0;
    let err = unsafe { crypto_check_attr_type(tb, CRYPTO_ALG_TYPE_AEAD, &mut mask) };
    if err != 0 {
        return err;
    }

    let inst = unsafe {
        __kmalloc_noprof(
            core::mem::size_of::<aead_instance>() + core::mem::size_of::<crypto_aead_spawn>(),
            GFP_KERNEL | __GFP_ZERO,
        )
    } as *mut aead_instance;
    if inst.is_null() {
        return -ENOMEM;
    }

    let ctx = unsafe { aead_instance_ctx(inst) };
    let spawn = ctx as *mut crypto_aead_spawn;
    let name = unsafe { crypto_attr_alg_name(*tb.add(1)) };
    let mut err = unsafe {
        crypto_grab_aead(spawn, aead_crypto_instance(inst), name, 0, mask)
    };
    if err == 0 {
        let alg = unsafe { crypto_spawn_aead_alg(spawn) };

        err = -EINVAL;
        let valid = unsafe { (*alg).ivsize } == GCM_AES_IV_SIZE
            && unsafe { (*alg).base.cra_blocksize } == 1;
        if valid {
            err = -ENAMETOOLONG;
            let inst_alg = unsafe { (inst as *mut u8).add(8) } as *mut aead_alg;
            let inst_base = unsafe { &mut (*inst_alg).base as *mut crypto_alg };

            // upstream `||` short-circuit composition — see rfc4106.
            let r1 = unsafe {
                snprintf(
                    (*inst_base).cra_name.as_mut_ptr(),
                    CRYPTO_MAX_ALG_NAME as usize,
                    RFC4543_FMT.as_ptr() as *const core::ffi::c_char,
                    (*alg).base.cra_name.as_ptr(),
                )
            };
            if r1 < CRYPTO_MAX_ALG_NAME {
                let r2 = unsafe {
                    snprintf(
                        (*inst_base).cra_driver_name.as_mut_ptr(),
                        CRYPTO_MAX_ALG_NAME as usize,
                        RFC4543_FMT.as_ptr() as *const core::ffi::c_char,
                        (*alg).base.cra_driver_name.as_ptr(),
                    )
                };
                if r2 < CRYPTO_MAX_ALG_NAME {
                    unsafe {
                        (*inst_base).cra_priority = (*alg).base.cra_priority;
                        (*inst_base).cra_blocksize = 1;
                        (*inst_base).cra_alignmask = (*alg).base.cra_alignmask;
                        // sizeof(crypto_rfc4543_ctx) = 0x10 — child ptr + nonce.
                        (*inst_base).cra_ctxsize = 0x10;
                        (*inst_alg).ivsize = GCM_RFC4543_IV_SIZE;
                        (*inst_alg).chunksize = (*alg).chunksize;
                        (*inst_alg).maxauthsize = (*alg).maxauthsize;
                        (*inst_alg).init = Some(crypto_rfc4543_init_tfm);
                        (*inst_alg).exit = Some(crypto_rfc4543_exit_tfm);
                        (*inst_alg).setkey = Some(crypto_rfc4543_setkey);
                        (*inst_alg).setauthsize = Some(crypto_rfc4543_setauthsize);
                        (*inst_alg).encrypt = Some(crypto_rfc4543_encrypt);
                        (*inst_alg).decrypt = Some(crypto_rfc4543_decrypt);
                        (*inst).free = Some(crypto_rfc4543_free);
                    }

                    err = unsafe { aead_register_instance(tmpl as *mut c_void, inst) };
                }
            }
        }
    }
    if err != 0 {
        unsafe { crypto_rfc4543_free(inst) };
    }
    err
}

// ---------------------------------------------------------------------------
// template array static + module init/exit — exact upstream compositions.

macro_rules! tmpl_entry {
    ($create:ident, $name:expr) => {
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
            create: Some($create),
            name: {
                let mut n = [0 as core::ffi::c_char; 128];
                let b = $name;
                let mut i = 0;
                while i < b.len() {
                    n[i] = b[i] as core::ffi::c_char;
                    i += 1;
                }
                n
            },
        }
    };
}

static mut crypto_gcm_tmpls: [crypto_template; 4] = [
    tmpl_entry!(crypto_gcm_base_create, *b"gcm_base\0"),
    tmpl_entry!(crypto_gcm_create, *b"gcm\0"),
    tmpl_entry!(crypto_rfc4106_create, *b"rfc4106\0"),
    tmpl_entry!(crypto_rfc4543_create, *b"rfc4543\0"),
];

#[link_section = ".init.text"]
#[no_mangle]
unsafe extern "C" fn crypto_gcm_module_init() -> c_int {
    unsafe { crypto_register_templates(core::ptr::addr_of_mut!(crypto_gcm_tmpls) as *mut crypto_template, 4) }
}

#[link_section = ".exit.text"]
#[no_mangle]
unsafe extern "C" fn crypto_gcm_module_exit() {
    unsafe { crypto_unregister_templates(core::ptr::addr_of_mut!(crypto_gcm_tmpls) as *mut crypto_template, 4) }
}

core::arch::global_asm!(
    ".section \".initcall6.init\", \"a\"",
    "__initcall__kmod_gcm_crypto_gcm_module_init6:",
    ".long crypto_gcm_module_init - .",
    ".previous",
);

// ---------------------------------------------------------------------------
// MODULE metadata — exact pristine .modinfo bytes as a single
// concatenated static (byte-extracted from pristine gcm.o).

#[used]
#[link_section = ".modinfo"]
static MODINFO: [u8; 0x115] = *b"gcm.alias=crypto-gcm\0\
gcm.alias=gcm\0\
gcm.alias=crypto-rfc4543\0\
gcm.alias=rfc4543\0\
gcm.alias=crypto-rfc4106\0\
gcm.alias=rfc4106\0\
gcm.alias=crypto-gcm_base\0\
gcm.alias=gcm_base\0\
gcm.author=Mikko Herranen <mh1@iki.fi>\0\
gcm.description=Galois/Counter Mode\0\
gcm.license=GPL\0\
gcm.file=crypto/gcm\0";

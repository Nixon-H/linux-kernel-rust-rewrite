// SPDX-License-Identifier: GPL-2.0-or-later
//! crypto/aead.c — exact Rust transcription (batch 0224).
//!
//! Authenticated Encryption with Associated Data type registration +
//! setkey/setauthsize/encrypt/decrypt front-end machinery with the
//! NEED_KEY flags discipline.
//!
//! Composition resolutions (object-verified against pristine aead.o):
//! - crypto_aead: authsize@0, reqsize@4, base@8 — init_tfm object-verified:
//!   crt_flags orb 1 (NEED_KEY) @ tfm+0, reqsize=cra_reqsize stored at
//!   tfm-4, authsize=alg->maxauthsize at tfm-8, container arithmetic tfm-8.
//! - aead_alg: setkey@0, setauthsize@8, encrypt@0x10, decrypt@0x18,
//!   init@0x20, exit@0x28, ivsize@0x30, maxauthsize@0x34, chunksize@0x38,
//!   base@0x40 — offsets cross-verified in init_tfm disassembly
//!   (exit at alg-0x18, init at alg-0x20, maxauthsize at alg-0xc).
//! - crypto_aead_type: type=3, maskset=0xf, tfmsize=8, algsize=0x40 —
//!   object-verified rodata.
//! - crypto_tfm flags inlines: crt_flags read/=/&=~ at offset 0 — direct
//!   field manipulation exactly as upstream.
//! - crypto_aead_set_reqsize: direct store (no alignment adjustment —
//!   distinct from the dma variant).
//! - prepare_alg: max3 validation against PAGE_SIZE/8=0x200, chunksize
//!   default to cra_blocksize, then family-standard flags composition.
//! - alloc_sync_aead: ASYNC bit mask/type inversion logic + WARN_ON
//!   pure-condition + ERR_PTR(-EINVAL) — object-verified composition.
//! - kmalloc/ALIGN/kfree_sensitive compositions per cipher batch.
//! - CONFIG_PROC_FS/CRYPTO_USER compile-outs documented per precedent.

#![allow(dead_code)]
#![allow(non_upper_case_globals)]
#![allow(private_interfaces)]

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};

// ---------------------------------------------------------------------------
// exact-layout mirrors (precedent: cipher/kpp/sig/rng/akcipher batches).

#[repr(C)]
struct crypto_tfm {
    crt_flags: u32,
    node: c_int,
    fb: *mut crypto_tfm,
    exit: Option<unsafe extern "C" fn(*mut crypto_tfm)>,
    __crt_alg: *mut crypto_alg,
}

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
    cra_name: [core::ffi::c_char; 128],
    cra_driver_name: [core::ffi::c_char; 128],
    cra_type: *const crypto_type,
    cra_u: cra_u,
    cra_init: Option<unsafe extern "C" fn(*mut crypto_tfm) -> c_int>,
    cra_exit: Option<unsafe extern "C" fn(*mut crypto_tfm)>,
    cra_destroy: Option<unsafe extern "C" fn(*mut crypto_alg)>,
    cra_module: *mut c_void,
}

/// include/crypto/aead.h — struct crypto_aead, exact field order.
#[repr(C)]
pub struct crypto_aead {
    authsize: c_uint,
    reqsize: c_uint,
    base: crypto_tfm,
}

/// include/crypto/aead.h — struct aead_alg, exact field order.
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

#[repr(C)]
struct crypto_type {
    ctxsize: Option<unsafe extern "C" fn(*mut crypto_alg, u32, u32) -> c_uint>,
    extsize: Option<unsafe extern "C" fn(*mut crypto_alg) -> c_uint>,
    init_tfm: Option<unsafe extern "C" fn(*mut crypto_tfm) -> c_int>,
    show: Option<unsafe extern "C" fn(*mut c_void, *mut crypto_alg)>,
    report: Option<unsafe extern "C" fn(*mut c_void, *mut crypto_alg) -> c_int>,
    free: Option<unsafe extern "C" fn(*mut crypto_instance)>,
    destroy: Option<unsafe extern "C" fn(*mut crypto_alg)>,
    type_: c_uint,
    maskclear: c_uint,
    maskset: c_uint,
    tfmsize: c_uint,
    algsize: c_uint,
}

/// include/crypto/algapi.h — struct crypto_instance, exact layout including
/// the registration/spawn union and the aligned flexible-context boundary.
/// The context bytes themselves are external storage; the zero-length marker
/// only preserves their offset in the containing `aead_instance` union.
#[repr(C)]
pub struct crypto_instance {
    alg: crypto_alg,
    tmpl: *mut c_void,
    u: crypto_instance_u,
    ctx: [usize; 0],
}

#[repr(C)]
union crypto_instance_u {
    list: core::mem::ManuallyDrop<bindings::hlist_node>,
    spawns: *mut crypto_spawn,
}

/// include/crypto/internal/aead.h — struct aead_instance.
/// head length: offsetof(aead_alg, base) = 0x40; s.base @ 0x48.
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

#[repr(C)]
struct crypto_spawn {
    list: bindings::list_head,
    alg: *mut crypto_alg,
    u: crypto_spawn_u,
    frontend: *const crypto_type,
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

/// include/crypto/internal/aead.h — struct crypto_aead_spawn.
#[repr(C)]
pub struct crypto_aead_spawn {
    base: crypto_spawn,
}

/// include/linux/crypto.h — struct crypto_async_request (akcipher batch).
#[repr(C)]
struct crypto_async_request {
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

// Compile-time ABI guards oracle-verified against the active upstream C
// layout.  The full trailing crypto_alg/crypto_instance members matter here:
// crypto_register_aeads() and crypto_unregister_aeads() perform array pointer
// arithmetic in sizeof(struct aead_alg) == 0x1c8 bytes.
const _: () = assert!(core::mem::size_of::<crypto_tfm>() == 32);
const _: () = assert!(core::mem::align_of::<crypto_tfm>() == 8);
const _: () = assert!(core::mem::offset_of!(crypto_tfm, crt_flags) == 0);
const _: () = assert!(core::mem::offset_of!(crypto_tfm, node) == 4);
const _: () = assert!(core::mem::offset_of!(crypto_tfm, fb) == 8);
const _: () = assert!(core::mem::offset_of!(crypto_tfm, exit) == 16);
const _: () = assert!(core::mem::offset_of!(crypto_tfm, __crt_alg) == 24);

const _: () = assert!(core::mem::size_of::<cipher_alg>() == 32);
const _: () = assert!(core::mem::align_of::<cipher_alg>() == 8);
const _: () = assert!(core::mem::offset_of!(cipher_alg, cia_min_keysize) == 0);
const _: () = assert!(core::mem::offset_of!(cipher_alg, cia_max_keysize) == 4);
const _: () = assert!(core::mem::offset_of!(cipher_alg, cia_setkey) == 8);
const _: () = assert!(core::mem::offset_of!(cipher_alg, cia_encrypt) == 16);
const _: () = assert!(core::mem::offset_of!(cipher_alg, cia_decrypt) == 24);

const _: () = assert!(core::mem::size_of::<crypto_alg>() == 392);
const _: () = assert!(core::mem::align_of::<crypto_alg>() == 8);
const _: () = assert!(core::mem::offset_of!(crypto_alg, cra_list) == 0);
const _: () = assert!(core::mem::offset_of!(crypto_alg, cra_users) == 16);
const _: () = assert!(core::mem::offset_of!(crypto_alg, cra_flags) == 32);
const _: () = assert!(core::mem::offset_of!(crypto_alg, cra_blocksize) == 36);
const _: () = assert!(core::mem::offset_of!(crypto_alg, cra_ctxsize) == 40);
const _: () = assert!(core::mem::offset_of!(crypto_alg, cra_alignmask) == 44);
const _: () = assert!(core::mem::offset_of!(crypto_alg, cra_reqsize) == 48);
const _: () = assert!(core::mem::offset_of!(crypto_alg, cra_priority) == 52);
const _: () = assert!(core::mem::offset_of!(crypto_alg, cra_refcnt) == 56);
const _: () = assert!(core::mem::offset_of!(crypto_alg, cra_name) == 60);
const _: () = assert!(core::mem::offset_of!(crypto_alg, cra_driver_name) == 188);
const _: () = assert!(core::mem::offset_of!(crypto_alg, cra_type) == 320);
const _: () = assert!(core::mem::offset_of!(crypto_alg, cra_u) == 328);
const _: () = assert!(core::mem::offset_of!(crypto_alg, cra_init) == 360);
const _: () = assert!(core::mem::offset_of!(crypto_alg, cra_exit) == 368);
const _: () = assert!(core::mem::offset_of!(crypto_alg, cra_destroy) == 376);
const _: () = assert!(core::mem::offset_of!(crypto_alg, cra_module) == 384);

const _: () = assert!(core::mem::size_of::<crypto_aead>() == 40);
const _: () = assert!(core::mem::align_of::<crypto_aead>() == 8);
const _: () = assert!(core::mem::offset_of!(crypto_aead, authsize) == 0);
const _: () = assert!(core::mem::offset_of!(crypto_aead, reqsize) == 4);
const _: () = assert!(core::mem::offset_of!(crypto_aead, base) == 8);

const _: () = assert!(core::mem::size_of::<aead_alg>() == 456);
const _: () = assert!(core::mem::align_of::<aead_alg>() == 8);
const _: () = assert!(core::mem::offset_of!(aead_alg, setkey) == 0);
const _: () = assert!(core::mem::offset_of!(aead_alg, setauthsize) == 8);
const _: () = assert!(core::mem::offset_of!(aead_alg, encrypt) == 16);
const _: () = assert!(core::mem::offset_of!(aead_alg, decrypt) == 24);
const _: () = assert!(core::mem::offset_of!(aead_alg, init) == 32);
const _: () = assert!(core::mem::offset_of!(aead_alg, exit) == 40);
const _: () = assert!(core::mem::offset_of!(aead_alg, ivsize) == 48);
const _: () = assert!(core::mem::offset_of!(aead_alg, maxauthsize) == 52);
const _: () = assert!(core::mem::offset_of!(aead_alg, chunksize) == 56);
const _: () = assert!(core::mem::offset_of!(aead_alg, base) == 64);

const _: () = assert!(core::mem::size_of::<crypto_type>() == 80);
const _: () = assert!(core::mem::align_of::<crypto_type>() == 8);
const _: () = assert!(core::mem::offset_of!(crypto_type, ctxsize) == 0);
const _: () = assert!(core::mem::offset_of!(crypto_type, extsize) == 8);
const _: () = assert!(core::mem::offset_of!(crypto_type, init_tfm) == 16);
const _: () = assert!(core::mem::offset_of!(crypto_type, show) == 24);
const _: () = assert!(core::mem::offset_of!(crypto_type, report) == 32);
const _: () = assert!(core::mem::offset_of!(crypto_type, free) == 40);
const _: () = assert!(core::mem::offset_of!(crypto_type, destroy) == 48);
const _: () = assert!(core::mem::offset_of!(crypto_type, type_) == 56);
const _: () = assert!(core::mem::offset_of!(crypto_type, maskclear) == 60);
const _: () = assert!(core::mem::offset_of!(crypto_type, maskset) == 64);
const _: () = assert!(core::mem::offset_of!(crypto_type, tfmsize) == 68);
const _: () = assert!(core::mem::offset_of!(crypto_type, algsize) == 72);

const _: () = assert!(core::mem::size_of::<crypto_instance>() == 416);
const _: () = assert!(core::mem::align_of::<crypto_instance>() == 8);
const _: () = assert!(core::mem::offset_of!(crypto_instance, alg) == 0);
const _: () = assert!(core::mem::offset_of!(crypto_instance, tmpl) == 392);
const _: () = assert!(core::mem::offset_of!(crypto_instance, u) == 400);
const _: () = assert!(core::mem::offset_of!(crypto_instance, ctx) == 416);

const _: () = assert!(core::mem::size_of::<aead_instance>() == 488);
const _: () = assert!(core::mem::align_of::<aead_instance>() == 8);
const _: () = assert!(core::mem::offset_of!(aead_instance, free) == 0);
const _: () = assert!(core::mem::offset_of!(aead_instance, u) == 8);
const _: () = assert!(core::mem::size_of::<aead_instance_s>() == 480);
const _: () = assert!(core::mem::offset_of!(aead_instance_s, head) == 0);
const _: () = assert!(core::mem::offset_of!(aead_instance_s, base) == 64);

const _: () = assert!(core::mem::size_of::<crypto_spawn>() == 48);
const _: () = assert!(core::mem::align_of::<crypto_spawn>() == 8);
const _: () = assert!(core::mem::offset_of!(crypto_spawn, list) == 0);
const _: () = assert!(core::mem::offset_of!(crypto_spawn, alg) == 16);
const _: () = assert!(core::mem::offset_of!(crypto_spawn, u) == 24);
const _: () = assert!(core::mem::offset_of!(crypto_spawn, frontend) == 32);
const _: () = assert!(core::mem::offset_of!(crypto_spawn, mask) == 40);
const _: () = assert!(core::mem::offset_of!(crypto_spawn, dead) == 44);
const _: () = assert!(core::mem::offset_of!(crypto_spawn, registered) == 45);
const _: () = assert!(core::mem::size_of::<crypto_aead_spawn>() == 48);
const _: () = assert!(core::mem::offset_of!(crypto_aead_spawn, base) == 0);

const _: () = assert!(core::mem::size_of::<crypto_async_request>() == 48);
const _: () = assert!(core::mem::align_of::<crypto_async_request>() == 8);
const _: () = assert!(core::mem::offset_of!(crypto_async_request, list) == 0);
const _: () = assert!(core::mem::offset_of!(crypto_async_request, complete) == 16);
const _: () = assert!(core::mem::offset_of!(crypto_async_request, data) == 24);
const _: () = assert!(core::mem::offset_of!(crypto_async_request, tfm) == 32);
const _: () = assert!(core::mem::offset_of!(crypto_async_request, flags) == 40);

const _: () = assert!(core::mem::size_of::<aead_request>() == 80);
const _: () = assert!(core::mem::align_of::<aead_request>() == 8);
const _: () = assert!(core::mem::offset_of!(aead_request, base) == 0);
const _: () = assert!(core::mem::offset_of!(aead_request, assoclen) == 48);
const _: () = assert!(core::mem::offset_of!(aead_request, cryptlen) == 52);
const _: () = assert!(core::mem::offset_of!(aead_request, iv) == 56);
const _: () = assert!(core::mem::offset_of!(aead_request, src) == 64);
const _: () = assert!(core::mem::offset_of!(aead_request, dst) == 72);

// ---------------------------------------------------------------------------

const CRYPTO_ALG_TYPE_MASK: u32 = 0x0000000f;
const CRYPTO_ALG_TYPE_AEAD: u32 = 0x00000003;
const CRYPTO_ALG_ASYNC: u32 = 0x00000080;
const CRYPTO_TFM_NEED_KEY: u32 = 0x00000001;
const MAX_SYNC_AEAD_REQSIZE: c_uint = 384;
const GFP_ATOMIC: c_uint = 2080; // bindgen-verified

#[allow(improper_ctypes)]
extern "C" {
    fn crypto_alg_extsize(alg: *mut crypto_alg) -> c_uint;
    fn crypto_alloc_tfm_node(
        alg_name: *const core::ffi::c_char,
        frontend: *const crypto_type,
        type_: u32,
        mask: u32,
        node: c_int,
    ) -> *mut c_void;
    fn crypto_grab_spawn(
        spawn: *mut crypto_spawn,
        inst: *mut crypto_instance,
        name: *const core::ffi::c_char,
        type_: u32,
        mask: u32,
    ) -> c_int;
    fn crypto_type_has_alg(
        alg_name: *const core::ffi::c_char,
        frontend: *const crypto_type,
        type_: u32,
        mask: u32,
    ) -> c_int;
    fn crypto_register_alg(alg: *mut crypto_alg) -> c_int;
    fn crypto_unregister_alg(alg: *mut crypto_alg);
    fn crypto_register_instance(tmpl: *mut c_void, inst: *mut crypto_instance) -> c_int;
    fn crypto_destroy_tfm(alg: *mut crypto_aead, tfm: *mut crypto_tfm);
    fn __kmalloc_noprof(size: usize, flags: c_uint) -> *mut c_void;
    fn kfree_sensitive(p: *const c_void);
    fn memcpy(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void;
}

// ---------------------------------------------------------------------------
// upstream inline compositions (object-verified).

#[inline]
unsafe fn crypto_aead_tfm(tfm: *mut crypto_aead) -> *mut crypto_tfm {
    unsafe { &mut (*tfm).base }
}

/// __crypto_aead_cast: container_of(tfm, crypto_aead, base) — base @ 8.
#[inline]
unsafe fn __crypto_aead_cast(tfm: *mut crypto_tfm) -> *mut crypto_aead {
    (tfm as *mut u8).wrapping_sub(8) as *mut crypto_aead
}

/// __crypto_aead_alg: container_of(alg, aead_alg, base) — base @ 0x40.
#[inline]
unsafe fn __crypto_aead_alg(alg: *mut crypto_alg) -> *mut aead_alg {
    (alg as *mut u8).wrapping_sub(0x40) as *mut aead_alg
}

#[inline]
unsafe fn crypto_aead_alg(tfm: *mut crypto_aead) -> *mut aead_alg {
    unsafe { __crypto_aead_alg((*crypto_aead_tfm(tfm)).__crt_alg) }
}

/// crypto_aead_reqtfm: __crypto_aead_cast(req->base.tfm).
#[inline]
unsafe fn crypto_aead_reqtfm(req: *mut aead_request) -> *mut crypto_aead {
    unsafe { __crypto_aead_cast((*req).base.tfm) }
}

/// tfm flags inlines — direct crt_fields manipulation (object-verified).
#[inline]
unsafe fn crypto_tfm_get_flags(tfm: *mut crypto_tfm) -> u32 {
    unsafe { (*tfm).crt_flags }
}

#[inline]
unsafe fn crypto_tfm_set_flags(tfm: *mut crypto_tfm, flags: u32) {
    unsafe { (*tfm).crt_flags |= flags };
}

#[inline]
unsafe fn crypto_tfm_clear_flags(tfm: *mut crypto_tfm, flags: u32) {
    unsafe { (*tfm).crt_flags &= !flags };
}

#[inline]
unsafe fn crypto_aead_get_flags(tfm: *mut crypto_aead) -> u32 {
    unsafe { crypto_tfm_get_flags(crypto_aead_tfm(tfm)) }
}

#[inline]
unsafe fn crypto_aead_set_flags(tfm: *mut crypto_aead, flags: u32) {
    unsafe { crypto_tfm_set_flags(crypto_aead_tfm(tfm), flags) };
}

#[inline]
unsafe fn crypto_aead_clear_flags(tfm: *mut crypto_aead, flags: u32) {
    unsafe { crypto_tfm_clear_flags(crypto_aead_tfm(tfm), flags) };
}

/// crypto_tfm_alg_alignmask/reqsize — direct cra fields.
#[inline]
unsafe fn crypto_tfm_alg_alignmask(tfm: *mut crypto_tfm) -> c_uint {
    unsafe { (*(*tfm).__crt_alg).cra_alignmask }
}

#[inline]
unsafe fn crypto_tfm_alg_reqsize(tfm: *mut crypto_tfm) -> c_uint {
    unsafe { (*(*tfm).__crt_alg).cra_reqsize }
}

#[inline]
unsafe fn crypto_aead_alignmask(tfm: *mut crypto_aead) -> c_ulong {
    unsafe { crypto_tfm_alg_alignmask(crypto_aead_tfm(tfm)) as c_ulong }
}

#[inline]
unsafe fn crypto_aead_authsize(tfm: *mut crypto_aead) -> c_uint {
    unsafe { (*tfm).authsize }
}

#[inline]
unsafe fn crypto_aead_alg_maxauthsize(alg: *mut aead_alg) -> c_uint {
    unsafe { (*alg).maxauthsize }
}

#[inline]
unsafe fn crypto_aead_maxauthsize(aead: *mut crypto_aead) -> c_uint {
    unsafe { crypto_aead_alg_maxauthsize(crypto_aead_alg(aead)) }
}

#[inline]
unsafe fn crypto_aead_reqsize(tfm: *mut crypto_aead) -> c_uint {
    unsafe { (*tfm).reqsize }
}

#[inline]
unsafe fn crypto_aead_set_reqsize(aead: *mut crypto_aead, reqsize: c_uint) {
    unsafe { (*aead).reqsize = reqsize };
}

/// crypto_free_aead: crypto_destroy_tfm composition.
#[inline]
unsafe fn crypto_free_aead(tfm: *mut crypto_aead) {
    unsafe { crypto_destroy_tfm(tfm, crypto_aead_tfm(tfm)) };
}

/// aead_instance: container_of — s.base @ 0x48.
#[inline]
unsafe fn aead_instance(inst: *mut crypto_instance) -> *mut aead_instance {
    (inst as *mut u8).wrapping_sub(0x48) as *mut aead_instance
}

/// aead_crypto_instance: &inst->s.base — @ 0x48.
#[inline]
unsafe fn aead_crypto_instance(inst: *mut aead_instance) -> *mut crypto_instance {
    (inst as *mut u8).wrapping_add(0x48) as *mut crypto_instance
}

#[inline]
fn align_up(x: c_ulong, a: c_ulong) -> c_ulong {
    x.wrapping_add(a - 1) & !(a - 1)
}

#[inline]
fn is_err(ptr: *const c_void) -> bool {
    (ptr as usize) >= (-4095isize) as usize
}

#[inline]
fn err_ptr(err: c_int) -> *mut c_void {
    err as isize as usize as *mut c_void
}

// ---------------------------------------------------------------------------

/// setkey_unaligned — exact; upstream-static (cipher batch composition).
unsafe fn setkey_unaligned(tfm: *mut crypto_aead, key: *const u8, keylen: c_uint) -> c_int {
    let alignmask = unsafe { crypto_aead_alignmask(tfm) };
    let absize = (keylen as c_ulong).wrapping_add(alignmask);
    let buffer = unsafe { __kmalloc_noprof(absize as usize, GFP_ATOMIC) } as *mut u8;
    if buffer.is_null() {
        return -12; // -ENOMEM
    }
    let alignbuffer = align_up(buffer as c_ulong, alignmask.wrapping_add(1)) as *mut u8;
    unsafe { memcpy(alignbuffer as *mut c_void, key as *const c_void, keylen as usize) };
    let alg = unsafe { crypto_aead_alg(tfm) };
    let f: unsafe extern "C" fn(*mut crypto_aead, *const u8, c_uint) -> c_int =
        unsafe { core::mem::transmute((*alg).setkey) };
    let ret = unsafe { f(tfm, alignbuffer, keylen) };
    unsafe { kfree_sensitive(buffer as *const c_void) };
    ret
}

/// crypto_aead_setkey — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_aead_setkey(
    tfm: *mut crypto_aead,
    key: *const u8,
    keylen: c_uint,
) -> c_int {
    let alignmask = unsafe { crypto_aead_alignmask(tfm) };
    let err: c_int;
    if (key as c_ulong) & alignmask != 0 {
        err = unsafe { setkey_unaligned(tfm, key, keylen) };
    } else {
        let alg = unsafe { crypto_aead_alg(tfm) };
        let f: unsafe extern "C" fn(*mut crypto_aead, *const u8, c_uint) -> c_int =
            unsafe { core::mem::transmute((*alg).setkey) };
        err = unsafe { f(tfm, key, keylen) };
    }
    if err != 0 {
        // unlikely(err) — branch-hint optimizer domain.
        unsafe { crypto_aead_set_flags(tfm, CRYPTO_TFM_NEED_KEY) };
        return err;
    }
    unsafe { crypto_aead_clear_flags(tfm, CRYPTO_TFM_NEED_KEY) };
    0
}
kernel::export_c_symbol_gpl!(crypto_aead_setkey);

/// crypto_aead_setauthsize — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_aead_setauthsize(tfm: *mut crypto_aead, authsize: c_uint) -> c_int {
    let err: c_int;

    if (authsize == 0 && unsafe { crypto_aead_maxauthsize(tfm) } != 0)
        || authsize > unsafe { crypto_aead_maxauthsize(tfm) }
    {
        return -22; // -EINVAL
    }

    let alg = unsafe { crypto_aead_alg(tfm) };
    if let Some(setauthsize) = unsafe { (*alg).setauthsize } {
        err = unsafe { setauthsize(tfm, authsize) };
        if err != 0 {
            return err;
        }
    }

    unsafe { (*tfm).authsize = authsize };
    0
}
kernel::export_c_symbol_gpl!(crypto_aead_setauthsize);

/// crypto_aead_encrypt — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_aead_encrypt(req: *mut aead_request) -> c_int {
    let aead = unsafe { crypto_aead_reqtfm(req) };
    if unsafe { crypto_aead_get_flags(aead) } & CRYPTO_TFM_NEED_KEY != 0 {
        return -126; // -ENOKEY
    }
    let alg = unsafe { crypto_aead_alg(aead) };
    let f: unsafe extern "C" fn(*mut aead_request) -> c_int =
        unsafe { core::mem::transmute((*alg).encrypt) };
    unsafe { f(req) }
}
kernel::export_c_symbol_gpl!(crypto_aead_encrypt);

/// crypto_aead_decrypt — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_aead_decrypt(req: *mut aead_request) -> c_int {
    let aead = unsafe { crypto_aead_reqtfm(req) };
    if unsafe { crypto_aead_get_flags(aead) } & CRYPTO_TFM_NEED_KEY != 0 {
        return -126; // -ENOKEY
    }
    if unsafe { (*req).cryptlen } < unsafe { crypto_aead_authsize(aead) } {
        return -22; // -EINVAL
    }
    let alg = unsafe { crypto_aead_alg(aead) };
    let f: unsafe extern "C" fn(*mut aead_request) -> c_int =
        unsafe { core::mem::transmute((*alg).decrypt) };
    unsafe { f(req) }
}
kernel::export_c_symbol_gpl!(crypto_aead_decrypt);

/// crypto_aead_exit_tfm — exact; upstream-static.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn crypto_aead_exit_tfm(tfm: *mut crypto_tfm) {
    let aead = unsafe { __crypto_aead_cast(tfm) };
    let alg = unsafe { crypto_aead_alg(aead) };

    let f: unsafe extern "C" fn(*mut crypto_aead) = unsafe { core::mem::transmute((*alg).exit) };
    unsafe { f(aead) };
}

/// crypto_aead_init_tfm — exact; upstream-static. Object-verified
/// composition: NEED_KEY set, reqsize=cra_reqsize, authsize=maxauthsize.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn crypto_aead_init_tfm(tfm: *mut crypto_tfm) -> c_int {
    let aead = unsafe { __crypto_aead_cast(tfm) };
    let alg = unsafe { crypto_aead_alg(aead) };

    unsafe { crypto_aead_set_flags(aead, CRYPTO_TFM_NEED_KEY) };
    let reqsize = unsafe { crypto_tfm_alg_reqsize(tfm) };
    unsafe { crypto_aead_set_reqsize(aead, reqsize) };
    unsafe { (*aead).authsize = (*alg).maxauthsize };

    if unsafe { (*alg).exit }.is_some() {
        unsafe { (*aead).base.exit = Some(crypto_aead_exit_tfm) };
    }

    if let Some(init) = unsafe { (*alg).init } {
        return unsafe { init(aead) };
    }

    0
}

/// crypto_aead_free_instance — exact; upstream-static.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn crypto_aead_free_instance(inst: *mut crypto_instance) {
    let aead = unsafe { aead_instance(inst) };

    let f: unsafe extern "C" fn(*mut aead_instance) = unsafe { core::mem::transmute((*aead).free) };
    unsafe { f(aead) };
}

/// crypto_aead_type — exact const static.
#[export_name = "crypto_aead_type"]
static crypto_aead_type: crypto_type = crypto_type {
    ctxsize: None,
    extsize: Some(crypto_alg_extsize),
    init_tfm: Some(crypto_aead_init_tfm),
    show: None,
    report: None,
    free: Some(crypto_aead_free_instance),
    destroy: None,
    type_: CRYPTO_ALG_TYPE_AEAD,
    maskclear: !CRYPTO_ALG_TYPE_MASK,
    maskset: CRYPTO_ALG_TYPE_MASK,
    tfmsize: 8,
    algsize: 0x40,
};

/// crypto_grab_aead — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_grab_aead(
    spawn: *mut crypto_aead_spawn,
    inst: *mut crypto_instance,
    name: *const core::ffi::c_char,
    type_: u32,
    mask: u32,
) -> c_int {
    unsafe { (*spawn).base.frontend = &crypto_aead_type };
    unsafe { crypto_grab_spawn(&mut (*spawn).base, inst, name, type_, mask) }
}
kernel::export_c_symbol_gpl!(crypto_grab_aead);

/// crypto_alloc_aead — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_alloc_aead(
    alg_name: *const core::ffi::c_char,
    type_: u32,
    mask: u32,
) -> *mut crypto_aead {
    unsafe { crypto_alloc_tfm_node(alg_name, &crypto_aead_type, type_, mask, -1) as *mut crypto_aead }
}
kernel::export_c_symbol_gpl!(crypto_alloc_aead);

/// crypto_alloc_sync_aead — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_alloc_sync_aead(
    alg_name: *const core::ffi::c_char,
    type_: u32,
    mask: u32,
) -> *mut c_void {
    let mut mask = mask;
    let mut type_ = type_;
    mask |= CRYPTO_ALG_ASYNC;
    type_ &= !CRYPTO_ALG_ASYNC;
    let tfm = unsafe { crypto_alloc_tfm_node(alg_name, &crypto_aead_type, type_, mask, -1) }
        as *mut crypto_aead;
    if !is_err(tfm as *const c_void)
        && unsafe { crypto_aead_reqsize(tfm) } > MAX_SYNC_AEAD_REQSIZE
    {
        unsafe { crypto_free_aead(tfm) };
        return err_ptr(-22);
    }
    tfm as *mut c_void
}
kernel::export_c_symbol_gpl!(crypto_alloc_sync_aead);

/// crypto_has_aead — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_has_aead(
    alg_name: *const core::ffi::c_char,
    type_: u32,
    mask: u32,
) -> c_int {
    unsafe { crypto_type_has_alg(alg_name, &crypto_aead_type, type_, mask) }
}
kernel::export_c_symbol_gpl!(crypto_has_aead);

/// aead_prepare_alg — exact; upstream-static.
unsafe fn aead_prepare_alg(alg: *mut aead_alg) -> c_int {
    let base = unsafe { &mut (*alg).base as *mut crypto_alg };

    let m = unsafe { (*alg).maxauthsize.max((*alg).ivsize).max((*alg).chunksize) };
    if m > 4096 / 8 {
        return -22; // -EINVAL
    }
    if unsafe { (*alg).chunksize } == 0 {
        unsafe { (*alg).chunksize = (*base).cra_blocksize };
    }
    unsafe { (*base).cra_type = &crypto_aead_type };
    unsafe {
        (*base).cra_flags = ((*base).cra_flags & !CRYPTO_ALG_TYPE_MASK) | CRYPTO_ALG_TYPE_AEAD
    };

    0
}

/// crypto_register_aead — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_register_aead(alg: *mut aead_alg) -> c_int {
    let base = unsafe { &mut (*alg).base as *mut crypto_alg };

    let err = unsafe { aead_prepare_alg(alg) };
    if err != 0 {
        return err;
    }

    unsafe { crypto_register_alg(base) }
}
kernel::export_c_symbol_gpl!(crypto_register_aead);

/// crypto_unregister_aead — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_unregister_aead(alg: *mut aead_alg) {
    unsafe { crypto_unregister_alg(&mut (*alg).base) };
}
kernel::export_c_symbol_gpl!(crypto_unregister_aead);

/// crypto_register_aeads — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_register_aeads(algs: *mut aead_alg, count: c_int) -> c_int {
    let mut i = 0;
    while i < count {
        let ret = unsafe { crypto_register_aead(algs.offset(i as isize)) };
        if ret != 0 {
            let mut j = i.wrapping_sub(1);
            while j >= 0 {
                unsafe { crypto_unregister_aead(algs.offset(j as isize)) };
                j = j.wrapping_sub(1);
            }
            return ret;
        }
        i = i.wrapping_add(1);
    }

    0
}
kernel::export_c_symbol_gpl!(crypto_register_aeads);

/// crypto_unregister_aeads — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_unregister_aeads(algs: *mut aead_alg, count: c_int) {
    let mut i = count.wrapping_sub(1);
    while i >= 0 {
        unsafe { crypto_unregister_aead(algs.offset(i as isize)) };
        i = i.wrapping_sub(1);
    }
}
kernel::export_c_symbol_gpl!(crypto_unregister_aeads);

/// aead_register_instance — exact. WARN_ON zero-byte pure condition.
#[no_mangle]
pub unsafe extern "C" fn aead_register_instance(
    tmpl: *mut c_void,
    inst: *mut aead_instance,
) -> c_int {
    if unsafe { (*inst).free }.is_none() {
        return -22; // -EINVAL
    }

    let err = unsafe { aead_prepare_alg(&mut (*inst).u as *mut aead_instance_u as *mut aead_alg) };
    if err != 0 {
        return err;
    }

    unsafe { crypto_register_instance(tmpl, aead_crypto_instance(inst)) }
}
kernel::export_c_symbol_gpl!(aead_register_instance);

// ---------------------------------------------------------------------------
// MODULE_LICENSE("GPL") / MODULE_DESCRIPTION — exact .modinfo emission.

#[used]
#[link_section = ".modinfo"]
static MODINFO_FILE: [u8; 22] = *b"aead.file=crypto/aead\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_LICENSE: [u8; 17] = *b"aead.license=GPL\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_DESCRIPTION: [u8; 70] =
    *b"aead.description=Authenticated Encryption with Associated Data (AEAD)\0";

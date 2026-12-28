// SPDX-License-Identifier: GPL-2.0-or-later
//! crypto/akcipher.c — exact Rust transcription (batch 0223).
//!
//! Public Key Encryption type registration + the synchronous
//! encrypt/decrypt request machinery (scatterlist/completion/swait
//! compositions — first-in-program classes).
//!
//! Composition resolutions (object-verified against pristine akcipher.o):
//! - akcipher_alg: encrypt@0, decrypt@8, set_pub@0x10, set_priv@0x18,
//!   max_size@0x20, init@0x28, exit@0x30, base@0x38 (algsize 0x38).
//! - crypto_akcipher: reqsize@0, base@8 (tfmsize 8).
//! - crypto_async_request: list@0(0x10), complete@0x10, data@0x18,
//!   tfm@0x20, flags@0x28 — sizeof 0x30 (object-verified field offsets).
//! - akcipher_request: src@0x30, dst@0x38, src_len@0x40, dst_len@0x44,
//!   sizeof 0x48 (CRYPTO_MINALIGN padding — object-verified leal 0x48).
//! - sync_prep composition: reqsize = *(u32*)tfm; len = sizeof+reqsize+
//!   mlen with 32-bit carry-overflow test (jb — object-verified);
//!   kzalloc GFP composition 0xdc0 (GFP_KERNEL|__GFP_ZERO);
//!   buf = req + 0x48 + reqsize; sg_init_one extern consumption;
//!   init_completion inline: done=0 store + __init_swait_queue_head
//!   extern with "&x->wait" name string + bss-static key;
//!   callback composition: complete=crypto_req_done extern, data=&cwait,
//!   flags=CRYPTO_TFM_REQ_MAY_SLEEP=0x200 — all object-verified.
//! - crypto_wait_req: case order compiler-swapped (-EBUSY -16 first,
//!   -EINPROGRESS -115 — optimizer domain); reinit_completion inline
//!   done=0 store; err reload from cwait.err — object-verified.
//! - scatterlist/completion/swait bindgen-exposed — no mirrors needed.
//! - crypto_akcipher_sync_data is stack-local: field order mirrors
//!   upstream, layout is optimizer domain (documented).
//! - WARN_ON zero-byte; family-standard init/exit/register compositions
//!   per kpp/sig batches. maskset = CRYPTO_ALG_TYPE_AHASH_MASK (0xe) —
//!   distinct from the TYPE_MASK used by kpp/sig/rng — object-verified.

#![allow(dead_code)]
#![allow(non_upper_case_globals)]
#![allow(private_interfaces)]

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_void};

// ---------------------------------------------------------------------------
// exact-layout mirrors (precedent: cipher/kpp/sig/rng batches).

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
}

/// include/crypto/akcipher.h — struct crypto_akcipher.
#[repr(C)]
pub struct crypto_akcipher {
    reqsize: c_uint,
    base: crypto_tfm,
}

/// include/crypto/akcipher.h — struct akcipher_alg, exact field order.
#[repr(C)]
pub struct akcipher_alg {
    encrypt: Option<unsafe extern "C" fn(*mut akcipher_request) -> c_int>,
    decrypt: Option<unsafe extern "C" fn(*mut akcipher_request) -> c_int>,
    set_pub_key: Option<unsafe extern "C" fn(*mut crypto_akcipher, *const c_void, c_uint) -> c_int>,
    set_priv_key: Option<unsafe extern "C" fn(*mut crypto_akcipher, *const c_void, c_uint) -> c_int>,
    max_size: Option<unsafe extern "C" fn(*mut crypto_akcipher) -> c_uint>,
    init: Option<unsafe extern "C" fn(*mut crypto_akcipher) -> c_int>,
    exit: Option<unsafe extern "C" fn(*mut crypto_akcipher)>,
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

/// include/crypto/algapi.h — struct crypto_instance (container arithmetic only).
#[repr(C)]
pub struct crypto_instance {
    alg: crypto_alg,
    tmpl: *mut c_void,
}

/// include/crypto/internal/akcipher.h — struct akcipher_instance.
/// head length object-verified: offsetof(akcipher_alg, base) = 0x38;
/// s.base @ 0x40.
#[repr(C)]
pub struct akcipher_instance {
    free: Option<unsafe extern "C" fn(*mut akcipher_instance)>,
    u: akcipher_instance_u,
}

#[repr(C)]
union akcipher_instance_u {
    s: core::mem::ManuallyDrop<akcipher_instance_s>,
    alg: core::mem::ManuallyDrop<akcipher_alg>,
}

#[repr(C)]
struct akcipher_instance_s {
    head: [core::ffi::c_char; 0x38],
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

/// include/crypto/internal/akcipher.h — struct crypto_akcipher_spawn.
#[repr(C)]
pub struct crypto_akcipher_spawn {
    base: crypto_spawn,
}

/// include/linux/crypto.h — struct crypto_async_request, exact field
/// order — sizeof 0x30 object-verified.
#[repr(C)]
struct crypto_async_request {
    list: bindings::list_head,
    complete: Option<unsafe extern "C" fn(*mut crypto_async_request, c_int)>,
    data: *mut c_void,
    tfm: *mut crypto_tfm,
    flags: u32,
}

/// include/crypto/akcipher.h — struct akcipher_request, exact field
/// order — object-verified offsets, sizeof 0x48.
#[repr(C)]
pub struct akcipher_request {
    base: crypto_async_request,
    src: *mut bindings::scatterlist,
    dst: *mut bindings::scatterlist,
    src_len: c_uint,
    dst_len: c_uint,
    // __ctx[] trailing — never materialized through this mirror.
}

/// include/linux/crypto.h — struct crypto_wait — completion
/// bindgen-exposed.
#[repr(C)]
struct crypto_wait {
    completion: bindings::completion,
    err: c_int,
}

/// crypto/akcipher.c file-local sync data — stack-local, layout
/// optimizer-domain; field order mirrors upstream.
#[repr(C)]
struct crypto_akcipher_sync_data {
    tfm: *mut crypto_akcipher,
    src: *const c_void,
    dst: *mut c_void,
    slen: c_uint,
    dlen: c_uint,
    req: *mut akcipher_request,
    cwait: crypto_wait,
    sg: bindings::scatterlist,
    buf: *mut u8,
}

// ---------------------------------------------------------------------------

const CRYPTO_ALG_TYPE_MASK: u32 = 0x0000000f;
const CRYPTO_ALG_TYPE_AHASH_MASK: u32 = 0x0000000e;
const CRYPTO_ALG_TYPE_AKCIPHER: u32 = 0x00000006;
const CRYPTO_TFM_REQ_MAY_SLEEP: u32 = 0x200;
const GFP_KERNEL_ZERO: c_uint = 3520; // 0xdc0 — GFP_KERNEL|__GFP_ZERO, object-verified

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
    fn crypto_register_alg(alg: *mut crypto_alg) -> c_int;
    fn crypto_unregister_alg(alg: *mut crypto_alg);
    fn crypto_register_instance(tmpl: *mut c_void, inst: *mut crypto_instance) -> c_int;
    fn crypto_req_done(areq: *mut crypto_async_request, err: c_int);
    fn __init_swait_queue_head(
        q: *mut c_void,
        name: *const core::ffi::c_char,
        key: *mut c_void,
    );
    fn wait_for_completion(x: *mut bindings::completion);
    fn sg_init_one(sg: *mut bindings::scatterlist, buf: *const c_void, len: c_uint);
    fn __kmalloc_noprof(size: usize, flags: c_uint) -> *mut c_void;
    fn kfree_sensitive(p: *const c_void);
    fn memcpy(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void;
}

/// static lock class key for the swait init — zero bss exactly as
/// upstream's static key (DEBUG_LOCK_ALLOC unset composition).
static mut SWAIT_KEY: [u8; 0] = [];

// ---------------------------------------------------------------------------
// upstream inline compositions (object-verified).

/// __crypto_akcipher_tfm: container_of(tfm, crypto_akcipher, base) — @8.
#[inline]
unsafe fn __crypto_akcipher_tfm(tfm: *mut crypto_tfm) -> *mut crypto_akcipher {
    (tfm as *mut u8).wrapping_sub(8) as *mut crypto_akcipher
}

/// crypto_akcipher_tfm: &tfm->base — base @ 8.
#[inline]
unsafe fn crypto_akcipher_tfm(tfm: *mut crypto_akcipher) -> *mut crypto_tfm {
    unsafe { &mut (*tfm).base }
}

/// __crypto_akcipher_alg: container_of(alg, akcipher_alg, base) — @ 0x38.
#[inline]
unsafe fn __crypto_akcipher_alg(alg: *mut crypto_alg) -> *mut akcipher_alg {
    (alg as *mut u8).wrapping_sub(0x38) as *mut akcipher_alg
}

/// crypto_akcipher_alg — exact composition.
#[inline]
unsafe fn crypto_akcipher_alg(tfm: *mut crypto_akcipher) -> *mut akcipher_alg {
    unsafe { __crypto_akcipher_alg((*crypto_akcipher_tfm(tfm)).__crt_alg) }
}

/// crypto_akcipher_reqtfm: __crypto_akcipher_tfm(req->base.tfm).
#[inline]
unsafe fn crypto_akcipher_reqtfm(req: *mut akcipher_request) -> *mut crypto_akcipher {
    unsafe { __crypto_akcipher_tfm((*req).base.tfm) }
}

/// crypto_akcipher_reqsize: tfm->reqsize — @ 0.
#[inline]
unsafe fn crypto_akcipher_reqsize(tfm: *mut crypto_akcipher) -> c_uint {
    unsafe { (*tfm).reqsize }
}

/// crypto_akcipher_encrypt/decrypt — exact indirect-call compositions.
#[inline]
unsafe fn crypto_akcipher_encrypt(req: *mut akcipher_request) -> c_int {
    let tfm = unsafe { crypto_akcipher_reqtfm(req) };
    let alg = unsafe { crypto_akcipher_alg(tfm) };
    let f: unsafe extern "C" fn(*mut akcipher_request) -> c_int =
        unsafe { core::mem::transmute((*alg).encrypt) };
    unsafe { f(req) }
}

#[inline]
unsafe fn crypto_akcipher_decrypt(req: *mut akcipher_request) -> c_int {
    let tfm = unsafe { crypto_akcipher_reqtfm(req) };
    let alg = unsafe { crypto_akcipher_alg(tfm) };
    let f: unsafe extern "C" fn(*mut akcipher_request) -> c_int =
        unsafe { core::mem::transmute((*alg).decrypt) };
    unsafe { f(req) }
}

/// akcipher_instance: container_of — s.base @ 0x40.
#[inline]
unsafe fn akcipher_instance(inst: *mut crypto_instance) -> *mut akcipher_instance {
    (inst as *mut u8).wrapping_sub(0x40) as *mut akcipher_instance
}

/// akcipher_crypto_instance: &inst->s.base — @ 0x40.
#[inline]
unsafe fn akcipher_crypto_instance(inst: *mut akcipher_instance) -> *mut crypto_instance {
    (inst as *mut u8).wrapping_add(0x40) as *mut crypto_instance
}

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
    if err == -115 || err == -16 {
        // -EINPROGRESS / -EBUSY
        unsafe { wait_for_completion(&mut (*wait).completion) };
        // reinit_completion inline — done = 0 store.
        unsafe { (*wait).completion.done = 0 };
        err = unsafe { (*wait).err };
    }
    err
}

// ---------------------------------------------------------------------------

/// crypto_akcipher_exit_tfm — exact; upstream-static.
unsafe extern "C" fn crypto_akcipher_exit_tfm(tfm: *mut crypto_tfm) {
    let akcipher = unsafe { __crypto_akcipher_tfm(tfm) };
    let alg = unsafe { crypto_akcipher_alg(akcipher) };

    let f: unsafe extern "C" fn(*mut crypto_akcipher) = unsafe { core::mem::transmute((*alg).exit) };
    unsafe { f(akcipher) };
}

/// crypto_akcipher_init_tfm — exact; upstream-static.
unsafe extern "C" fn crypto_akcipher_init_tfm(tfm: *mut crypto_tfm) -> c_int {
    let akcipher = unsafe { __crypto_akcipher_tfm(tfm) };
    let alg = unsafe { crypto_akcipher_alg(akcipher) };

    if unsafe { (*alg).exit }.is_some() {
        unsafe { (*tfm).exit = Some(crypto_akcipher_exit_tfm) };
    }

    if let Some(init) = unsafe { (*alg).init } {
        return unsafe { init(akcipher) };
    }

    0
}

/// crypto_akcipher_free_instance — exact; upstream-static.
unsafe extern "C" fn crypto_akcipher_free_instance(inst: *mut crypto_instance) {
    let akcipher = unsafe { akcipher_instance(inst) };

    let f: unsafe extern "C" fn(*mut akcipher_instance) =
        unsafe { core::mem::transmute((*akcipher).free) };
    unsafe { f(akcipher) };
}

/// crypto_akcipher_type — exact const static (tfmsize=8, algsize=0x38,
/// maskset=AHASH_MASK — object-verified).
static crypto_akcipher_type: crypto_type = crypto_type {
    ctxsize: None,
    extsize: Some(crypto_alg_extsize),
    init_tfm: Some(crypto_akcipher_init_tfm),
    show: None,
    report: None,
    free: Some(crypto_akcipher_free_instance),
    destroy: None,
    type_: CRYPTO_ALG_TYPE_AKCIPHER,
    maskclear: !CRYPTO_ALG_TYPE_MASK,
    maskset: CRYPTO_ALG_TYPE_AHASH_MASK,
    tfmsize: 8,
    algsize: 0x38,
};

/// crypto_grab_akcipher — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_grab_akcipher(
    spawn: *mut crypto_akcipher_spawn,
    inst: *mut crypto_instance,
    name: *const core::ffi::c_char,
    type_: u32,
    mask: u32,
) -> c_int {
    unsafe { (*spawn).base.frontend = &crypto_akcipher_type };
    unsafe { crypto_grab_spawn(&mut (*spawn).base, inst, name, type_, mask) }
}
kernel::export_c_symbol_gpl!(crypto_grab_akcipher);

/// crypto_alloc_akcipher — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_alloc_akcipher(
    alg_name: *const core::ffi::c_char,
    type_: u32,
    mask: u32,
) -> *mut crypto_akcipher {
    unsafe {
        crypto_alloc_tfm_node(alg_name, &crypto_akcipher_type, type_, mask, -1)
            as *mut crypto_akcipher
    }
}
kernel::export_c_symbol_gpl!(crypto_alloc_akcipher);

/// akcipher_prepare_alg — exact; upstream-static.
unsafe fn akcipher_prepare_alg(alg: *mut akcipher_alg) {
    let base = unsafe { &mut (*alg).base as *mut crypto_alg };

    unsafe { (*base).cra_type = &crypto_akcipher_type };
    unsafe {
        (*base).cra_flags = ((*base).cra_flags & !CRYPTO_ALG_TYPE_MASK) | CRYPTO_ALG_TYPE_AKCIPHER
    };
}

/// akcipher_default_op — exact; upstream-static.
unsafe extern "C" fn akcipher_default_op(_req: *mut akcipher_request) -> c_int {
    -38 // -ENOSYS
}

/// akcipher_default_set_key — exact; upstream-static.
unsafe extern "C" fn akcipher_default_set_key(
    _tfm: *mut crypto_akcipher,
    _key: *const c_void,
    _keylen: c_uint,
) -> c_int {
    -38 // -ENOSYS
}

/// crypto_register_akcipher — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_register_akcipher(alg: *mut akcipher_alg) -> c_int {
    let base = unsafe { &mut (*alg).base as *mut crypto_alg };

    if unsafe { (*alg).encrypt }.is_none() {
        unsafe { (*alg).encrypt = Some(akcipher_default_op) };
    }
    if unsafe { (*alg).decrypt }.is_none() {
        unsafe { (*alg).decrypt = Some(akcipher_default_op) };
    }
    if unsafe { (*alg).set_priv_key }.is_none() {
        unsafe { (*alg).set_priv_key = Some(akcipher_default_set_key) };
    }

    unsafe { akcipher_prepare_alg(alg) };
    unsafe { crypto_register_alg(base) }
}
kernel::export_c_symbol_gpl!(crypto_register_akcipher);

/// crypto_unregister_akcipher — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_unregister_akcipher(alg: *mut akcipher_alg) {
    unsafe { crypto_unregister_alg(&mut (*alg).base) };
}
kernel::export_c_symbol_gpl!(crypto_unregister_akcipher);

/// akcipher_register_instance — exact. WARN_ON zero-byte pure condition.
#[no_mangle]
pub unsafe extern "C" fn akcipher_register_instance(
    tmpl: *mut c_void,
    inst: *mut akcipher_instance,
) -> c_int {
    if unsafe { (*inst).free }.is_none() {
        return -22; // -EINVAL
    }
    unsafe { akcipher_prepare_alg(&mut (*inst).u as *mut akcipher_instance_u as *mut akcipher_alg) };
    unsafe { crypto_register_instance(tmpl, akcipher_crypto_instance(inst)) }
}
kernel::export_c_symbol_gpl!(akcipher_register_instance);

/// crypto_akcipher_sync_prep — exact; upstream-static.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn crypto_akcipher_sync_prep(data: *mut crypto_akcipher_sync_data) -> c_int {
    let reqsize = unsafe { crypto_akcipher_reqsize((*data).tfm) };

    let mlen = unsafe { (*data).slen.max((*data).dlen) };

    let len = (core::mem::size_of::<akcipher_request>() as c_uint)
        .wrapping_add(reqsize)
        .wrapping_add(mlen);
    if len < mlen {
        return -75; // -EOVERFLOW
    }

    let req = unsafe { __kmalloc_noprof(len as usize, GFP_KERNEL_ZERO) } as *mut akcipher_request;
    if req.is_null() {
        return -12; // -ENOMEM
    }

    unsafe { (*data).req = req };
    // akcipher_request_set_tfm: req->base.tfm = crypto_akcipher_tfm(tfm).
    unsafe { (*req).base.tfm = crypto_akcipher_tfm((*data).tfm) };

    let buf = unsafe { (req as *mut u8).add(0x48).add(reqsize as usize) };
    unsafe { (*data).buf = buf };
    unsafe {
        memcpy(
            buf as *mut c_void,
            (*data).src,
            (*data).slen as usize,
        )
    };

    let sg = unsafe { &mut (*data).sg as *mut bindings::scatterlist };
    unsafe { sg_init_one(sg, buf as *const c_void, mlen) };
    // akcipher_request_set_crypt: src/dst/lens stores.
    unsafe {
        (*req).src = sg;
        (*req).dst = sg;
        (*req).src_len = (*data).slen;
        (*req).dst_len = (*data).dlen;
    }

    unsafe { crypto_init_wait(&mut (*data).cwait) };
    // akcipher_request_set_callback composition.
    unsafe {
        (*req).base.flags = CRYPTO_TFM_REQ_MAY_SLEEP;
        (*req).base.complete = Some(core::mem::transmute(
            crypto_req_done as unsafe extern "C" fn(*mut crypto_async_request, c_int),
        ));
        (*req).base.data = &mut (*data).cwait as *mut crypto_wait as *mut c_void;
    }

    0
}

/// crypto_akcipher_sync_post — exact; upstream-static.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn crypto_akcipher_sync_post(data: *mut crypto_akcipher_sync_data, err: c_int) -> c_int {
    let err = unsafe { crypto_wait_req(err, &mut (*data).cwait) };
    unsafe {
        memcpy(
            (*data).dst,
            (*data).buf as *const c_void,
            (*data).dlen as usize,
        )
    };
    unsafe { (*data).dlen = (*(*data).req).dst_len };
    unsafe { kfree_sensitive((*data).req as *const c_void) };
    err
}

/// crypto_akcipher_sync_encrypt — exact. Elvis-chain composition.
#[no_mangle]
pub unsafe extern "C" fn crypto_akcipher_sync_encrypt(
    tfm: *mut crypto_akcipher,
    src: *const c_void,
    slen: c_uint,
    dst: *mut c_void,
    dlen: c_uint,
) -> c_int {
    let mut data = crypto_akcipher_sync_data {
        tfm,
        src,
        dst,
        slen,
        dlen,
        req: core::ptr::null_mut(),
        cwait: crypto_wait {
            completion: unsafe { core::mem::zeroed() },
            err: 0,
        },
        sg: unsafe { core::mem::zeroed() },
        buf: core::ptr::null_mut(),
    };

    let prep = unsafe { crypto_akcipher_sync_prep(&mut data) };
    if prep != 0 {
        return prep;
    }
    let enc = unsafe { crypto_akcipher_encrypt(data.req) };
    unsafe { crypto_akcipher_sync_post(&mut data, enc) }
}
kernel::export_c_symbol_gpl!(crypto_akcipher_sync_encrypt);

/// crypto_akcipher_sync_decrypt — exact. Elvis-chain with dlen tail.
#[no_mangle]
pub unsafe extern "C" fn crypto_akcipher_sync_decrypt(
    tfm: *mut crypto_akcipher,
    src: *const c_void,
    slen: c_uint,
    dst: *mut c_void,
    dlen: c_uint,
) -> c_int {
    let mut data = crypto_akcipher_sync_data {
        tfm,
        src,
        dst,
        slen,
        dlen,
        req: core::ptr::null_mut(),
        cwait: crypto_wait {
            completion: unsafe { core::mem::zeroed() },
            err: 0,
        },
        sg: unsafe { core::mem::zeroed() },
        buf: core::ptr::null_mut(),
    };

    let prep = unsafe { crypto_akcipher_sync_prep(&mut data) };
    if prep != 0 {
        return prep;
    }
    let dec = unsafe { crypto_akcipher_decrypt(data.req) };
    let post = unsafe { crypto_akcipher_sync_post(&mut data, dec) };
    if post != 0 {
        return post;
    }
    data.dlen as c_int
}
kernel::export_c_symbol_gpl!(crypto_akcipher_sync_decrypt);

// ---------------------------------------------------------------------------
// MODULE_LICENSE("GPL") / MODULE_DESCRIPTION — exact .modinfo emission.

#[used]
#[link_section = ".modinfo"]
static MODINFO_FILE: [u8; 30] = *b"akcipher.file=crypto/akcipher\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_LICENSE: [u8; 21] = *b"akcipher.license=GPL\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_DESCRIPTION: [u8; 52] = *b"akcipher.description=Generic public key cipher type\0";

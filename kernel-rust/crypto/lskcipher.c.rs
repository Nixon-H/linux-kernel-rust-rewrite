// SPDX-License-Identifier: GPL-2.0-or-later
//! crypto/lskcipher.c — exact Rust transcription (batch 0231).
//!
//! Linear symmetric key cipher operations — the type-registration hub
//! consumed by the already-migrated template family (ecb/cbc/algboss):
//! lskcipher_alloc_instance_simple, lskcipher_register_instance,
//! crypto_lskcipher_encrypt/decrypt become Rust-to-Rust on migration.
//!
//! Composition resolutions documented per-section in evidence.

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
    fn crypto_register_template(tmpl: *mut crypto_template) -> c_int;
    fn crypto_unregister_template(tmpl: *mut crypto_template);
    fn crypto_spawn_tfm(spawn: *mut crypto_spawn, type_: u32, mask: u32) -> *mut crypto_tfm;
    fn kfree(p: *const c_void);
}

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
// externs — crypto core now Rust-to-Rust (api.c/algapi migrations), string
// and walk machinery extern.

extern "C" {
    fn crypto_alg_extsize(alg: *mut crypto_alg) -> c_uint;
    fn crypto_alloc_tfm_node(alg_name: *const core::ffi::c_char, frontend: *const c_void, type_: u32, mask: u32, node: c_int) -> *mut c_void;
    fn crypto_create_tfm_node(alg: *mut crypto_alg, frontend: *const c_void, node: c_int) -> *mut c_void;
    fn __crypto_inst_setname(inst: *mut crypto_instance, name: *const core::ffi::c_char, driver: *const core::ffi::c_char, alg: *mut crypto_alg) -> c_int;
    fn crypto_mod_get(alg: *mut crypto_alg) -> c_int;
    fn crypto_mod_put(alg: *mut crypto_alg);
    fn crypto_register_alg(alg: *mut crypto_alg) -> c_int;
    fn crypto_register_instance(tmpl: *mut crypto_template, inst: *mut crypto_instance) -> c_int;
    fn crypto_spawn_tfm2(spawn: *mut crypto_spawn) -> *mut c_void;
    fn crypto_unregister_alg(alg: *mut crypto_alg) -> c_int;
    fn kfree_sensitive(p: *const c_void);
    fn __kmalloc_noprof(size: usize, flags: c_uint) -> *mut c_void;
    fn memcpy(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void;
    fn memcmp(a: *const c_void, b: *const c_void, n: usize) -> c_int;
    fn sized_strscpy(dst: *mut core::ffi::c_char, src: *const core::ffi::c_char, count: usize) -> c_int;
    fn skcipher_prepare_alg_common(alg: *mut c_void) -> c_int;
    fn skcipher_walk_done(walk: *mut skcipher_walk, err: c_int) -> c_int;
    fn skcipher_walk_virt(walk: *mut skcipher_walk, req: *mut c_void, atomic: bool) -> c_int;
    fn snprintf(buf: *mut core::ffi::c_char, size: usize, fmt: *const core::ffi::c_char, ...) -> c_int;
    fn strcmp(a: *const core::ffi::c_char, b: *const core::ffi::c_char) -> c_int;
}

// ---------------------------------------------------------------------------
// constants + inline accessors — lskcipher_alg layout: 5 fn ptrs (0x28)
// then skcipher_alg_common co — min_keysize@0x28 max@0x2c ivsize@0x30
// chunksize@0x34 statesize@0x38 pad base@0x40 — object+probe cross-verified.

const ENOMEM: c_int = 12;
const EINVAL: c_int = 22;
const ENOENT: c_int = 2;
const ENAMETOOLONG: c_int = 36;
const ELOOP: c_int = 40;
const EAGAIN: c_int = 11;
const CRYPTO_ALG_INSTANCE: u32 = 0x800;
const CRYPTO_TFM_REQ_MAY_SLEEP: u32 = 0x00000200;
const CRYPTO_SKCIPHER_REQ_CONT: u32 = 0x00000001;
const CRYPTO_SKCIPHER_REQ_NOTFINAL: u32 = 0x00000002;
const CRYPTO_LSKCIPHER_FLAG_FINAL: u32 = 0x2;
const CRYPTO_LSKCIPHER_FLAG_CONT: u32 = 0x1;
const GFP_ATOMIC: c_uint = 0x820;
const PAGE_SIZE: usize = 0x1000;
const MAX_CIPHER_BLOCKSIZE: usize = 16;
const CRYPTO_MAX_ALG_NAME: usize = 128;

const NUMA_NO_NODE: c_int = -1;
const EINPROGRESS: c_int = 115;


// ---------------------------------------------------------------------------
// lskcipher-specific layouts — exact upstream struct skcipher_walk
// (include/crypto/internal/skcipher.h), probe-cross-verified:
// size 0x70 src@0 dst@0x18 nbytes@0x30 total@0x34 iv@0x50.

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

impl skcipher_walk {
    pub const fn zeroed() -> Self {
        skcipher_walk {
            src: walk_src {
                virt: walk_virt {
                    addr: core::ptr::null(),
                },
                _pad: [0; 0x10],
            },
            dst: walk_dst {
                virt: walk_virt_mut {
                    addr: core::ptr::null_mut(),
                },
                _pad: [0; 0x10],
            },
            nbytes: 0,
            total: 0,
            page: core::ptr::null_mut(),
            buffer: core::ptr::null_mut(),
            oiv: core::ptr::null_mut(),
            iv: core::ptr::null_mut(),
            ivsize: 0,
            flags: 0,
            blocksize: 0,
            stride: 0,
            alignmask: 0,
        }
    }
}


// ---------------------------------------------------------------------------
// inline accessor layer — exact upstream compositions.
// co fields relative to lskcipher_alg: min_keysize@0x28 max@0x2c
// ivsize@0x30 chunksize@0x34 statesize@0x38 base@0x40.

/// crypto_lskcipher_alg — banked container composition (ecb batch):
// container_of(crt_alg, lskcipher_alg, co.base) — subtract 0x40.
// NOTE: base mirror layout — crypto_lskcipher_alg is already defined in
// the shared infra section.

#[inline]
unsafe fn lsk_alg_co_field_u32(tfm: *mut crypto_lskcipher, off: usize) -> c_uint {
    let alg = unsafe { crypto_lskcipher_alg(tfm) };
    unsafe { *((alg as *const u8).add(off) as *const c_uint) }
}

/// crypto_lskcipher_ivsize — co.ivsize at alg+0x30.
#[inline]
unsafe fn crypto_lskcipher_ivsize(tfm: *mut crypto_lskcipher) -> c_uint {
    unsafe { lsk_alg_co_field_u32(tfm, 0x30) }
}

/// crypto_lskcipher_chunksize — co.chunksize at alg+0x34.
#[inline]
unsafe fn crypto_lskcipher_chunksize(tfm: *mut crypto_lskcipher) -> c_uint {
    unsafe { lsk_alg_co_field_u32(tfm, 0x34) }
}

/// crypto_lskcipher_statesize — co.statesize at alg+0x38.
#[inline]
unsafe fn crypto_lskcipher_statesize(tfm: *mut crypto_lskcipher) -> c_uint {
    unsafe { lsk_alg_co_field_u32(tfm, 0x38) }
}

/// crypto_lskcipher_blocksize — crypto_tfm_alg_blocksize composition:
// crt_alg cra_blocksize at alg+0x24 (raw crt_alg, not container-adjusted).
#[inline]
unsafe fn crypto_lskcipher_blocksize(tfm: *mut crypto_lskcipher) -> c_uint {
    let base = tfm as *mut crypto_tfm;
    unsafe { (*(*base).__crt_alg).cra_blocksize }
}

/// crypto_lskcipher_alignmask — crt_alg cra_alignmask at alg+0x2c.
#[inline]
unsafe fn crypto_lskcipher_alignmask(tfm: *mut crypto_lskcipher) -> usize {
    let base = tfm as *mut crypto_tfm;
    unsafe { (*(*base).__crt_alg).cra_alignmask as usize }
}

/// flags accessors — crt_flags at tfm+0 exact upstream compositions.
// (get_flags banked in the shared infra section.)
#[inline]
unsafe fn crypto_lskcipher_clear_flags(tfm: *mut crypto_lskcipher, flags: u32) {
    let base = tfm as *mut crypto_tfm;
    unsafe { (*base).crt_flags &= !flags };
}

#[inline]
unsafe fn crypto_lskcipher_set_flags(tfm: *mut crypto_lskcipher, flags: u32) {
    let base = tfm as *mut crypto_tfm;
    unsafe { (*base).crt_flags |= flags };
}


/// __crypto_lskcipher_alg — container_of(alg, lskcipher_alg, co.base):
// subtract 0x40 from a raw crypto_alg pointer.
#[inline]
unsafe fn __crypto_lskcipher_alg(alg: *mut crypto_alg) -> *mut lskcipher_alg {
    (alg as *mut u8).wrapping_sub(0x40) as *mut lskcipher_alg
}


// ---------------------------------------------------------------------------
// lskcipher_setkey_unaligned — exact upstream: dynamic-size kmalloc
// composition (__kmalloc_noprof — banked cipher.c batch), ALIGN
// arithmetic, kfree_sensitive.

unsafe fn lskcipher_setkey_unaligned(
    tfm: *mut crypto_lskcipher,
    key: *const u8,
    keylen: c_uint,
) -> c_int {
    let alignmask = unsafe { crypto_lskcipher_alignmask(tfm) };
    let cipher = unsafe { crypto_lskcipher_alg(tfm) };
    let absize = (keylen as usize).wrapping_add(alignmask);

    let buffer = unsafe { __kmalloc_noprof(absize, GFP_ATOMIC) } as *mut u8;
    if buffer.is_null() {
        return -ENOMEM;
    }

    let alignbuffer = ((buffer as usize)
        .wrapping_add(alignmask)
        & !(alignmask)) as *mut u8;
    unsafe {
        memcpy(alignbuffer as *mut c_void, key as *const c_void, keylen as usize);
        let setkey: unsafe extern "C" fn(*mut crypto_lskcipher, *const u8, c_uint) -> c_int =
            core::mem::transmute((*cipher).setkey);
        let ret = setkey(tfm, alignbuffer, keylen);
        kfree_sensitive(buffer as *const c_void);
        ret
    }
}

/// crypto_lskcipher_setkey — exact upstream: keysize range check then
// alignment dispatch. Object-verified: min/max reads at -0x18/-0x14
// relative to the unadjusted crt_alg pointer (= alg+0x28/+0x2c).
#[no_mangle]
pub unsafe extern "C" fn crypto_lskcipher_setkey(
    tfm: *mut crypto_lskcipher,
    key: *const u8,
    keylen: c_uint,
) -> c_int {
    let alignmask = unsafe { crypto_lskcipher_alignmask(tfm) };
    let cipher = unsafe { crypto_lskcipher_alg(tfm) };

    let min_keysize = unsafe { *((cipher as *const u8).add(0x28) as *const c_uint) };
    let max_keysize = unsafe { *((cipher as *const u8).add(0x2c) as *const c_uint) };
    if keylen < min_keysize || keylen > max_keysize {
        return -EINVAL;
    }

    if (key as usize) & alignmask != 0 {
        unsafe { lskcipher_setkey_unaligned(tfm, key, keylen) }
    } else {
        let setkey: unsafe extern "C" fn(*mut crypto_lskcipher, *const u8, c_uint) -> c_int =
            unsafe { core::mem::transmute((*cipher).setkey) };
        unsafe { setkey(tfm, key, keylen) }
    }
}


// ---------------------------------------------------------------------------
// crypto_lskcipher_crypt_unaligned — exact upstream PAGE_SIZE-buffer
// chunked walking loop with the iv/state preservation copies.

#[allow(non_camel_case_types)]
type crypt_fn = unsafe extern "C" fn(*mut crypto_lskcipher, *const u8, *mut u8, c_uint, *mut u8, u32) -> c_int;

unsafe fn crypto_lskcipher_crypt_unaligned(
    tfm: *mut crypto_lskcipher,
    mut src: *const u8,
    mut dst: *mut u8,
    mut len: c_uint,
    iv: *mut u8,
    crypt: crypt_fn,
) -> c_int {
    let statesize = unsafe { crypto_lskcipher_statesize(tfm) };
    let ivsize = unsafe { crypto_lskcipher_ivsize(tfm) };
    let bs = unsafe { crypto_lskcipher_blocksize(tfm) };
    let cs = unsafe { crypto_lskcipher_chunksize(tfm) };
    let mut flags: u32 = 0;

    // BUILD_BUG_ON compiles out — constants verified statically.
    let tiv = unsafe { __kmalloc_noprof(PAGE_SIZE, GFP_ATOMIC) } as *mut u8;
    if tiv.is_null() {
        return -ENOMEM;
    }

    unsafe {
        memcpy(
            tiv as *mut c_void,
            iv as *const c_void,
            (ivsize as usize).wrapping_add(statesize as usize),
        );
    }

    let p = unsafe { __kmalloc_noprof(PAGE_SIZE, GFP_ATOMIC) } as *mut u8;
    let mut err: c_int = -ENOMEM;
    if p.is_null() {
        // out with err = -ENOMEM.
        unsafe {
            memcpy(
                iv as *mut c_void,
                tiv as *const c_void,
                (ivsize as usize).wrapping_add(statesize as usize),
            );
            kfree_sensitive(p as *const c_void);
            kfree_sensitive(tiv as *const c_void);
        }
        return err;
    }

    while len >= bs {
        let mut chunk = if (PAGE_SIZE as c_uint) < len { PAGE_SIZE as c_uint } else { len };

        if chunk > cs {
            chunk &= !(cs.wrapping_sub(1));
        }
        if chunk == len {
            flags |= CRYPTO_LSKCIPHER_FLAG_FINAL;
        }

        unsafe {
            memcpy(p as *mut c_void, src as *const c_void, chunk as usize);
        }
        err = unsafe { crypt(tfm, p, p, chunk, tiv, flags) };
        if err != 0 {
            unsafe {
                memcpy(
                    iv as *mut c_void,
                    tiv as *const c_void,
                    (ivsize as usize).wrapping_add(statesize as usize),
                );
                kfree_sensitive(p as *const c_void);
                kfree_sensitive(tiv as *const c_void);
            }
            return err;
        }

        unsafe {
            memcpy(dst as *mut c_void, p as *const c_void, chunk as usize);
        }
        flags |= CRYPTO_LSKCIPHER_FLAG_CONT;
        src = unsafe { src.add(chunk as usize) };
        dst = unsafe { dst.add(chunk as usize) };
        len = len.wrapping_sub(chunk);
    }

    err = if len != 0 { -EINVAL } else { 0 };

    unsafe {
        memcpy(
            iv as *mut c_void,
            tiv as *const c_void,
            (ivsize as usize).wrapping_add(statesize as usize),
        );
        kfree_sensitive(p as *const c_void);
        kfree_sensitive(tiv as *const c_void);
    }
    err
}

/// crypto_lskcipher_crypt — exact upstream: alignment dispatch then
// FINAL-flag direct call.
#[inline]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn crypto_lskcipher_crypt(
    tfm: *mut crypto_lskcipher,
    src: *const u8,
    dst: *mut u8,
    len: c_uint,
    iv: *mut u8,
    crypt: crypt_fn,
) -> c_int {
    let alignmask = unsafe { crypto_lskcipher_alignmask(tfm) };

    if ((src as usize) | (dst as usize) | (iv as usize)) & alignmask != 0 {
        return unsafe { crypto_lskcipher_crypt_unaligned(tfm, src, dst, len, iv, crypt) };
    }

    unsafe { crypt(tfm, src, dst, len, iv, CRYPTO_LSKCIPHER_FLAG_FINAL) }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_lskcipher_encrypt(
    tfm: *mut crypto_lskcipher,
    src: *const u8,
    dst: *mut u8,
    len: c_uint,
    iv: *mut u8,
) -> c_int {
    let alg = unsafe { crypto_lskcipher_alg(tfm) };
    let encrypt: crypt_fn = unsafe { core::mem::transmute((*alg).encrypt) };
    unsafe { crypto_lskcipher_crypt(tfm, src, dst, len, iv, encrypt) }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_lskcipher_decrypt(
    tfm: *mut crypto_lskcipher,
    src: *const u8,
    dst: *mut u8,
    len: c_uint,
    iv: *mut u8,
) -> c_int {
    let alg = unsafe { crypto_lskcipher_alg(tfm) };
    let decrypt: crypt_fn = unsafe { core::mem::transmute((*alg).decrypt) };
    unsafe { crypto_lskcipher_crypt(tfm, src, dst, len, iv, decrypt) }
}


// ---------------------------------------------------------------------------
// sg machinery — object-verified compositions:
// req->base.tfm at req+0x40, base.flags at req+0x48, sizeof(req) 0x50,
// skcipher ctx = *(tfm+0x20), ivsize via crt_alg -0x10 negative-offset
// idiom, walk field offsets probe+object cross-confirmed.

/// crypto_skcipher_reqtfm — container_of(req->base.tfm, crypto_skcipher,
// base) with base@0x8 — subtracts 0x8; used only for ctx arithmetic which
// LLVM fuses — kept exact.
#[inline]
unsafe fn skcipher_reqtfm(req: *mut c_void) -> *mut crypto_tfm {
    // base.tfm at req+0x40 — object-verified.
    unsafe { *((req as *mut u8).add(0x40) as *mut *mut crypto_tfm) }
}

/// crypto_skcipher_ctx — crypto_tfm_ctx composition: ctx area at tfm+0x20.
// The lskcipher** indirection: first ctx word holds the lskcipher tfm.
#[inline]
unsafe fn skcipher_lskcipher_ctx_tfm(req: *mut c_void) -> *mut crypto_lskcipher {
    let tfm = unsafe { skcipher_reqtfm(req) };
    let ctx = unsafe { (tfm as *mut u8).add(0x20) as *mut *mut crypto_lskcipher };
    unsafe { *ctx }
}

/// skcipher_request_ctx — req->__ctx at req+sizeof(req) = req+0x50 —
// object-verified constant.
#[inline]
unsafe fn skcipher_request_ctx(req: *mut c_void) -> *mut u8 {
    unsafe { (req as *mut u8).add(0x50) }
}

/// crypto_skcipher_alignmask — crt_alg cra_alignmask at tfm->__crt_alg+0x2c.
#[inline]
unsafe fn skcipher_alignmask(tfm: *mut crypto_tfm) -> usize {
    unsafe { (*(*tfm).__crt_alg).cra_alignmask as usize }
}

/// crypto_lskcipher_crypt_sg — exact upstream walking loop.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn crypto_lskcipher_crypt_sg(req: *mut c_void, crypt: crypt_fn) -> c_int {
    let base_tfm = unsafe { skcipher_reqtfm(req) };
    let tfm = unsafe { skcipher_lskcipher_ctx_tfm(req) };
    let mut ivs = unsafe { skcipher_request_ctx(req) };
    let ivsize = unsafe { crypto_lskcipher_ivsize(tfm) };

    let alignmask = unsafe { skcipher_alignmask(base_tfm) };
    // PTR_ALIGN(ivs, alignmask + 1).
    ivs = ((ivs as usize).wrapping_add(alignmask) & !alignmask) as *mut u8;

    let req_iv = unsafe { *((req as *mut u8).add(0x8) as *mut *mut u8) };
    unsafe {
        memcpy(ivs as *mut c_void, req_iv as *const c_void, ivsize as usize);
    }

    let req_flags = unsafe { *((req as *mut u8).add(0x48) as *mut u32) };
    let mut flags: u32 = req_flags & CRYPTO_TFM_REQ_MAY_SLEEP;
    if req_flags & CRYPTO_SKCIPHER_REQ_CONT != 0 {
        flags |= CRYPTO_LSKCIPHER_FLAG_CONT;
    }
    if req_flags & CRYPTO_SKCIPHER_REQ_NOTFINAL == 0 {
        flags |= CRYPTO_LSKCIPHER_FLAG_FINAL;
    }

    let mut walk = skcipher_walk::zeroed();
    let mut err = unsafe { skcipher_walk_virt(&mut walk, req, false) };

    while walk.nbytes != 0 {
        let mut f = flags;
        if walk.nbytes != walk.total {
            f &= !CRYPTO_LSKCIPHER_FLAG_FINAL;
        }
        err = unsafe {
            crypt(
                tfm,
                walk.src.virt.addr,
                walk.dst.virt.addr,
                walk.nbytes,
                ivs,
                f,
            )
        };
        err = unsafe { skcipher_walk_done(&mut walk, err) };
        flags |= CRYPTO_LSKCIPHER_FLAG_CONT;
    }

    unsafe {
        memcpy(req_iv as *mut c_void, ivs as *const c_void, ivsize as usize);
    }
    err
}

#[no_mangle]
pub unsafe extern "C" fn crypto_lskcipher_encrypt_sg(req: *mut c_void) -> c_int {
    let tfm = unsafe { skcipher_lskcipher_ctx_tfm(req) };
    let alg = unsafe { crypto_lskcipher_alg(tfm) };
    let encrypt: crypt_fn = unsafe { core::mem::transmute((*alg).encrypt) };
    unsafe { crypto_lskcipher_crypt_sg(req, encrypt) }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_lskcipher_decrypt_sg(req: *mut c_void) -> c_int {
    let tfm = unsafe { skcipher_lskcipher_ctx_tfm(req) };
    let alg = unsafe { crypto_lskcipher_alg(tfm) };
    let decrypt: crypt_fn = unsafe { core::mem::transmute((*alg).decrypt) };
    unsafe { crypto_lskcipher_crypt_sg(req, decrypt) }
}


// ---------------------------------------------------------------------------
// tfm machinery — exact upstream compositions.
// crypto_tfm_ctx = tfm->__crt_ctx array head at tfm+0x20.
// crypto_lskcipher = { crypto_tfm base } — cast is identity, tfmsize 0.
// OBJECT-VERIFIED: free_instance subtracts 0x48 (free@0, union@0x8,
// head 0x40 → s.base@0x48); exit chain reads alg->exit at crt-0x20
// (negative-offset co.base idiom).

/// crypto_lskcipher_exit_tfm — plain exit chaining alg->exit.
unsafe extern "C" fn crypto_lskcipher_exit_tfm(tfm: *mut crypto_tfm) {
    let skcipher = tfm as *mut crypto_lskcipher;
    let alg = unsafe { crypto_lskcipher_alg(skcipher) };
    let exit: unsafe extern "C" fn(*mut crypto_lskcipher) =
        unsafe { core::mem::transmute((*alg).exit) };
    unsafe { exit(skcipher) };
}

/// crypto_lskcipher_init_tfm — conditional exit install + init chain.
unsafe extern "C" fn crypto_lskcipher_init_tfm(tfm: *mut crypto_tfm) -> c_int {
    let skcipher = tfm as *mut crypto_lskcipher;
    let alg = unsafe { crypto_lskcipher_alg(skcipher) };

    if unsafe { (*alg).exit.is_some() } {
        unsafe { (*tfm).exit = Some(crypto_lskcipher_exit_tfm) };
    }
    if unsafe { (*alg).init.is_some() } {
        let init: unsafe extern "C" fn(*mut crypto_lskcipher) -> c_int =
            unsafe { core::mem::transmute((*alg).init) };
        return unsafe { init(skcipher) };
    }
    0
}

/// crypto_lskcipher_free_instance — object-verified arithmetic: the
// lskcipher_instance is inst-0x48, free pointer at its head.
unsafe extern "C" fn crypto_lskcipher_free_instance(inst: *mut crypto_instance) {
    let skcipher = (inst as *mut u8).wrapping_sub(0x48);
    let free_fn = unsafe { *(skcipher as *mut *mut c_void) };
    let f: unsafe extern "C" fn(*mut c_void) = unsafe { core::mem::transmute(free_fn) };
    unsafe { f(skcipher as *mut c_void) };
}

/// crypto_lskcipher_exit_tfm_sg — crypto_free_lskcipher composition:
// crypto_destroy_tfm(*ctx, lskcipher_tfm) — ctx head at tfm+0x20.
unsafe extern "C" fn crypto_lskcipher_exit_tfm_sg(tfm: *mut crypto_tfm) {
    let ctx = unsafe { (tfm as *mut u8).add(0x20) as *mut *mut crypto_lskcipher };
    let lsk = unsafe { *ctx };
    unsafe { crypto_destroy_tfm(lsk as *mut c_void, lsk as *mut crypto_tfm) };
}

/// crypto_init_lskcipher_ops_sg — exact upstream: mod_get/create_tfm/
// mod_put error chain, ctx store, exit install.
#[no_mangle]
pub unsafe extern "C" fn crypto_init_lskcipher_ops_sg(tfm: *mut crypto_tfm) -> c_int {
    let ctx = unsafe { (tfm as *mut u8).add(0x20) as *mut *mut crypto_lskcipher };
    let calg = unsafe { (*tfm).__crt_alg };

    if unsafe { crypto_mod_get(calg) } == 0 {
        return -EAGAIN;
    }

    let skcipher = unsafe {
        crypto_create_tfm_node(
            calg,
            &crypto_lskcipher_type as *const crypto_type as *const c_void,
            NUMA_NO_NODE,
        )
    } as *mut crypto_lskcipher;
    if is_err(skcipher as *const c_void) {
        unsafe { crypto_mod_put(calg) };
        return ptr_err(skcipher as *const c_void);
    }

    unsafe { *ctx = skcipher };
    unsafe { (*tfm).exit = Some(crypto_lskcipher_exit_tfm_sg) };
    0
}


// ---------------------------------------------------------------------------
// crypto_type static — banked family composition (aead/kpp/sig pattern).
// tfmsize = offsetof(crypto_lskcipher, base) = 0; algsize =
// offsetof(lskcipher_alg, co.base) = 0x40 — object-verified.
// CONFIG_PROC_FS/CRYPTO_USER compile-outs documented per precedent.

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

/// crypto_lskcipher_type — exact const static.
static crypto_lskcipher_type: crypto_type = crypto_type {
    ctxsize: None,
    extsize: Some(crypto_alg_extsize),
    init_tfm: Some(crypto_lskcipher_init_tfm),
    show: None,
    report: None,
    free: Some(crypto_lskcipher_free_instance),
    destroy: None,
    type_: CRYPTO_ALG_TYPE_LSKCIPHER,
    maskclear: !CRYPTO_ALG_TYPE_MASK,
    maskset: CRYPTO_ALG_TYPE_MASK,
    tfmsize: 0,
    algsize: 0x40,
};

// ---------------------------------------------------------------------------
// spawn/alloc/registration family — exact upstream compositions.
// crypto_create_tfm/alloc_tfm inline wrappers: NUMA_NO_NODE node argument.

/// crypto_grab_lskcipher — frontend install then crypto_grab_spawn chain.
#[no_mangle]
pub unsafe extern "C" fn crypto_grab_lskcipher(
    spawn: *mut crypto_spawn,
    inst: *mut crypto_instance,
    name: *const core::ffi::c_char,
    type_: u32,
    mask: u32,
) -> c_int {
    unsafe {
        (*spawn).frontend = &crypto_lskcipher_type as *const crypto_type as *const c_void;
        crypto_grab_spawn(spawn, inst, name, type_, mask)
    }
}

/// crypto_alloc_lskcipher — crypto_alloc_tfm inline composition.
#[no_mangle]
pub unsafe extern "C" fn crypto_alloc_lskcipher(
    alg_name: *const core::ffi::c_char,
    type_: u32,
    mask: u32,
) -> *mut crypto_lskcipher {
    unsafe {
        crypto_alloc_tfm_node(
            alg_name,
            &crypto_lskcipher_type as *const crypto_type as *const c_void,
            type_,
            mask,
            NUMA_NO_NODE,
        ) as *mut crypto_lskcipher
    }
}

/// lskcipher_prepare_alg — exact upstream: common prepare chain,
// power-of-two chunksize validation, cra_type install, flags OR.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn lskcipher_prepare_alg(alg: *mut lskcipher_alg) -> c_int {
    // co at alg+0x28; base = co.base at alg+0x40.
    let co = unsafe { (alg as *mut u8).add(0x28) } as *mut c_void;
    let base = unsafe { (alg as *mut u8).add(0x40) } as *mut crypto_alg;

    let err = unsafe { skcipher_prepare_alg_common(co) };
    if err != 0 {
        return err;
    }

    let chunksize = unsafe { *((alg as *mut u8).add(0x34) as *const c_uint) };
    if chunksize & chunksize.wrapping_sub(1) != 0 {
        return -EINVAL;
    }

    unsafe {
        (*base).cra_type = &crypto_lskcipher_type as *const crypto_type as *const c_void;
        (*base).cra_flags |= CRYPTO_ALG_TYPE_LSKCIPHER;
    }
    0
}

/// crypto_register_lskcipher — prepare chain then register at co.base.
#[no_mangle]
pub unsafe extern "C" fn crypto_register_lskcipher(alg: *mut lskcipher_alg) -> c_int {
    let base = unsafe { (alg as *mut u8).add(0x40) } as *mut crypto_alg;
    let err = unsafe { lskcipher_prepare_alg(alg) };
    if err != 0 {
        return err;
    }
    unsafe { crypto_register_alg(base) }
}

/// crypto_unregister_lskcipher — unregister at co.base.
#[no_mangle]
pub unsafe extern "C" fn crypto_unregister_lskcipher(alg: *mut lskcipher_alg) {
    let base = unsafe { (alg as *mut u8).add(0x40) } as *mut crypto_alg;
    unsafe { crypto_unregister_alg(base) };
}


// ---------------------------------------------------------------------------
// batch registration variants — exact upstream loops.
// sizeof(lskcipher_alg) = 0x1c8 — array stride object-verified below.

#[no_mangle]
pub unsafe extern "C" fn crypto_register_lskciphers(
    algs: *mut lskcipher_alg,
    count: c_int,
) -> c_int {
    let mut i: c_int = 0;
    while i < count {
        let ret = unsafe { crypto_register_lskcipher(algs.add(i as usize)) };
        if ret != 0 {
            unsafe { crypto_unregister_lskciphers(algs, i) };
            return ret;
        }
        i = i.wrapping_add(1);
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn crypto_unregister_lskciphers(
    algs: *mut lskcipher_alg,
    count: c_int,
) {
    let mut i: c_int = count.wrapping_sub(1);
    while i >= 0 {
        unsafe { crypto_unregister_lskcipher(algs.add(i as usize)) };
        i = i.wrapping_sub(1);
    }
}

// ---------------------------------------------------------------------------
// simple-instance family — exact upstream compositions.
// lskcipher_cipher_simple = *ctx; crypto_spawn_lskcipher =
// crypto_spawn_tfm2 chain; crypto_drop_lskcipher = crypto_drop_spawn.

/// lskcipher_setkey_simple — flags propagation then setkey chain.
unsafe extern "C" fn lskcipher_setkey_simple(
    tfm: *mut crypto_lskcipher,
    key: *const u8,
    keylen: c_uint,
) -> c_int {
    let ctx = unsafe { crypto_lskcipher_ctx(tfm) as *mut *mut crypto_lskcipher };
    let cipher = unsafe { *ctx };

    let f = unsafe { crypto_lskcipher_get_flags(tfm) } & CRYPTO_TFM_REQ_MASK;
    unsafe { crypto_lskcipher_clear_flags(cipher, CRYPTO_TFM_REQ_MASK) };
    unsafe { crypto_lskcipher_set_flags(cipher, f) };
    unsafe { crypto_lskcipher_setkey(cipher, key, keylen) }
}

/// crypto_spawn_lskcipher — crypto_spawn_tfm2 composition.
#[inline]
unsafe fn crypto_spawn_lskcipher(spawn: *mut crypto_spawn) -> *mut crypto_lskcipher {
    unsafe { crypto_spawn_tfm2(spawn) as *mut crypto_lskcipher }
}

/// lskcipher_init_tfm_simple — instance ctx spawn, spawn tfm, ctx store.
unsafe extern "C" fn lskcipher_init_tfm_simple(tfm: *mut crypto_lskcipher) -> c_int {
    let inst = unsafe { lskcipher_alg_instance(tfm) };
    let ctx = unsafe { crypto_lskcipher_ctx(tfm) as *mut *mut crypto_lskcipher };

    let cinst = unsafe { lskcipher_crypto_instance(inst) };
    let spawn = unsafe { crypto_instance_ctx(cinst) } as *mut crypto_spawn;
    let cipher = unsafe { crypto_spawn_lskcipher(spawn) };
    if is_err(cipher as *const c_void) {
        return ptr_err(cipher as *const c_void);
    }

    unsafe { *ctx = cipher };
    0
}

/// lskcipher_exit_tfm_simple — crypto_free_lskcipher composition.
unsafe extern "C" fn lskcipher_exit_tfm_simple(tfm: *mut crypto_lskcipher) {
    let ctx = unsafe { crypto_lskcipher_ctx(tfm) as *mut *mut crypto_lskcipher };
    let lsk = unsafe { *ctx };
    unsafe { crypto_destroy_tfm(lsk as *mut c_void, lsk as *mut crypto_tfm) };
}

/// lskcipher_free_instance_simple — drop spawn then kfree.
unsafe extern "C" fn lskcipher_free_instance_simple(inst: *mut lskcipher_instance) {
    let cinst = unsafe { lskcipher_crypto_instance(inst) };
    let spawn = unsafe { crypto_instance_ctx(cinst) } as *mut crypto_spawn;
    unsafe {
        crypto_drop_spawn(spawn);
        kfree(inst as *const c_void);
    }
}

/// lskcipher_register_instance — WARN_ON free check, prepare chain,
// register at s.base overlay.
#[no_mangle]
pub unsafe extern "C" fn lskcipher_register_instance(
    tmpl: *mut crypto_template,
    inst: *mut lskcipher_instance,
) -> c_int {
    // WARN_ON(!inst->free) — object-verified: compiles to a plain
    // conditional in this config (no warn emission).
    if unsafe { (*(inst as *mut *mut c_void)).is_null() } {
        return -EINVAL;
    }

    // inst->alg is the union overlay — alg at inst+0x8.
    let alg = unsafe { (inst as *mut u8).add(0x8) } as *mut lskcipher_alg;
    let err = unsafe { lskcipher_prepare_alg(alg) };
    if err != 0 {
        return err;
    }

    let cinst = unsafe { lskcipher_crypto_instance(inst) };
    unsafe { crypto_register_instance(tmpl, cinst) }
}


// ---------------------------------------------------------------------------
// lskcipher_alloc_instance_simple — exact upstream: attr check, spawn grab
// with the ecb() fallback, name rewriting, nested-instance rejection, and
// the default-property copies. Allocation object-verified: 0x218 bytes
// through the constant-size cache chain (C shim, banked composition).

extern "C" {
    fn rust_helper_kzalloc_lskcipher_instance() -> *mut c_void;
}

#[no_mangle]
pub unsafe extern "C" fn lskcipher_alloc_instance_simple(
    tmpl: *mut crypto_template,
    tb: *mut *mut c_void,
) -> *mut lskcipher_instance {
    let mut mask: u32 = 0;
    // upstream: char ecb_name[CRYPTO_MAX_ALG_NAME] — UNINITIALIZED stack;
    // only ecb_name[0] is written before the conditional snprintf fills.
    let mut ecb_name_uninit: core::mem::MaybeUninit<[core::ffi::c_char; CRYPTO_MAX_ALG_NAME]> =
        core::mem::MaybeUninit::uninit();
    let ecb_name = ecb_name_uninit.as_mut_ptr() as *mut core::ffi::c_char;

    let mut err = unsafe { crypto_check_attr_type(tb, CRYPTO_ALG_TYPE_LSKCIPHER, &mut mask) };
    if err != 0 {
        return err_ptr(err) as *mut lskcipher_instance;
    }

    let cipher_name = unsafe { crypto_attr_alg_name(*tb.add(1)) };
    if is_err(cipher_name as *const c_void) {
        return cipher_name as *mut lskcipher_instance;
    }

    let inst = unsafe { rust_helper_kzalloc_lskcipher_instance() } as *mut lskcipher_instance;
    if inst.is_null() {
        return err_ptr(-ENOMEM) as *mut lskcipher_instance;
    }

    let cinst = unsafe { lskcipher_crypto_instance(inst) };
    let spawn = unsafe { crypto_instance_ctx(cinst) } as *mut crypto_spawn;
    err = unsafe { crypto_grab_lskcipher(spawn, cinst, cipher_name, 0, mask) };

    unsafe { *ecb_name = 0 };
    if err == -ENOENT
        && unsafe { memcmp(
            (*tmpl).name.as_ptr() as *const c_void,
            b"ecb\0".as_ptr() as *const c_void,
            4,
        ) } != 0
    {
        err = -ENAMETOOLONG;
        if unsafe {
            snprintf(
                ecb_name,
                CRYPTO_MAX_ALG_NAME,
                b"ecb(%s)\0".as_ptr() as *const core::ffi::c_char,
                cipher_name,
            )
        } >= CRYPTO_MAX_ALG_NAME as c_int
        {
            unsafe { lskcipher_free_instance_simple(inst) };
            return err_ptr(err) as *mut lskcipher_instance;
        }

        err = unsafe { crypto_grab_lskcipher(spawn, cinst, ecb_name, 0, mask) };
    }

    if err != 0 {
        unsafe { lskcipher_free_instance_simple(inst) };
        return err_ptr(err) as *mut lskcipher_instance;
    }

    let cipher_alg = unsafe { crypto_lskcipher_spawn_alg(spawn as *mut c_void) };
    // cipher co.base = cipher_alg + 0x40.
    let cipher_base = unsafe { (cipher_alg as *mut u8).add(0x40) } as *mut crypto_alg;

    err = unsafe {
        __crypto_inst_setname(cinst, (*tmpl).name.as_ptr(), (*tmpl).name.as_ptr(), cipher_base)
    };
    if err != 0 {
        unsafe { lskcipher_free_instance_simple(inst) };
        return err_ptr(err) as *mut lskcipher_instance;
    }

    // inst alg overlay: alg at inst+0x8, co.base at alg+0x40 → inst+0x48;
    // cra_name at +0x3c, cra_driver_name at +0xbc — object-verified banked.
    let inst_alg_base = unsafe { (inst as *mut u8).add(0x48) } as *mut crypto_alg;

    if unsafe { *ecb_name } != 0 {
        err = -EINVAL;
        // strscpy 2-arg form compiles to sized_strscpy(dest, src, 128).
        let src_name = unsafe { (*cipher_base).cra_name.as_ptr().add(4) };
        let len = unsafe { sized_strscpy(ecb_name, src_name, CRYPTO_MAX_ALG_NAME) };
        if len < 2 {
            unsafe { lskcipher_free_instance_simple(inst) };
            return err_ptr(err) as *mut lskcipher_instance;
        }

        if unsafe { *ecb_name.add((len - 1) as usize) } != b')' as core::ffi::c_char {
            unsafe { lskcipher_free_instance_simple(inst) };
            return err_ptr(err) as *mut lskcipher_instance;
        }

        unsafe { *ecb_name.add((len - 1) as usize) = 0 };

        err = -ENAMETOOLONG;
        if unsafe {
            snprintf(
                (*inst_alg_base).cra_name.as_mut_ptr(),
                CRYPTO_MAX_ALG_NAME,
                b"%s(%s)\0".as_ptr() as *const core::ffi::c_char,
                (*tmpl).name.as_ptr(),
                ecb_name,
            )
        } >= CRYPTO_MAX_ALG_NAME as c_int
        {
            unsafe { lskcipher_free_instance_simple(inst) };
            return err_ptr(err) as *mut lskcipher_instance;
        }

        if unsafe { strcmp(ecb_name, cipher_name) } != 0
            && unsafe {
                snprintf(
                    (*inst_alg_base).cra_driver_name.as_mut_ptr(),
                    CRYPTO_MAX_ALG_NAME,
                    b"%s(%s)\0".as_ptr() as *const core::ffi::c_char,
                    (*tmpl).name.as_ptr(),
                    cipher_name,
                )
            } >= CRYPTO_MAX_ALG_NAME as c_int
        {
            unsafe { lskcipher_free_instance_simple(inst) };
            return err_ptr(err) as *mut lskcipher_instance;
        }
    } else {
        // Don't allow nesting.
        err = -ELOOP;
        if unsafe { (*cipher_base).cra_flags } & CRYPTO_ALG_INSTANCE != 0 {
            unsafe { lskcipher_free_instance_simple(inst) };
            return err_ptr(err) as *mut lskcipher_instance;
        }
    }

    err = -EINVAL;
    // cipher_alg->co.ivsize at cipher_alg+0x30.
    if unsafe { *((cipher_alg as *const u8).add(0x30) as *const c_uint) } != 0 {
        unsafe { lskcipher_free_instance_simple(inst) };
        return err_ptr(err) as *mut lskcipher_instance;
    }

    // inst->free at inst+0.
    unsafe { *(inst as *mut *mut c_void) = lskcipher_free_instance_simple as *mut c_void };

    // Default algorithm properties — inst alg at inst+0x8, co fields at
    // alg+0x28..; cipher alg reads at the same layout. Object-verified
    // offsets: blocksize +0x24 alignmask +0x2c priority +0x34 within
    // crypto_alg; co min/max/ivsize/statesize at alg+0x28/+0x2c/+0x30/+0x38.
    unsafe {
        let ia = (inst as *mut u8).add(0x48) as *mut crypto_alg; // inst co.base
        let ca = cipher_base;
        (*ia).cra_blocksize = (*ca).cra_blocksize;
        (*ia).cra_alignmask = (*ca).cra_alignmask;
        (*ia).cra_priority = (*ca).cra_priority;
        let inst_alg = (inst as *mut u8).add(0x8);
        *((inst_alg).add(0x28) as *mut c_uint) = *((cipher_alg as *const u8).add(0x28) as *const c_uint);
        *((inst_alg).add(0x2c) as *mut c_uint) = *((cipher_alg as *const u8).add(0x2c) as *const c_uint);
        *((inst_alg).add(0x30) as *mut c_uint) = (*ca).cra_blocksize;
        *((inst_alg).add(0x38) as *mut c_uint) = *((cipher_alg as *const u8).add(0x38) as *const c_uint);

        // cra_ctxsize = sizeof(struct crypto_lskcipher *) = 8.
        (*ia).cra_ctxsize = 8;

        // alg fn pointers at inst+0x8 layout: setkey@0x0 init@0x18 exit@0x20.
        let fns = (inst as *mut u8).add(0x8);
        *(fns as *mut *mut c_void) = lskcipher_setkey_simple as *mut c_void;
        *((fns).add(0x18) as *mut *mut c_void) = lskcipher_init_tfm_simple as *mut c_void;
        *((fns).add(0x20) as *mut *mut c_void) = lskcipher_exit_tfm_simple as *mut c_void;
    }

    inst
}


// ---------------------------------------------------------------------------
// exports — banked kernel-crate macro emits the .export_symbol section.
// Object-verified: pristine .export_symbol is 0xb0 = 11 entries exactly
// matching the 11 EXPORT_SYMBOL_GPL lines. encrypt_sg/decrypt_sg/
// init_lskcipher_ops_sg are global but NOT exported.

kernel::export_c_symbol_gpl!(crypto_lskcipher_setkey);
kernel::export_c_symbol_gpl!(crypto_lskcipher_encrypt);
kernel::export_c_symbol_gpl!(crypto_lskcipher_decrypt);
kernel::export_c_symbol_gpl!(crypto_grab_lskcipher);
kernel::export_c_symbol_gpl!(crypto_alloc_lskcipher);
kernel::export_c_symbol_gpl!(crypto_register_lskcipher);
kernel::export_c_symbol_gpl!(crypto_unregister_lskcipher);
kernel::export_c_symbol_gpl!(crypto_register_lskciphers);
kernel::export_c_symbol_gpl!(crypto_unregister_lskciphers);
kernel::export_c_symbol_gpl!(lskcipher_register_instance);
kernel::export_c_symbol_gpl!(lskcipher_alloc_instance_simple);

// lskcipher.o is a composite fragment (crypto_skcipher-y) and pristine
// carries no .modinfo section — object-verified, no emission here.

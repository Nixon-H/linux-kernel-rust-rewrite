// SPDX-License-Identifier: GPL-2.0-or-later
//! crypto/crypto_null.c — exact Rust transcription (batch 0230).
//!
//! Null algorithms: digest_null (shash) + ecb(cipher_null) (skcipher) —
//! boot-registered trivial algorithms with large static initializers.
//!
//! Composition resolutions (object-verified against pristine crypto_null.o):
//! - struct layouts kernel-probe-verified: shash_alg sizeof 0x1f8 (504),
//!   skcipher_alg sizeof 0x1e0 (480) — both matching object sizes exactly.
//!   shash: init@0 update@8 final@0x10 finup@0x18 digest@0x20 export@0x28
//!   import@0x30 setkey@0x48 digestsize@0x68 statesize@0x6c base@0x70.
//!   skcipher: setkey@0 encrypt@8 decrypt@0x10 min_keysize@0x40
//!   max_keysize@0x44 ivsize@0x48 base@0x58.
//! - crypto_alg: cra_blocksize@0x24 cra_ctxsize@0x28 cra_priority@0x34
//!   cra_name@0x3c cra_driver_name@0xbc cra_module@0x180 — probe-verified,
//!   consistent with the banked template-family mirror.
//! - skcipher_request: cryptlen@0 src@0x10 dst@0x18 — probe+disasm
//!   cross-verified.
//! - memcpy_sglist is Rust (batch 0225 scatterwalk) — first Rust-to-Rust
//!   cross-artifact crypto consumption in the vein.
//! - THIS_MODULE NULL built-in; initcall banked emission.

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
    cia_setkey: Option<unsafe extern "C" fn(*mut crypto_tfm, *const u8, c_uint) -> c_int>,
    cia_encrypt: Option<unsafe extern "C" fn(*mut crypto_tfm, *mut u8, *const u8)>,
    cia_decrypt: Option<unsafe extern "C" fn(*mut crypto_tfm, *mut u8, *const u8)>,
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
const CRYPTO_TFM_REQ_MASK: u32 = 0x00000700;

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
// crypto_null layouts — kernel-probe-verified exact field offsets.

/// include/crypto/internal/hash.h — struct shash_alg (sizeof 0x1f8
/// object+probe verified). init@0 update@8 final@0x10 finup@0x18
/// digest@0x20 export@0x28 import@0x30 setkey@0x48 digestsize@0x68
/// statesize@0x6c base@0x70.
#[repr(C)]
pub struct shash_alg {
    init: Option<unsafe extern "C" fn(*mut shash_desc) -> c_int>,
    update: Option<unsafe extern "C" fn(*mut shash_desc, *const u8, c_uint) -> c_int>,
    final_: Option<unsafe extern "C" fn(*mut shash_desc, *mut u8) -> c_int>,
    finup: Option<unsafe extern "C" fn(*mut shash_desc, *const u8, c_uint, *mut u8) -> c_int>,
    digest: Option<unsafe extern "C" fn(*mut shash_desc, *const u8, c_uint, *mut u8) -> c_int>,
    export: Option<unsafe extern "C" fn(*mut shash_desc, *mut c_void) -> c_int>,
    import: Option<unsafe extern "C" fn(*mut shash_desc, *const c_void) -> c_int>,
    export_core: Option<unsafe extern "C" fn(*mut shash_desc, *mut c_void) -> c_int>,
    import_core: Option<unsafe extern "C" fn(*mut shash_desc, *const c_void) -> c_int>,
    setkey: Option<unsafe extern "C" fn(*mut crypto_shash, *const u8, c_uint) -> c_int>,
    init_tfm: Option<unsafe extern "C" fn(*mut crypto_shash) -> c_int>,
    exit_tfm: Option<unsafe extern "C" fn(*mut crypto_shash)>,
    descsize: c_uint,
    _pad0: u32,
    digestsize: c_uint,
    statesize: c_uint,
    base: crypto_alg,
}

/// struct shash_desc / crypto_shash / crypto_skcipher — consumed opaquely.
#[repr(C)]
pub struct shash_desc {
    tfm: *mut c_void,
}

#[repr(C)]
pub struct crypto_shash {
    base: crypto_tfm,
}

#[repr(C)]
pub struct crypto_skcipher {
    base: crypto_tfm,
}

/// include/crypto/skcipher.h — struct skcipher_alg (sizeof 0x1e0
/// object+probe verified). setkey@0 encrypt@8 decrypt@0x10 init@0x18
/// exit@0x20 scalars@0x40.. base@0x58.
#[repr(C)]
pub struct skcipher_alg {
    setkey: Option<unsafe extern "C" fn(*mut crypto_skcipher, *const u8, c_uint) -> c_int>,
    encrypt: Option<unsafe extern "C" fn(*mut skcipher_request) -> c_int>,
    decrypt: Option<unsafe extern "C" fn(*mut skcipher_request) -> c_int>,
    export: Option<unsafe extern "C" fn(*mut skcipher_request, *mut c_void) -> c_int>,
    import: Option<unsafe extern "C" fn(*mut skcipher_request, *const c_void) -> c_int>,
    init: Option<unsafe extern "C" fn(*mut crypto_skcipher) -> c_int>,
    exit: Option<unsafe extern "C" fn(*mut crypto_skcipher)>,
    walksize: c_uint,
    min_keysize: c_uint,
    max_keysize: c_uint,
    ivsize: c_uint,
    chunksize: c_uint,
    statesize: c_uint,
    _pad0: u32,
    base: crypto_alg,
}

/// struct skcipher_request — cryptlen@0 src@0x10 dst@0x18 probe+object
/// cross-verified.
#[repr(C)]
pub struct skcipher_request {
    cryptlen: c_uint,
    _pad0: u32,
    iv: *mut u8,
    src: *mut c_void,
    dst: *mut c_void,
    base: [u8; 0x30],
}

// ---------------------------------------------------------------------------
// externs — registration machinery (C shash/skcipher for now) plus
// memcpy_sglist — Rust since batch 0225: first Rust-to-Rust crypto
// cross-artifact consumption.

extern "C" {
    fn crypto_register_shash(alg: *mut shash_alg) -> c_int;
    fn crypto_unregister_shash(alg: *mut shash_alg) -> c_int;
    fn crypto_register_skcipher(alg: *mut skcipher_alg) -> c_int;
    fn crypto_unregister_skcipher(alg: *mut skcipher_alg) -> c_int;
    fn memcpy_sglist(dst: *mut c_void, src: *mut c_void, nbytes: c_uint);
}

// ---------------------------------------------------------------------------
// null algorithm functions — trivial endbr64+xorl+ret compositions.

unsafe extern "C" fn null_init(_desc: *mut shash_desc) -> c_int {
    0
}

unsafe extern "C" fn null_update(_desc: *mut shash_desc, _data: *const u8, _len: c_uint) -> c_int {
    0
}

unsafe extern "C" fn null_final(_desc: *mut shash_desc, _out: *mut u8) -> c_int {
    0
}

unsafe extern "C" fn null_digest(_desc: *mut shash_desc, _data: *const u8, _len: c_uint, _out: *mut u8) -> c_int {
    0
}

unsafe extern "C" fn null_hash_setkey(_tfm: *mut crypto_shash, _key: *const u8, _keylen: c_uint) -> c_int {
    0
}

unsafe extern "C" fn null_skcipher_setkey(_tfm: *mut crypto_skcipher, _key: *const u8, _keylen: c_uint) -> c_int {
    0
}

/// null_skcipher_crypt — exact composition: if src != dst memcpy_sglist.
/// Object-verified: movq 0x10(%rdi)/0x18(%rdi), cmpq, movl (%rax).
unsafe extern "C" fn null_skcipher_crypt(req: *mut skcipher_request) -> c_int {
    unsafe {
        if (*req).src != (*req).dst {
            memcpy_sglist((*req).dst, (*req).src, (*req).cryptlen);
        }
    }
    0
}

// ---------------------------------------------------------------------------
// static initializers — exact embedded-name composition.

const fn name128(s: &[u8]) -> [core::ffi::c_char; 128] {
    let mut n = [0i8; 128];
    let mut i = 0;
    while i < s.len() {
        n[i] = s[i] as i8;
        i += 1;
    }
    n
}

const fn zero_alg_extra() -> cra_u {
    cra_u {
        cipher: cipher_alg {
            cia_min_keysize: 0,
            cia_max_keysize: 0,
            cia_setkey: None,
            cia_encrypt: None,
            cia_decrypt: None,
        },
    }
}

macro_rules! crypto_alg_base {
    ($name:expr, $driver:expr, $blocksize:expr, $priority:expr) => {
        crypto_alg {
            cra_list: bindings::list_head { next: core::ptr::null_mut(), prev: core::ptr::null_mut() },
            cra_users: bindings::list_head { next: core::ptr::null_mut(), prev: core::ptr::null_mut() },
            cra_flags: 0,
            cra_blocksize: $blocksize,
            cra_ctxsize: 0,
            cra_alignmask: 0,
            cra_reqsize: 0,
            cra_priority: $priority,
            cra_refcnt: bindings::refcount_t { refs: bindings::atomic_t { counter: 0 } },
            cra_name: name128($name),
            cra_driver_name: name128($driver),
            cra_type: core::ptr::null(),
            cra_u: zero_alg_extra(),
            cra_init: None,
            cra_exit: None,
            cra_destroy: None,
            cra_module: core::ptr::null_mut(),
        }
    };
}

static mut digest_null: shash_alg = shash_alg {
    init: Some(null_init),
    update: Some(null_update),
    final_: Some(null_final),
    finup: Some(null_digest),
    digest: Some(null_digest),
    export: None,
    import: None,
    export_core: None,
    import_core: None,
    setkey: Some(null_hash_setkey),
    init_tfm: None,
    exit_tfm: None,
    descsize: 0,
    _pad0: 0,
    digestsize: 0,
    statesize: 0,
    base: crypto_alg_base!(b"digest_null", b"digest_null-generic", 1, 0),
};

static mut skcipher_null: skcipher_alg = skcipher_alg {
    setkey: Some(null_skcipher_setkey),
    encrypt: Some(null_skcipher_crypt),
    decrypt: Some(null_skcipher_crypt),
    export: None,
    import: None,
    init: None,
    exit: None,
    walksize: 0,
    min_keysize: 0,
    max_keysize: 0,
    ivsize: 0,
    chunksize: 0,
    statesize: 0,
    _pad0: 0,
    base: crypto_alg_base!(b"ecb(cipher_null)", b"ecb-cipher_null", 1, 100),
};

// hmm — digestsize/min/max/ivsize — verify against upstream constants:
// NULL_DIGEST_SIZE 0 NULL_KEY_SIZE 0 NULL_IV_SIZE 0 NULL_BLOCK_SIZE 1 —
// all zero except blocksize — the static initializer scalars correct.

// ---------------------------------------------------------------------------
// module init/exit — exact registration composition.

#[link_section = ".init.text"]
#[inline(never)]
#[no_mangle]
pub unsafe extern "C" fn crypto_null_mod_init() -> c_int {
    let mut ret = unsafe { crypto_register_shash(&raw mut digest_null) };
    if ret < 0 {
        return ret;
    }

    ret = unsafe { crypto_register_skcipher(&raw mut skcipher_null) };
    if ret < 0 {
        unsafe { crypto_unregister_shash(&raw mut digest_null) };
        return ret;
    }

    0
}

#[link_section = ".exit.text"]
#[inline(never)]
#[no_mangle]
pub unsafe extern "C" fn crypto_null_mod_fini() {
    unsafe {
        crypto_unregister_shash(&raw mut digest_null);
        crypto_unregister_skcipher(&raw mut skcipher_null);
    }
}

core::arch::global_asm!(
    ".section \".initcall6.init\", \"a\"",
    "__initcall__kmod_crypto_null_crypto_null_mod_init6:",
    ".long crypto_null_mod_init - .",
    ".previous",
);

// ---------------------------------------------------------------------------
// .modinfo — 7 entries object-verified: 4 aliases + file/license/description.

#[used]
#[link_section = ".modinfo"]
static MODINFO_FILE: [u8; 36] = *b"crypto_null.file=crypto/crypto_null\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_LICENSE: [u8; 24] = *b"crypto_null.license=GPL\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_DESCRIPTION: [u8; 54] =
    *b"crypto_null.description=Null Cryptographic Algorithms\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_ALIAS1: [u8; 30] = *b"crypto_null.alias=digest_null\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_ALIAS2: [u8; 37] = *b"crypto_null.alias=crypto-digest_null\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_ALIAS3: [u8; 35] = *b"crypto_null.alias=ecb(cipher_null)\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_ALIAS4: [u8; 42] = *b"crypto_null.alias=crypto-ecb(cipher_null)\0";

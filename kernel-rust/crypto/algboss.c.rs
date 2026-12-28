// SPDX-License-Identifier: GPL-2.0-or-later
//! crypto/algboss.c — exact Rust transcription (batch 0229).
//!
//! Crypto algorithm manager: template-instantiation probe threads and
//! self-test scheduling behind the crypto notifier chain.
//!
//! Composite-object wiring: cryptomgr-y := algboss_rust.o testmgr.o —
//! KBUILD_MODNAME cryptomgr — first-in-program composite wiring class.
//!
//! Composition resolutions (object-verified against pristine algboss.o):
//! - cryptomgr_param layout algebra fully closed: tb[34]@0, type@0x110,
//!   attrs[32]×0x84@0x11c, template@0x119c, larval@0x1220, otype@0x1228,
//!   omask@0x122c, sizeof 0x1230 — alloc immediate object-verified.
//! - crypto_larval: alg 0x188, adult@0x188, completion@0x190 — probe
//!   store/complete arithmetic object-verified.
//! - tmpl->create indirect at tmpl+0x48 — consistent with the ecb/cbc
//!   object-verified template mirror.
//! - signal_pending bit composition: TIF_NOTIFY_SIGNAL bit 2 testq $4,
//!   PF_NO_NOTIFY_SIGNAL bit 23 btl at task+0x2c, TIF_SIGPENDING bit 1
//!   testq $2 — upstream inline transcribed exactly.
//! - rtattr packed len/type writes: attrs 0x10084 (len 0x84, CRYPTOA_ALG
//!   =1), type 0x2000c (len 0xc, CRYPTOA_TYPE=2) — object-verified.
//! - crypto_alg_put outlined locally: refcount xaddl dec + destroy —
//!   banked composition reproduces.
//! - both schedule_* functions inline into cryptomgr_notify upstream
//!   (single-caller statics) — transcribed as separate fns with
//!   #[inline] hints, LLVM reproduces the merge.
//! - cryptomgr_exit: call+BUG_ON composition (not tail-call) — ud2
//!   banked. initcall emission: banked decompress/ecb exact form.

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
// algboss-specific layouts.

/// struct rtattr — uapi rtnetlink.
#[repr(C)]
pub struct rtattr {
    rta_len: u16,
    rta_type: u16,
}

/// crypto/internal.h — struct crypto_attr_alg.
#[repr(C)]
pub struct crypto_attr_alg {
    name: [core::ffi::c_char; 128],
}

/// crypto/internal.h — struct crypto_attr_type.
#[repr(C)]
pub struct crypto_attr_type {
    type_: u32,
    mask: u32,
}

/// completion mirror — done u32 + swait queue head (layout consumed
/// opaquely; externs own the internals).
#[repr(C)]
pub struct completion_mirror {
    done: u32,
    wait: [u8; 0x1c],
}

/// struct crypto_larval — internal.h exact field order.
#[repr(C)]
pub struct crypto_larval {
    alg: crypto_alg,
    adult: *mut crypto_alg,
    completion: completion_mirror,
    mask: u32,
    test_started: bool,
}

/// struct notifier_block — notifier_call@0, next@8, priority@0x10,
/// 24 bytes object-verified.
#[repr(C)]
pub struct notifier_block {
    notifier_call: Option<unsafe extern "C" fn(*mut notifier_block, usize, *mut c_void) -> c_int>,
    next: *mut notifier_block,
    priority: c_int,
    _pad: c_int,
}

/// struct cryptomgr_param — exact layout algebra (object-verified):
/// tb[34]@0 (through 0x110), type@0x110 (0xc bytes), attrs[32]×0x84@0x11c,
/// template@0x119c, larval@0x1220, otype@0x1228, omask@0x122c, size 0x1230.
#[repr(C)]
pub struct cryptomgr_param {
    tb: [*mut rtattr; 34],
    type_: cryptomgr_type_pair,
    attrs: [cryptomgr_attr_pair; 32],
    template: [core::ffi::c_char; 128],
    _pad0: u32,
    larval: *mut crypto_larval,
    otype: u32,
    omask: u32,
}

#[repr(C)]
pub struct cryptomgr_type_pair {
    attr: rtattr,
    data: crypto_attr_type,
}

#[repr(C)]
pub struct cryptomgr_attr_pair {
    attr: rtattr,
    data: crypto_attr_alg,
}

/// struct crypto_test_param — driver[128]@0, alg[128]@0x80, type@0x100,
/// sizeof 0x104 object-verified (align-4, no trailing pad).
#[repr(C)]
pub struct crypto_test_param {
    driver: [core::ffi::c_char; 128],
    alg: [core::ffi::c_char; 128],
    type_: u32,
}

const ENOENT: c_int = 2;
const EAGAIN: c_int = 11;
const CRYPTO_ALG_DEAD: u32 = 0x20;
const CRYPTO_ALG_TESTED: u32 = 0x400;
const CRYPTOA_ALG: u16 = 1;
const CRYPTOA_TYPE: u16 = 2;
const CRYPTO_MAX_ATTRS: usize = 32;
const NOTIFY_DONE: c_int = 0x0000;
const NOTIFY_OK: c_int = 0x0001;
const NOTIFY_STOP_MASK: c_int = -0x8000;
const NOTIFY_STOP: c_int = NOTIFY_OK | NOTIFY_STOP_MASK;
const CRYPTO_MSG_ALG_REQUEST: usize = 0;
const CRYPTO_MSG_ALG_REGISTER: usize = 1;
const TIF_NOTIFY_SIGNAL_BIT: usize = 2;
const TIF_SIGPENDING_BIT: usize = 1;
const PF_NO_NOTIFY_SIGNAL: u32 = 0x00800000;
const REFCOUNT_ADD_UAF: c_int = 1;
const REFCOUNT_ADD_OVF: c_int = 2;
const REFCOUNT_SUB_UAF: c_int = 3;

// ---------------------------------------------------------------------------
// externs.

extern "C" {
    fn alg_test(driver: *const core::ffi::c_char, alg: *const core::ffi::c_char, type_: u32, mask: u32) -> c_int;
    fn complete_all(completion: *mut c_void);
    fn crypto_alg_tested(driver: *const core::ffi::c_char, err: c_int);
    fn crypto_destroy_alg(alg: *mut crypto_alg);
    fn crypto_lookup_template(name: *const core::ffi::c_char) -> *mut crypto_template;
    fn crypto_register_notifier(nb: *mut notifier_block) -> c_int;
    fn crypto_unregister_notifier(nb: *mut notifier_block) -> c_int;
    static _ctype: [u8; 256];
    fn kthread_create_on_node(
        threadfn: unsafe extern "C" fn(*mut c_void) -> c_int,
        data: *mut c_void,
        node: c_int,
        namefmt: *const core::ffi::c_char,
    ) -> *mut c_void;
    fn wake_up_process(p: *mut c_void) -> c_int;
    fn __module_put_and_kthread_exit(code: isize, wait: *mut c_void) -> !;
    fn refcount_warn_saturate(refcount: *mut bindings::refcount_t, kind: c_int);
    fn memcpy(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void;
    fn rust_helper_kzalloc_algboss_param() -> *mut c_void;
    fn rust_helper_kzalloc_algboss_test_param() -> *mut c_void;
}

// ---------------------------------------------------------------------------
// inline compositions.

/// isalnum — exact upstream composition: _ctype table bit test.
/// ctype bits: _U=0x01 _L=0x02 _D=0x04 — alnum mask 0x07.
#[inline]
unsafe fn isalnum(c: u8) -> bool {
    unsafe { _ctype[c as usize] & 0x07 != 0 }
}

/// signal_pending — exact upstream inline: TIF_NOTIFY_SIGNAL bit-2 test
/// with PF_NO_NOTIFY_SIGNAL bit-23 override at task+0x2c, else
/// TIF_SIGPENDING bit-1 — object-verified composition shape.
#[inline]
unsafe fn signal_pending() -> bool {
    extern "C" {
        static current_task: *mut c_void;
    }
    let task = unsafe { current_task };
    let ti_flags = unsafe { *(task as *const usize) };
    if ti_flags & (1usize << TIF_NOTIFY_SIGNAL_BIT) != 0 {
        let tflags = unsafe { *((task as *const u8).add(0x2c) as *const u32) };
        if tflags & PF_NO_NOTIFY_SIGNAL == 0 {
            return true;
        }
    }
    ti_flags & (1usize << TIF_SIGPENDING_BIT) != 0
}

/// refcount_inc — banked exact composition (api.c batch): fetch_add with
/// saturation edges externing to refcount_warn_saturate.
#[inline]
unsafe fn refcount_inc(r: *mut bindings::refcount_t) {
    let refs = unsafe { &*(r as *mut core::sync::atomic::AtomicI32) };
    let old = refs.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
    if old == 0 {
        unsafe { refcount_warn_saturate(r, REFCOUNT_ADD_UAF) };
    } else if old < 0 || old.wrapping_add(1) < 0 {
        unsafe { refcount_warn_saturate(r, REFCOUNT_ADD_OVF) };
    }
}

/// crypto_alg_get — refcount_inc at cra_refcnt (+0x38).
#[inline]
unsafe fn crypto_alg_get(alg: *mut crypto_alg) {
    unsafe { refcount_inc((alg as *mut u8).add(0x38) as *mut bindings::refcount_t) };
}

/// crypto_alg_put — exact inline: dec_and_test then destroy.
#[inline]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn crypto_alg_put(alg: *mut crypto_alg) {
    let r = unsafe { (alg as *mut u8).add(0x38) as *mut bindings::refcount_t };
    let refs = unsafe { &*(r as *mut core::sync::atomic::AtomicI32) };
    let old = refs.fetch_sub(1, core::sync::atomic::Ordering::Relaxed);
    if old == 0 {
        unsafe { refcount_warn_saturate(r, REFCOUNT_SUB_UAF) };
    } else if old < 0 || old.wrapping_sub(1) < 0 {
        unsafe { refcount_warn_saturate(r, REFCOUNT_SUB_UAF) };
    }
    if old == 1 {
        unsafe { crypto_destroy_alg(alg) };
    }
}

/// try_module_get — MODULE_UNLOAD unset collapse (banked api.c batch):
/// NULL module → true. THIS_MODULE is NULL for built-in.
#[inline]
unsafe fn try_module_get(_module: *mut c_void) -> bool {
    true
}

/// module_put — MODULE_UNLOAD unset: zero-code (banked).
#[inline]
unsafe fn module_put(_module: *mut c_void) {}

/// crypto_tmpl_put — module_put(tmpl->module) — zero-code collapse.
#[inline]
unsafe fn crypto_tmpl_put(_tmpl: *mut crypto_template) {}

/// kthread_run — exact upstream macro composition: create then wake.
#[inline]
unsafe fn kthread_run(
    threadfn: unsafe extern "C" fn(*mut c_void) -> c_int,
    data: *mut c_void,
    namefmt: *const core::ffi::c_char,
) -> *mut c_void {
    let k = unsafe { kthread_create_on_node(threadfn, data, -1, namefmt) };
    if !is_err(k) {
        unsafe { wake_up_process(k) };
    }
    k
}

// ---------------------------------------------------------------------------
// cryptomgr_probe — the template-instantiation thread. Object-verified
// composition: template at param+0x119c, larval at param+0x1220,
// create indirect at tmpl+0x48, adult store at larval+0x188, DEAD orl
// at larval+0x20, completion at larval+0x190.

unsafe extern "C" fn cryptomgr_probe(data: *mut c_void) -> c_int {
    let param = data as *mut cryptomgr_param;
    let mut err: c_int = -ENOENT;

    let tmpl = unsafe { crypto_lookup_template((*param).template.as_ptr()) };
    if !tmpl.is_null() {
        loop {
            // exact upstream: tmpl->create unconditionally dereferenced —
            // Option<fn> field is ABI-identical to the raw fn pointer.
            let create: unsafe extern "C" fn(*mut crypto_template, *mut *mut c_void) -> c_int =
                unsafe { core::mem::transmute((*tmpl).create) };
            err = unsafe { create(tmpl, (*param).tb.as_ptr() as *mut *mut c_void) };
            if !(err == -EAGAIN && !unsafe { signal_pending() }) {
                break;
            }
        }
        unsafe { crypto_tmpl_put(tmpl) };
    }

    let larval = unsafe { (*param).larval };
    unsafe {
        (*larval).adult = err_ptr(err) as *mut crypto_alg;
        (*larval).alg.cra_flags |= CRYPTO_ALG_DEAD;
        complete_all((larval as *mut u8).add(0x190) as *mut c_void);
        crypto_alg_put(&mut (*larval).alg as *mut crypto_alg);
        kfree(param as *const c_void);
        __module_put_and_kthread_exit(0, core::ptr::null_mut());
    }
}

// ---------------------------------------------------------------------------
// cryptomgr_schedule_probe — the template-name parser. Exact upstream
// nested-parentheses scan with the ctype table composition.

unsafe fn cryptomgr_schedule_probe(larval: *mut crypto_larval) -> c_int {
    let name = unsafe { (*larval).alg.cra_name.as_ptr() };
    let mut p = name;

    if !unsafe { try_module_get(core::ptr::null_mut()) } {
        return NOTIFY_OK;
    }

    let param = unsafe { rust_helper_kzalloc_algboss_param() } as *mut cryptomgr_param;
    if param.is_null() {
        unsafe { module_put(core::ptr::null_mut()) };
        return NOTIFY_OK;
    }

    // template-name scan: alnum/'-'/'_' prefix.
    unsafe {
        while isalnum(*p as u8) || *p as u8 == b'-' || *p as u8 == b'_' {
            p = p.add(1);
        }
    }

    let mut len = (p as usize).wrapping_sub(name as usize);
    if len == 0 || unsafe { *p } as u8 != b'(' {
        unsafe {
            kfree(param as *const c_void);
            module_put(core::ptr::null_mut());
        }
        return NOTIFY_OK;
    }

    unsafe {
        memcpy(
            (*param).template.as_mut_ptr() as *mut c_void,
            name as *const c_void,
            len,
        );
    }

    let mut i: usize = 0;
    loop {
        let attr_name = unsafe { p.add(1) };
        p = attr_name;

        unsafe {
            while isalnum(*p as u8) || *p as u8 == b'-' || *p as u8 == b'_' {
                p = p.add(1);
            }

            if *p as u8 == b'(' {
                let mut recursion: c_int = 0;
                loop {
                    p = p.add(1);
                    if *p == 0 {
                        kfree(param as *const c_void);
                        module_put(core::ptr::null_mut());
                        return NOTIFY_OK;
                    }
                    if *p as u8 == b'(' {
                        recursion = recursion.wrapping_add(1);
                    } else if *p as u8 == b')' {
                        if recursion == 0 {
                            break;
                        }
                        recursion = recursion.wrapping_sub(1);
                    }
                }
                p = p.add(1);
            }
        }

        len = (p as usize).wrapping_sub(attr_name as usize);
        if len == 0 {
            unsafe {
                kfree(param as *const c_void);
                module_put(core::ptr::null_mut());
            }
            return NOTIFY_OK;
        }

        unsafe {
            let pair = (*param).attrs.as_mut_ptr().add(i);
            (*pair).attr.rta_len = core::mem::size_of::<cryptomgr_attr_pair>() as u16;
            (*pair).attr.rta_type = CRYPTOA_ALG;
            memcpy(
                (*pair).data.name.as_mut_ptr() as *mut c_void,
                attr_name as *const c_void,
                len,
            );
            (*param).tb[i + 1] = &mut (*pair).attr as *mut rtattr;
        }
        i = i.wrapping_add(1);

        if i >= CRYPTO_MAX_ATTRS {
            unsafe {
                kfree(param as *const c_void);
                module_put(core::ptr::null_mut());
            }
            return NOTIFY_OK;
        }

        if unsafe { *p } as u8 == b')' {
            break;
        }

        if unsafe { *p } as u8 != b',' {
            unsafe {
                kfree(param as *const c_void);
                module_put(core::ptr::null_mut());
            }
            return NOTIFY_OK;
        }
    }

    unsafe {
        (*param).tb[i + 1] = core::ptr::null_mut();

        (*param).type_.attr.rta_len = core::mem::size_of::<cryptomgr_type_pair>() as u16;
        (*param).type_.attr.rta_type = CRYPTOA_TYPE;
        (*param).type_.data.type_ = (*larval).alg.cra_flags & !CRYPTO_ALG_TESTED;
        (*param).type_.data.mask = (*larval).mask & !CRYPTO_ALG_TESTED;
        (*param).tb[0] = core::ptr::addr_of_mut!((*param).type_.attr) as *mut rtattr;

        (*param).otype = (*larval).alg.cra_flags;
        (*param).omask = (*larval).mask;

        crypto_alg_get(&mut (*larval).alg as *mut crypto_alg);
        (*param).larval = larval;

        let thread = kthread_run(cryptomgr_probe, param as *mut c_void, b"cryptomgr_probe\0".as_ptr() as *const core::ffi::c_char);
        if is_err(thread) {
            crypto_alg_put(&mut (*larval).alg as *mut crypto_alg);
            kfree(param as *const c_void);
            module_put(core::ptr::null_mut());
            return NOTIFY_OK;
        }
    }

    NOTIFY_STOP
}

// ---------------------------------------------------------------------------
// cryptomgr_test — self-test thread. Object-verified: type at param+0x100,
// alg at param+0x80, driver at param+0, mask 0x400.

unsafe extern "C" fn cryptomgr_test(data: *mut c_void) -> c_int {
    let param = data as *mut crypto_test_param;
    let type_ = unsafe { (*param).type_ };

    let err = unsafe {
        alg_test(
            (*param).driver.as_ptr(),
            (*param).alg.as_ptr(),
            type_,
            CRYPTO_ALG_TESTED,
        )
    };

    unsafe {
        crypto_alg_tested((*param).driver.as_ptr(), err);
        kfree(param as *const c_void);
        __module_put_and_kthread_exit(0, core::ptr::null_mut());
    }
}

// ---------------------------------------------------------------------------
// cryptomgr_schedule_test — test scheduling. CONFIG_CRYPTO_SELFTESTS
// compile check — IS_ENABLED composition.

unsafe fn cryptomgr_schedule_test(alg: *mut crypto_alg) -> c_int {
    // IS_ENABLED(CONFIG_CRYPTO_SELFTESTS) — config resolution needed.
    if !crypto_selftests_enabled() {
        return NOTIFY_DONE;
    }

    if !unsafe { try_module_get(core::ptr::null_mut()) } {
        return NOTIFY_OK;
    }

    let param = unsafe { rust_helper_kzalloc_algboss_test_param() } as *mut crypto_test_param;
    if param.is_null() {
        unsafe { module_put(core::ptr::null_mut()) };
        return NOTIFY_OK;
    }

    unsafe {
        memcpy(
            (*param).driver.as_mut_ptr() as *mut c_void,
            (*alg).cra_driver_name.as_ptr() as *const c_void,
            128,
        );
        memcpy(
            (*param).alg.as_mut_ptr() as *mut c_void,
            (*alg).cra_name.as_ptr() as *const c_void,
            128,
        );
        (*param).type_ = (*alg).cra_flags;

        let thread = kthread_run(cryptomgr_test, param as *mut c_void, b"cryptomgr_test\0".as_ptr() as *const core::ffi::c_char);
        if is_err(thread) {
            kfree(param as *const c_void);
            module_put(core::ptr::null_mut());
            return NOTIFY_OK;
        }
    }

    NOTIFY_STOP
}

/// CONFIG_CRYPTO_SELFTESTS resolution — object-verified from pristine:
/// the test path exists in the object (cryptomgr_test referenced), so
/// the config is set; IS_ENABLED compiles to constant true.
#[inline]
fn crypto_selftests_enabled() -> bool {
    true
}

// ---------------------------------------------------------------------------
// cryptomgr_notify — the notifier dispatch.

unsafe extern "C" fn cryptomgr_notify(
    _this: *mut notifier_block,
    msg: usize,
    data: *mut c_void,
) -> c_int {
    match msg {
        CRYPTO_MSG_ALG_REQUEST => unsafe { cryptomgr_schedule_probe(data as *mut crypto_larval) },
        CRYPTO_MSG_ALG_REGISTER => unsafe { cryptomgr_schedule_test(data as *mut crypto_alg) },
        // CRYPTO_MSG_ALG_LOADED — break/fallthrough.
        _ => NOTIFY_DONE,
    }
}

// ---------------------------------------------------------------------------
// notifier static + module init/exit.

static mut cryptomgr_notifier: notifier_block = notifier_block {
    notifier_call: Some(cryptomgr_notify),
    next: core::ptr::null_mut(),
    priority: 0,
    _pad: 0,
};

#[link_section = ".init.text"]
#[inline(never)]
#[no_mangle]
pub unsafe extern "C" fn cryptomgr_init() -> c_int {
    unsafe { crypto_register_notifier(&raw mut cryptomgr_notifier) }
}

#[link_section = ".exit.text"]
#[inline(never)]
#[no_mangle]
pub unsafe extern "C" fn cryptomgr_exit() {
    let err = unsafe { crypto_unregister_notifier(&raw mut cryptomgr_notifier) };
    // BUG_ON(err) — ud2 composition (banked).
    if err != 0 {
        unsafe { core::arch::asm!("ud2", options(noreturn, nostack)) };
    }
}

core::arch::global_asm!(
    ".section \".initcall6.init\", \"a\"",
    "__initcall__kmod_cryptomgr_cryptomgr_init6:",
    ".long cryptomgr_init - .",
    ".previous",
);

// ---------------------------------------------------------------------------
// MODULE_LICENSE/DESCRIPTION — exact .modinfo emission. KBUILD_MODNAME is
// cryptomgr (composite object) — object-verified entry names.

#[used]
#[link_section = ".modinfo"]
static MODINFO_FILE: [u8; 32] = *b"cryptomgr.file=crypto/cryptomgr\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_LICENSE: [u8; 22] = *b"cryptomgr.license=GPL\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_DESCRIPTION: [u8; 47] = *b"cryptomgr.description=Crypto Algorithm Manager\0";

// SPDX-License-Identifier: GPL-2.0-or-later
//! crypto/kpp.c — exact Rust transcription (batch 0220).
//!
//! Key-agreement Protocol Primitives (KPP) type registration: the
//! crypto_kpp_type frontend, alloc/grab/has/register/unregister and
//! instance registration.
//!
//! Composition resolutions (object-verified against pristine kpp.o):
//! - CONFIG_PROC_FS unset, CONFIG_CRYPTO_USER unset: crypto_kpp_show and
//!   crypto_kpp_report compile out entirely — absent from pristine object.
//!   Cross-config transcription under cfg gates would be unverifiable in
//!   this configuration; the compile-out is documented here instead
//!   (precedent: ksysfs batch-0217). The crypto_kpp_type static has NULL
//!   show/report exactly as upstream's omitted initializers.
//! - Struct layout oracle-verified: crypto_tfm.__crt_alg @ 0x18,
//!   crypto_tfm.exit @ 0x10, kpp_alg.init @ +0x20 rel alg(-0x10 from base),
//!   kpp_alg.exit @ +0x28 (-0x8), kpp_alg.base @ 0x30, crypto_kpp.base @ 8,
//!   kpp_instance.free @ 0, s.base @ 0x38, crypto_alg.cra_flags @ 0x20
//!   (abs 0x58 in instance), cra_type @ 0x140 (abs 0x178).  The complete
//!   crypto_alg tail is present (cra_init@0x168 cra_exit@0x170
//!   cra_destroy@0x178 cra_module@0x180, sizeof 0x188); crypto_instance is
//!   sizeof 0x1a0 with tmpl@0x188, and kpp_instance is sizeof 0x1d8.
//! - crypto_kpp_type rodata object-verified: 80 bytes, relocations extsize
//!   @8 (crypto_alg_extsize), init_tfm @0x10, free @0x28; u32 tail type=8,
//!   maskclear=~0xf, maskset=0xf, tfmsize=8, algsize=0x30 — all match
//!   CRYPTO_ALG_TYPE_KPP/MASK and the offsetof compositions.
//! - WARN_ON zero-byte under !CONFIG_BUG: pure condition, object-verified
//!   in kpp_register_instance (no warn instrumentation emitted).
//! - crypto_alloc_tfm inline: crypto_alloc_tfm_node(alg_name, frontend,
//!   type, mask, NUMA_NO_NODE=-1) — object-verified tail call with
//!   0xffffffff immediate.
//! - kpp_prepare_alg: cra_type store + flags and/or composition —
//!   object-verified exact instruction sequence.
//! - kpp_instance union arithmetic: container offsets compose through
//!   head[offsetof(kpp_alg, base)=0x30] — object-verified ±0x38/±8/-0x38.
//! - init/exit NULL-tests are real conditional branches upstream (unlike
//!   cipher's unconditional composition) — object-verified testq/je.
//!
//! Exports: EXPORT_SYMBOL_GPL ×5 — banked macro. modinfo exact emission
//! (precedent: spurious): file/license/description strings hardcoded to
//! upstream content (documented adaptation).

#![allow(dead_code)]
#![allow(non_upper_case_globals)]
#![allow(private_interfaces)]

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_void};

// ---------------------------------------------------------------------------
// exact-layout mirrors (crypto types not bindgen-exposed — corpus precedent:
// ecdh_helper/cipher batches). crypto_tfm/crypto_alg mirrors identical to
// crypto/cipher.c.rs — duplicated per standalone-compilation-unit structure.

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

/// include/linux/crypto.h — struct crypto_kpp, exact field order.
#[repr(C)]
pub struct crypto_kpp {
    reqsize: c_uint,
    base: crypto_tfm,
}

/// include/crypto/kpp.h — struct kpp_alg, exact field order. fn-pointer
/// fields optional: upstream NULL-tests init/exit conditionally.
#[repr(C)]
pub struct kpp_alg {
    set_secret: Option<unsafe extern "C" fn(*mut crypto_kpp, *const c_void, c_uint) -> c_int>,
    generate_public_key: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
    compute_shared_secret: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
    max_size: Option<unsafe extern "C" fn(*mut crypto_kpp) -> c_uint>,
    init: Option<unsafe extern "C" fn(*mut crypto_kpp) -> c_int>,
    exit: Option<unsafe extern "C" fn(*mut crypto_kpp)>,
    base: crypto_alg,
}

/// crypto/internal.h — struct crypto_type, exact field order. All fn
/// pointers optional: upstream initializers omit unset fields (NULL).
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
/// only preserves their offset in the containing `kpp_instance` union.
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

/// include/crypto/internal/kpp.h — struct kpp_instance, exact union
/// composition. head array length object-verified: offsetof(kpp_alg, base)
/// = 0x30; s.base lands at 0x38 exactly as upstream.
#[repr(C)]
pub struct kpp_instance {
    free: Option<unsafe extern "C" fn(*mut kpp_instance)>,
    u: kpp_instance_u,
}

#[repr(C)]
union kpp_instance_u {
    s: core::mem::ManuallyDrop<kpp_instance_s>,
    alg: core::mem::ManuallyDrop<kpp_alg>,
}

#[repr(C)]
struct kpp_instance_s {
    head: [core::ffi::c_char; 0x30],
    base: crypto_instance,
}

/// include/crypto/algapi.h — struct crypto_spawn, exact field order.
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

/// include/crypto/internal/kpp.h — struct crypto_kpp_spawn.
#[repr(C)]
pub struct crypto_kpp_spawn {
    base: crypto_spawn,
}

// Compile-time ABI guards oracle-verified against the active upstream C
// layout.  The complete crypto_alg/crypto_instance tails matter: KPP
// registration hands algorithm and instance objects to generic crypto-core
// machinery whose allocation, copying, list, and container arithmetic use
// the full upstream C sizes rather than the subset consumed in this file.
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
const _: () = assert!(core::mem::size_of::<cra_u>() == 32);
const _: () = assert!(core::mem::align_of::<cra_u>() == 8);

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

const _: () = assert!(core::mem::size_of::<crypto_kpp>() == 40);
const _: () = assert!(core::mem::align_of::<crypto_kpp>() == 8);
const _: () = assert!(core::mem::offset_of!(crypto_kpp, reqsize) == 0);
const _: () = assert!(core::mem::offset_of!(crypto_kpp, base) == 8);

const _: () = assert!(core::mem::size_of::<kpp_alg>() == 440);
const _: () = assert!(core::mem::align_of::<kpp_alg>() == 8);
const _: () = assert!(core::mem::offset_of!(kpp_alg, set_secret) == 0);
const _: () = assert!(core::mem::offset_of!(kpp_alg, generate_public_key) == 8);
const _: () = assert!(core::mem::offset_of!(kpp_alg, compute_shared_secret) == 16);
const _: () = assert!(core::mem::offset_of!(kpp_alg, max_size) == 24);
const _: () = assert!(core::mem::offset_of!(kpp_alg, init) == 32);
const _: () = assert!(core::mem::offset_of!(kpp_alg, exit) == 40);
const _: () = assert!(core::mem::offset_of!(kpp_alg, base) == 48);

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

const _: () = assert!(core::mem::size_of::<crypto_instance_u>() == 16);
const _: () = assert!(core::mem::align_of::<crypto_instance_u>() == 8);
const _: () = assert!(core::mem::size_of::<crypto_instance>() == 416);
const _: () = assert!(core::mem::align_of::<crypto_instance>() == 8);
const _: () = assert!(core::mem::offset_of!(crypto_instance, alg) == 0);
const _: () = assert!(core::mem::offset_of!(crypto_instance, tmpl) == 392);
const _: () = assert!(core::mem::offset_of!(crypto_instance, u) == 400);
const _: () = assert!(core::mem::offset_of!(crypto_instance, ctx) == 416);

const _: () = assert!(core::mem::size_of::<kpp_instance>() == 472);
const _: () = assert!(core::mem::align_of::<kpp_instance>() == 8);
const _: () = assert!(core::mem::offset_of!(kpp_instance, free) == 0);
const _: () = assert!(core::mem::offset_of!(kpp_instance, u) == 8);
const _: () = assert!(core::mem::size_of::<kpp_instance_u>() == 464);
const _: () = assert!(core::mem::align_of::<kpp_instance_u>() == 8);
const _: () = assert!(core::mem::size_of::<kpp_instance_s>() == 464);
const _: () = assert!(core::mem::align_of::<kpp_instance_s>() == 8);
const _: () = assert!(core::mem::offset_of!(kpp_instance_s, head) == 0);
const _: () = assert!(core::mem::offset_of!(kpp_instance_s, base) == 48);

const _: () = assert!(core::mem::size_of::<crypto_spawn>() == 48);
const _: () = assert!(core::mem::align_of::<crypto_spawn>() == 8);
const _: () = assert!(core::mem::offset_of!(crypto_spawn, list) == 0);
const _: () = assert!(core::mem::offset_of!(crypto_spawn, alg) == 16);
const _: () = assert!(core::mem::offset_of!(crypto_spawn, u) == 24);
const _: () = assert!(core::mem::offset_of!(crypto_spawn, frontend) == 32);
const _: () = assert!(core::mem::offset_of!(crypto_spawn, mask) == 40);
const _: () = assert!(core::mem::offset_of!(crypto_spawn, dead) == 44);
const _: () = assert!(core::mem::offset_of!(crypto_spawn, registered) == 45);
const _: () = assert!(core::mem::size_of::<crypto_kpp_spawn>() == 48);
const _: () = assert!(core::mem::align_of::<crypto_kpp_spawn>() == 8);
const _: () = assert!(core::mem::offset_of!(crypto_kpp_spawn, base) == 0);

// ---------------------------------------------------------------------------

const CRYPTO_ALG_TYPE_MASK: u32 = 0x0000000f;
const CRYPTO_ALG_TYPE_KPP: u32 = 0x00000008;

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
}

// ---------------------------------------------------------------------------
// upstream inline compositions (object-verified).

/// __crypto_kpp_tfm: container_of(tfm, crypto_kpp, base) — base @ 8.
#[inline]
unsafe fn __crypto_kpp_tfm(tfm: *mut crypto_tfm) -> *mut crypto_kpp {
    (tfm as *mut u8).wrapping_sub(8) as *mut crypto_kpp
}

/// __crypto_kpp_alg: container_of(alg, kpp_alg, base) — base @ 0x30.
#[inline]
unsafe fn __crypto_kpp_alg(alg: *mut crypto_alg) -> *mut kpp_alg {
    (alg as *mut u8).wrapping_sub(0x30) as *mut kpp_alg
}

/// crypto_kpp_alg: __crypto_kpp_alg(crypto_tfm_alg(tfm)) where
/// crypto_tfm_alg is tfm->__crt_alg — folds to the same -0x30 arithmetic
/// from the alg pointer (object-verified access pattern).
#[inline]
unsafe fn crypto_kpp_alg(tfm: *mut crypto_kpp) -> *mut kpp_alg {
    unsafe { __crypto_kpp_alg((*tfm).base.__crt_alg) }
}

/// kpp_instance: container_of(inst, kpp_instance, s.base) — s.base @ 0x38.
#[inline]
unsafe fn kpp_instance(inst: *mut crypto_instance) -> *mut kpp_instance {
    (inst as *mut u8).wrapping_sub(0x38) as *mut kpp_instance
}

/// kpp_crypto_instance: &inst->s.base — @ 0x38.
#[inline]
unsafe fn kpp_crypto_instance(inst: *mut kpp_instance) -> *mut crypto_instance {
    (inst as *mut u8).wrapping_add(0x38) as *mut crypto_instance
}

// ---------------------------------------------------------------------------

/// crypto_kpp_exit_tfm — exact; upstream-static.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn crypto_kpp_exit_tfm(tfm: *mut crypto_tfm) {
    let kpp = unsafe { __crypto_kpp_tfm(tfm) };
    let alg = unsafe { crypto_kpp_alg(kpp) };

    // Unconditional indirect call exactly as upstream (object-verified:
    // exit_tfm is only installed when alg->exit is non-NULL).
    let f: unsafe extern "C" fn(*mut crypto_kpp) = unsafe { core::mem::transmute((*alg).exit) };
    unsafe { f(kpp) };
}

/// crypto_kpp_init_tfm — exact; upstream-static. init/exit NULL-tests are
/// real conditional branches (object-verified cmpq/testq+je upstream).
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn crypto_kpp_init_tfm(tfm: *mut crypto_tfm) -> c_int {
    let kpp = unsafe { __crypto_kpp_tfm(tfm) };
    let alg = unsafe { crypto_kpp_alg(kpp) };

    if unsafe { (*alg).exit }.is_some() {
        unsafe { (*tfm).exit = Some(crypto_kpp_exit_tfm) };
    }

    if let Some(init) = unsafe { (*alg).init } {
        return unsafe { init(kpp) };
    }

    0
}

/// crypto_kpp_free_instance — exact; upstream-static.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn crypto_kpp_free_instance(inst: *mut crypto_instance) {
    let kpp = unsafe { kpp_instance(inst) };

    // Unconditional indirect call exactly as upstream (registration
    // rejects NULL free — object-verified WARN_ON pure condition).
    let f: unsafe extern "C" fn(*mut kpp_instance) = unsafe { core::mem::transmute((*kpp).free) };
    unsafe { f(kpp) };
}

/// crypto_kpp_type — exact const static. show/report NULL: config-gated
/// out exactly as upstream's omitted initializers (object-verified zeros).
#[export_name = "crypto_kpp_type"]
static crypto_kpp_type: crypto_type = crypto_type {
    ctxsize: None,
    extsize: Some(crypto_alg_extsize),
    init_tfm: Some(crypto_kpp_init_tfm),
    show: None,
    report: None,
    free: Some(crypto_kpp_free_instance),
    destroy: None,
    type_: CRYPTO_ALG_TYPE_KPP,
    maskclear: !CRYPTO_ALG_TYPE_MASK,
    maskset: CRYPTO_ALG_TYPE_MASK,
    tfmsize: 8,    // offsetof(struct crypto_kpp, base) — object-verified
    algsize: 0x30, // offsetof(struct kpp_alg, base) — object-verified
};

/// crypto_alloc_kpp — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_alloc_kpp(
    alg_name: *const core::ffi::c_char,
    type_: u32,
    mask: u32,
) -> *mut crypto_kpp {
    unsafe { crypto_alloc_tfm_node(alg_name, &crypto_kpp_type, type_, mask, -1) as *mut crypto_kpp }
}
kernel::export_c_symbol_gpl!(crypto_alloc_kpp);

/// crypto_grab_kpp — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_grab_kpp(
    spawn: *mut crypto_kpp_spawn,
    inst: *mut crypto_instance,
    name: *const core::ffi::c_char,
    type_: u32,
    mask: u32,
) -> c_int {
    unsafe { (*spawn).base.frontend = &crypto_kpp_type };
    unsafe { crypto_grab_spawn(&mut (*spawn).base, inst, name, type_, mask) }
}
kernel::export_c_symbol_gpl!(crypto_grab_kpp);

/// crypto_has_kpp — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_has_kpp(
    alg_name: *const core::ffi::c_char,
    type_: u32,
    mask: u32,
) -> c_int {
    unsafe { crypto_type_has_alg(alg_name, &crypto_kpp_type, type_, mask) }
}
kernel::export_c_symbol_gpl!(crypto_has_kpp);

/// kpp_prepare_alg — exact; upstream-static. Object-verified: cra_type
/// store then cra_flags &= ~MASK; |= TYPE_KPP.
unsafe fn kpp_prepare_alg(alg: *mut kpp_alg) {
    let base = unsafe { &mut (*alg).base as *mut crypto_alg };

    unsafe { (*base).cra_type = &crypto_kpp_type };
    unsafe {
        (*base).cra_flags = ((*base).cra_flags & !CRYPTO_ALG_TYPE_MASK) | CRYPTO_ALG_TYPE_KPP
    };
}

/// crypto_register_kpp — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_register_kpp(alg: *mut kpp_alg) -> c_int {
    let base = unsafe { &mut (*alg).base as *mut crypto_alg };

    unsafe { kpp_prepare_alg(alg) };
    unsafe { crypto_register_alg(base) }
}
kernel::export_c_symbol_gpl!(crypto_register_kpp);

/// crypto_unregister_kpp — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_unregister_kpp(alg: *mut kpp_alg) {
    unsafe { crypto_unregister_alg(&mut (*alg).base) };
}
kernel::export_c_symbol_gpl!(crypto_unregister_kpp);

/// kpp_register_instance — exact. WARN_ON zero-byte pure condition
/// (object-verified, CONFIG_BUG unset).
#[no_mangle]
pub unsafe extern "C" fn kpp_register_instance(
    tmpl: *mut c_void,
    inst: *mut kpp_instance,
) -> c_int {
    if unsafe { (*inst).free }.is_none() {
        return -22; // -EINVAL
    }

    unsafe { kpp_prepare_alg(&mut (*inst).u as *mut kpp_instance_u as *mut kpp_alg) };

    unsafe { crypto_register_instance(tmpl, kpp_crypto_instance(inst)) }
}
kernel::export_c_symbol_gpl!(kpp_register_instance);

// ---------------------------------------------------------------------------
// MODULE_LICENSE("GPL") / MODULE_DESCRIPTION — exact .modinfo emission
// (precedent: spurious). Upstream KBUILD_MODNAME is "kpp"; strings
// hardcoded to upstream content.

#[used]
#[link_section = ".modinfo"]
static MODINFO_FILE: [u8; 20] = *b"kpp.file=crypto/kpp\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_LICENSE: [u8; 16] = *b"kpp.license=GPL\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_DESCRIPTION: [u8; 50] = *b"kpp.description=Key-agreement Protocol Primitives\0";

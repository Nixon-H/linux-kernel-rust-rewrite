// SPDX-License-Identifier: GPL-2.0-or-later
//! crypto/sig.c — exact Rust transcription (batch 0221).
//!
//! Public Key Signature Algorithm type registration: crypto_sig_type
//! frontend static, alloc/register/unregister/instance/grab plus the
//! sig_prepare_alg default-implementation installation logic.
//!
//! Composition resolutions (object-verified against pristine sig.o):
//! - Struct offsets: crypto_sig.base @ 0 (tfm ptr == sig ptr — no
//!   container arithmetic, object-verified tail call with rdi unchanged),
//!   sig_alg.sign/verify/set_pub/set_priv/key_size/digest_size/max_size/
//!   init/exit @ 0..0x40, base @ 0x48 (algsize 0x48); sig_instance s.base
//!   @ 0x50 (free @ 0 + head[0x48]); cra_type/cra_flags at base+0x140/+0x20
//!   (abs 0x188/0x68 in prepare_alg — object-verified).
//! - crypto_sig_type: 80-byte rodata — tfmsize=0, algsize=0x48, type=7
//!   (CRYPTO_ALG_TYPE_SIG) — all object-verified.
//! - sig_prepare_alg: conditional default installation for sign/verify/
//!   set_priv_key/max_size/digest_size; EINVAL on missing set_pub_key/
//!   key_size — exact branch structure object-verified (EINVAL return is
//!   branchless tail-shared, cmpq/je sequence upstream).
//! - sig_default_size: DIV_ROUND_UP_POW2(n, d) = (n)/(d) + !!((n) & ((d)-1))
//!   — the macro evaluates n TWICE: crypto_sig_keysize is therefore an
//!   indirect call evaluated twice exactly as upstream (object-verified
//!   double callq *-0x28; the compiler cannot CSE side-effecting indirect
//!   calls). Transcription mirrors the double evaluation exactly.
//! - WARN_ON zero-byte pure condition; init/exit real NULL-tests;
//!   exit_tfm/free_instance unconditional indirect calls (transmute
//!   composition, banked).
//! - CONFIG_PROC_FS/CRYPTO_USER compile-outs documented per precedent.
//!
//! Exports: EXPORT_SYMBOL_GPL ×5 (no crypto_has_sig upstream).
//! modinfo exact emission per corpus pattern.

#![allow(dead_code)]
#![allow(non_upper_case_globals)]
#![allow(private_interfaces)]

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_void};

// ---------------------------------------------------------------------------
// exact-layout mirrors (precedent: cipher/kpp batches — duplicated per
// standalone-compilation-unit structure).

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

/// include/crypto/sig.h — struct crypto_sig: base at offset 0.
#[repr(C)]
pub struct crypto_sig {
    base: crypto_tfm,
}

/// include/crypto/sig.h — struct sig_alg, exact field order. All fn
/// pointers optional: sig_prepare_alg NULL-tests and installs defaults.
#[repr(C)]
pub struct sig_alg {
    sign: Option<unsafe extern "C" fn(*mut crypto_sig, *const c_void, c_uint, *mut c_void, c_uint) -> c_int>,
    verify: Option<unsafe extern "C" fn(*mut crypto_sig, *const c_void, c_uint, *const c_void, c_uint) -> c_int>,
    set_pub_key: Option<unsafe extern "C" fn(*mut crypto_sig, *const c_void, c_uint) -> c_int>,
    set_priv_key: Option<unsafe extern "C" fn(*mut crypto_sig, *const c_void, c_uint) -> c_int>,
    key_size: Option<unsafe extern "C" fn(*mut crypto_sig) -> c_uint>,
    digest_size: Option<unsafe extern "C" fn(*mut crypto_sig) -> c_uint>,
    max_size: Option<unsafe extern "C" fn(*mut crypto_sig) -> c_uint>,
    init: Option<unsafe extern "C" fn(*mut crypto_sig) -> c_int>,
    exit: Option<unsafe extern "C" fn(*mut crypto_sig)>,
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

#[repr(C)]
struct crypto_instance {
    alg: crypto_alg,
    tmpl: *mut c_void,
}

/// include/crypto/internal/sig.h — struct sig_instance, exact union
/// composition. head length object-verified: offsetof(sig_alg, base) =
/// 0x48; s.base @ 0x50.
#[repr(C)]
pub struct sig_instance {
    free: Option<unsafe extern "C" fn(*mut sig_instance)>,
    u: sig_instance_u,
}

#[repr(C)]
union sig_instance_u {
    s: core::mem::ManuallyDrop<sig_instance_s>,
    alg: core::mem::ManuallyDrop<sig_alg>,
}

#[repr(C)]
struct sig_instance_s {
    head: [core::ffi::c_char; 0x48],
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

/// include/crypto/internal/sig.h — struct crypto_sig_spawn.
#[repr(C)]
pub struct crypto_sig_spawn {
    base: crypto_spawn,
}

// ---------------------------------------------------------------------------

const CRYPTO_ALG_TYPE_MASK: u32 = 0x0000000f;
const CRYPTO_ALG_TYPE_SIG: u32 = 0x00000007;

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
}

// ---------------------------------------------------------------------------
// upstream inline compositions (object-verified).

/// __crypto_sig_tfm: container_of(tfm, crypto_sig, base) — base @ 0,
/// pointer identity.
#[inline]
unsafe fn __crypto_sig_tfm(tfm: *mut crypto_tfm) -> *mut crypto_sig {
    tfm as *mut crypto_sig
}

/// __crypto_sig_alg: container_of(alg, sig_alg, base) — base @ 0x48.
#[inline]
unsafe fn __crypto_sig_alg(alg: *mut crypto_alg) -> *mut sig_alg {
    (alg as *mut u8).wrapping_sub(0x48) as *mut sig_alg
}

/// crypto_sig_alg — exact composition.
#[inline]
unsafe fn crypto_sig_alg(tfm: *mut crypto_sig) -> *mut sig_alg {
    unsafe { __crypto_sig_alg((*tfm).base.__crt_alg) }
}

/// crypto_sig_keysize: alg->key_size(tfm) — indirect call composition
/// (object-verified callq *-0x28(%rax)).
#[inline]
unsafe fn crypto_sig_keysize(tfm: *mut crypto_sig) -> c_uint {
    let alg = unsafe { crypto_sig_alg(tfm) };
    let f: unsafe extern "C" fn(*mut crypto_sig) -> c_uint =
        unsafe { core::mem::transmute((*alg).key_size) };
    unsafe { f(tfm) }
}

/// sig_instance: container_of(inst, sig_instance, s.base) — @ 0x50.
#[inline]
unsafe fn sig_instance(inst: *mut crypto_instance) -> *mut sig_instance {
    (inst as *mut u8).wrapping_sub(0x50) as *mut sig_instance
}

/// sig_crypto_instance: &inst->s.base — @ 0x50.
#[inline]
unsafe fn sig_crypto_instance(inst: *mut sig_instance) -> *mut crypto_instance {
    (inst as *mut u8).wrapping_add(0x50) as *mut crypto_instance
}

// ---------------------------------------------------------------------------

/// crypto_sig_exit_tfm — exact; upstream-static.
unsafe extern "C" fn crypto_sig_exit_tfm(tfm: *mut crypto_tfm) {
    let sig = unsafe { __crypto_sig_tfm(tfm) };
    let alg = unsafe { crypto_sig_alg(sig) };

    let f: unsafe extern "C" fn(*mut crypto_sig) = unsafe { core::mem::transmute((*alg).exit) };
    unsafe { f(sig) };
}

/// crypto_sig_init_tfm — exact; upstream-static.
unsafe extern "C" fn crypto_sig_init_tfm(tfm: *mut crypto_tfm) -> c_int {
    let sig = unsafe { __crypto_sig_tfm(tfm) };
    let alg = unsafe { crypto_sig_alg(sig) };

    if unsafe { (*alg).exit }.is_some() {
        unsafe { (*tfm).exit = Some(crypto_sig_exit_tfm) };
    }

    if let Some(init) = unsafe { (*alg).init } {
        return unsafe { init(sig) };
    }

    0
}

/// crypto_sig_free_instance — exact; upstream-static.
unsafe extern "C" fn crypto_sig_free_instance(inst: *mut crypto_instance) {
    let sig = unsafe { sig_instance(inst) };

    let f: unsafe extern "C" fn(*mut sig_instance) = unsafe { core::mem::transmute((*sig).free) };
    unsafe { f(sig) };
}

/// crypto_sig_type — exact const static (object-verified 80-byte rodata
/// layout, tfmsize=0/algsize=0x48/type=7).
static crypto_sig_type: crypto_type = crypto_type {
    ctxsize: None,
    extsize: Some(crypto_alg_extsize),
    init_tfm: Some(crypto_sig_init_tfm),
    show: None,
    report: None,
    free: Some(crypto_sig_free_instance),
    destroy: None,
    type_: CRYPTO_ALG_TYPE_SIG,
    maskclear: !CRYPTO_ALG_TYPE_MASK,
    maskset: CRYPTO_ALG_TYPE_MASK,
    tfmsize: 0,    // offsetof(struct crypto_sig, base) — object-verified
    algsize: 0x48, // offsetof(struct sig_alg, base) — object-verified
};

/// crypto_alloc_sig — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_alloc_sig(
    alg_name: *const core::ffi::c_char,
    type_: u32,
    mask: u32,
) -> *mut crypto_sig {
    unsafe { crypto_alloc_tfm_node(alg_name, &crypto_sig_type, type_, mask, -1) as *mut crypto_sig }
}
kernel::export_c_symbol_gpl!(crypto_alloc_sig);

/// sig_default_sign — exact; upstream-static.
unsafe extern "C" fn sig_default_sign(
    _tfm: *mut crypto_sig,
    _src: *const c_void,
    _slen: c_uint,
    _dst: *mut c_void,
    _dlen: c_uint,
) -> c_int {
    -38 // -ENOSYS
}

/// sig_default_verify — exact; upstream-static.
unsafe extern "C" fn sig_default_verify(
    _tfm: *mut crypto_sig,
    _src: *const c_void,
    _slen: c_uint,
    _dst: *const c_void,
    _dlen: c_uint,
) -> c_int {
    -38 // -ENOSYS
}

/// sig_default_set_key — exact; upstream-static.
unsafe extern "C" fn sig_default_set_key(
    _tfm: *mut crypto_sig,
    _key: *const c_void,
    _keylen: c_uint,
) -> c_int {
    -38 // -ENOSYS
}

/// sig_default_size — exact; upstream-static.
/// DIV_ROUND_UP_POW2(n, 8) = n/8 + !!(n & 7) — the macro evaluates n
/// TWICE: crypto_sig_keysize is an indirect call evaluated twice exactly
/// as upstream (object-verified double callq — no CSE possible across
/// side-effecting indirect calls).
unsafe extern "C" fn sig_default_size(tfm: *mut crypto_sig) -> c_uint {
    unsafe { crypto_sig_keysize(tfm) / 8 + c_uint::from(crypto_sig_keysize(tfm) & 7 != 0) }
}

/// sig_prepare_alg — exact; upstream-static. Default installation order
/// and EINVAL branches object-verified.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn sig_prepare_alg(alg: *mut sig_alg) -> c_int {
    let base = unsafe { &mut (*alg).base as *mut crypto_alg };

    if unsafe { (*alg).sign }.is_none() {
        unsafe { (*alg).sign = Some(sig_default_sign) };
    }
    if unsafe { (*alg).verify }.is_none() {
        unsafe { (*alg).verify = Some(sig_default_verify) };
    }
    if unsafe { (*alg).set_priv_key }.is_none() {
        unsafe { (*alg).set_priv_key = Some(sig_default_set_key) };
    }
    if unsafe { (*alg).set_pub_key }.is_none() {
        return -22; // -EINVAL
    }
    if unsafe { (*alg).key_size }.is_none() {
        return -22; // -EINVAL
    }
    if unsafe { (*alg).max_size }.is_none() {
        unsafe { (*alg).max_size = Some(sig_default_size) };
    }
    if unsafe { (*alg).digest_size }.is_none() {
        unsafe { (*alg).digest_size = Some(sig_default_size) };
    }

    unsafe { (*base).cra_type = &crypto_sig_type };
    unsafe {
        (*base).cra_flags = ((*base).cra_flags & !CRYPTO_ALG_TYPE_MASK) | CRYPTO_ALG_TYPE_SIG
    };

    0
}

/// crypto_register_sig — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_register_sig(alg: *mut sig_alg) -> c_int {
    let base = unsafe { &mut (*alg).base as *mut crypto_alg };

    let err = unsafe { sig_prepare_alg(alg) };
    if err != 0 {
        return err;
    }

    unsafe { crypto_register_alg(base) }
}
kernel::export_c_symbol_gpl!(crypto_register_sig);

/// crypto_unregister_sig — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_unregister_sig(alg: *mut sig_alg) {
    unsafe { crypto_unregister_alg(&mut (*alg).base) };
}
kernel::export_c_symbol_gpl!(crypto_unregister_sig);

/// sig_register_instance — exact. WARN_ON zero-byte pure condition.
#[no_mangle]
pub unsafe extern "C" fn sig_register_instance(
    tmpl: *mut c_void,
    inst: *mut sig_instance,
) -> c_int {
    if unsafe { (*inst).free }.is_none() {
        return -22; // -EINVAL
    }

    let err = unsafe { sig_prepare_alg(&mut (*inst).u as *mut sig_instance_u as *mut sig_alg) };
    if err != 0 {
        return err;
    }

    unsafe { crypto_register_instance(tmpl, sig_crypto_instance(inst)) }
}
kernel::export_c_symbol_gpl!(sig_register_instance);

/// crypto_grab_sig — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_grab_sig(
    spawn: *mut crypto_sig_spawn,
    inst: *mut crypto_instance,
    name: *const core::ffi::c_char,
    type_: u32,
    mask: u32,
) -> c_int {
    unsafe { (*spawn).base.frontend = &crypto_sig_type };
    unsafe { crypto_grab_spawn(&mut (*spawn).base, inst, name, type_, mask) }
}
kernel::export_c_symbol_gpl!(crypto_grab_sig);

// ---------------------------------------------------------------------------
// MODULE_LICENSE("GPL") / MODULE_DESCRIPTION — exact .modinfo emission.

#[used]
#[link_section = ".modinfo"]
static MODINFO_FILE: [u8; 20] = *b"sig.file=crypto/sig\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_LICENSE: [u8; 16] = *b"sig.license=GPL\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_DESCRIPTION: [u8; 48] = *b"sig.description=Public Key Signature Algorithms\0";

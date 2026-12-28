// SPDX-License-Identifier: GPL-2.0-or-later
//! crypto/rng.c — exact Rust transcription (batch 0222).
//!
//! Random Number Generator type registration + the default-stdrng global
//! state machinery (mutex-protected singleton with refcount).
//!
//! Composition resolutions (object-verified against pristine rng.o):
//! - rng_alg: generate@0, seed@8, set_ent@0x10, seedsize@0x18, base@0x20
//!   (algsize 0x20 — object-verified: seedsize test cmpl 0x18, base
//!   leaq 0x20, cra_type abs 0x160 = 0x20+0x140, cra_flags abs 0x40).
//! - crypto_rng.base @ 0 — tfm ptr == rng ptr (tfmsize 0).
//! - crypto_rng_type rodata: type=0xc (CRYPTO_ALG_TYPE_RNG), maskset=0xf,
//!   tfmsize=0, algsize=0x20 — object-verified.
//! - seedsize > PAGE_SIZE/8 test: cmpl $0x200 — 4096/8 exact.
//! - DEFINE_MUTEX(crypto_default_rng_lock): all-zero static composition
//!   (DEBUG_LOCK_ALLOC unset — batch extable precedent), 24 bytes .bss
//!   exactly as pristine.
//! - get_random_bytes_wait composition: wait_for_random_bytes() extern
//!   THEN get_random_bytes(buf, len) extern, return wait's status —
//!   object-verified call sequence.
//! - kmalloc(slen, GFP_KERNEL): dynamic-size direct __kmalloc_noprof,
//!   GFP_KERNEL 0xcc0 bindgen-verified.
//! - CONFIG_CRYPTO_RNG undefined (RNG2 is the built-in symbol):
//!   crypto_del_default_rng compiles to the header stub returning 0 —
//!   rng_exit therefore compiles empty (endbr64+ret, object-verified);
//!   the real del_default_rng is absent from the pristine object exactly
//!   as the migrated artifact. module_exit for built-in emits only the
//!   annotated .exit.text function, no registration section.
//! - WARN_ON/seedsize guards: pure conditions. IS_ERR/PTR_ERR: standard
//!   MAX_ERRNO composition.

#![allow(dead_code)]
#![allow(non_upper_case_globals)]
#![allow(private_interfaces)]

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_void};

// ---------------------------------------------------------------------------
// exact-layout mirrors (precedent: cipher/kpp/sig batches).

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

/// include/crypto/rng.h — struct crypto_rng: base at offset 0.
#[repr(C)]
pub struct crypto_rng {
    base: crypto_tfm,
}

/// include/crypto/internal/rng.h — struct rng_alg, exact field order.
#[repr(C)]
pub struct rng_alg {
    generate: Option<unsafe extern "C" fn(*mut crypto_rng, *const u8, c_uint, *mut u8, c_uint) -> c_int>,
    seed: Option<unsafe extern "C" fn(*mut crypto_rng, *const u8, c_uint) -> c_int>,
    set_ent: Option<unsafe extern "C" fn(*mut crypto_rng, *const u8, c_uint)>,
    seedsize: c_uint,
    base: crypto_alg,
}

#[repr(C)]
struct crypto_type {
    ctxsize: Option<unsafe extern "C" fn(*mut crypto_alg, u32, u32) -> c_uint>,
    extsize: Option<unsafe extern "C" fn(*mut crypto_alg) -> c_uint>,
    init_tfm: Option<unsafe extern "C" fn(*mut crypto_tfm) -> c_int>,
    show: Option<unsafe extern "C" fn(*mut c_void, *mut crypto_alg)>,
    report: Option<unsafe extern "C" fn(*mut c_void, *mut crypto_alg) -> c_int>,
    free: Option<unsafe extern "C" fn(*mut c_void)>,
    destroy: Option<unsafe extern "C" fn(*mut crypto_alg)>,
    type_: c_uint,
    maskclear: c_uint,
    maskset: c_uint,
    tfmsize: c_uint,
    algsize: c_uint,
}

// ---------------------------------------------------------------------------

const CRYPTO_ALG_TYPE_MASK: u32 = 0x0000000f;
const CRYPTO_ALG_TYPE_RNG: u32 = 0x0000000c;
const GFP_KERNEL: c_uint = 3264; // 0xcc0 — bindgen-verified exact value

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
    fn crypto_register_alg(alg: *mut crypto_alg) -> c_int;
    fn crypto_unregister_alg(alg: *mut crypto_alg);
    fn crypto_destroy_tfm(alg: *mut crypto_rng, tfm: *mut crypto_tfm);
    fn __kmalloc_noprof(size: usize, flags: c_uint) -> *mut c_void;
    fn kfree_sensitive(p: *const c_void);
    fn wait_for_random_bytes() -> c_int;
    fn get_random_bytes(buf: *mut c_void, len: usize);
    fn mutex_lock(lock: *mut c_void);
    fn mutex_unlock(lock: *mut c_void);
}

// ---------------------------------------------------------------------------
// file-scope statics — exact upstream composition.

/// DEFINE_MUTEX(crypto_default_rng_lock) — all-zero static composition,
/// DEBUG_LOCK_ALLOC unset (extable batch precedent). 24 bytes .bss.
#[repr(C, align(8))]
struct MutexZero([u8; 24]);
unsafe impl Sync for MutexZero {}

static mut crypto_default_rng_lock: MutexZero = MutexZero([0; 24]);

static mut crypto_default_rng: *mut crypto_rng = core::ptr::null_mut();
static mut crypto_default_rng_refcnt: c_int = 0;

// ---------------------------------------------------------------------------
// upstream inline compositions (object-verified).

/// crypto_rng_tfm: &tfm->base — base @ 0, identity.
#[inline]
unsafe fn crypto_rng_tfm(tfm: *mut crypto_rng) -> *mut crypto_tfm {
    unsafe { &mut (*tfm).base }
}

/// __crypto_rng_alg: container_of(alg, rng_alg, base) — base @ 0x20.
#[inline]
unsafe fn __crypto_rng_alg(alg: *mut crypto_alg) -> *mut rng_alg {
    (alg as *mut u8).wrapping_sub(0x20) as *mut rng_alg
}

/// crypto_rng_alg — exact composition.
#[inline]
unsafe fn crypto_rng_alg(tfm: *mut crypto_rng) -> *mut rng_alg {
    unsafe { __crypto_rng_alg((*crypto_rng_tfm(tfm)).__crt_alg) }
}

/// crypto_rng_seedsize: crypto_rng_alg(tfm)->seedsize.
#[inline]
unsafe fn crypto_rng_seedsize(tfm: *mut crypto_rng) -> c_int {
    unsafe { (*crypto_rng_alg(tfm)).seedsize as c_int }
}

/// crypto_rng_generate: crypto_rng_alg(tfm)->generate(tfm, ...) —
/// unconditional indirect call composition.
#[inline]
unsafe fn crypto_rng_generate(
    tfm: *mut crypto_rng,
    src: *const u8,
    slen: c_uint,
    dst: *mut u8,
    dlen: c_uint,
) -> c_int {
    let alg = unsafe { crypto_rng_alg(tfm) };
    let f: unsafe extern "C" fn(*mut crypto_rng, *const u8, c_uint, *mut u8, c_uint) -> c_int =
        unsafe { core::mem::transmute((*alg).generate) };
    unsafe { f(tfm, src, slen, dst, dlen) }
}

/// crypto_rng_get_bytes: crypto_rng_generate(tfm, NULL, 0, rdata, dlen).
#[inline]
unsafe fn crypto_rng_get_bytes(tfm: *mut crypto_rng, rdata: *mut u8, dlen: c_uint) -> c_int {
    unsafe { crypto_rng_generate(tfm, core::ptr::null(), 0, rdata, dlen) }
}

/// crypto_free_rng: crypto_destroy_tfm(tfm, crypto_rng_tfm(tfm)).
#[inline]
unsafe fn crypto_free_rng(tfm: *mut crypto_rng) {
    unsafe { crypto_destroy_tfm(tfm, crypto_rng_tfm(tfm)) };
}

/// get_random_bytes_wait — exact upstream inline composition.
#[inline]
unsafe fn get_random_bytes_wait(buf: *mut c_void, nbytes: usize) -> c_int {
    let ret = unsafe { wait_for_random_bytes() };
    unsafe { get_random_bytes(buf, nbytes) };
    ret
}

/// IS_ERR — standard MAX_ERRNO composition (u>= -4095 unsigned).
#[inline]
fn is_err(ptr: *const c_void) -> bool {
    (ptr as usize) >= (-4095isize) as usize
}

/// PTR_ERR — pointer-as-error extraction.
#[inline]
fn ptr_err(ptr: *const c_void) -> c_int {
    ptr as usize as isize as c_int
}

// ---------------------------------------------------------------------------

/// crypto_rng_reset — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_rng_reset(
    tfm: *mut crypto_rng,
    seed: *const u8,
    slen: c_uint,
) -> c_int {
    let mut buf: *mut u8 = core::ptr::null_mut();
    let mut seed = seed;
    let mut err: c_int;

    if seed.is_null() && slen != 0 {
        buf = unsafe { __kmalloc_noprof(slen as usize, GFP_KERNEL) } as *mut u8;
        if buf.is_null() {
            return -12; // -ENOMEM
        }

        err = unsafe { get_random_bytes_wait(buf as *mut c_void, slen as usize) };
        if err != 0 {
            unsafe { kfree_sensitive(buf as *const c_void) };
            return err;
        }
        seed = buf;
    }

    let alg = unsafe { crypto_rng_alg(tfm) };
    let f: unsafe extern "C" fn(*mut crypto_rng, *const u8, c_uint) -> c_int =
        unsafe { core::mem::transmute((*alg).seed) };
    err = unsafe { f(tfm, seed, slen) };
    unsafe { kfree_sensitive(buf as *const c_void) };
    err
}
kernel::export_c_symbol_gpl!(crypto_rng_reset);

/// crypto_rng_init_tfm — exact; upstream-static.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn crypto_rng_init_tfm(_tfm: *mut crypto_tfm) -> c_int {
    0
}

/// crypto_rng_type — exact const static.
static crypto_rng_type: crypto_type = crypto_type {
    ctxsize: None,
    extsize: Some(crypto_alg_extsize),
    init_tfm: Some(crypto_rng_init_tfm),
    show: None,
    report: None,
    free: None,
    destroy: None,
    type_: CRYPTO_ALG_TYPE_RNG,
    maskclear: !CRYPTO_ALG_TYPE_MASK,
    maskset: CRYPTO_ALG_TYPE_MASK,
    tfmsize: 0,    // offsetof(struct crypto_rng, base) — object-verified
    algsize: 0x20, // offsetof(struct rng_alg, base) — object-verified
};

/// crypto_alloc_rng — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_alloc_rng(
    alg_name: *const core::ffi::c_char,
    type_: u32,
    mask: u32,
) -> *mut crypto_rng {
    unsafe { crypto_alloc_tfm_node(alg_name, &crypto_rng_type, type_, mask, -1) as *mut crypto_rng }
}
kernel::export_c_symbol_gpl!(crypto_alloc_rng);

/// crypto_get_default_rng — exact; upstream-static.
unsafe fn crypto_get_default_rng() -> c_int {
    let mut err: c_int;

    unsafe { mutex_lock(core::ptr::addr_of_mut!(crypto_default_rng_lock) as *mut c_void) };
    if unsafe { crypto_default_rng }.is_null() {
        let rng = unsafe {
            crypto_alloc_rng(b"stdrng\0".as_ptr() as *const core::ffi::c_char, 0, 0)
        };
        err = ptr_err(rng as *const c_void);
        if is_err(rng as *const c_void) {
            unsafe { mutex_unlock(core::ptr::addr_of_mut!(crypto_default_rng_lock) as *mut c_void) };
            return err;
        }

        err = unsafe { crypto_rng_reset(rng, core::ptr::null(), crypto_rng_seedsize(rng) as c_uint) };
        if err != 0 {
            unsafe { crypto_free_rng(rng) };
            unsafe { mutex_unlock(core::ptr::addr_of_mut!(crypto_default_rng_lock) as *mut c_void) };
            return err;
        }

        unsafe { crypto_default_rng = rng };
    }

    unsafe { crypto_default_rng_refcnt = crypto_default_rng_refcnt.wrapping_add(1) };
    err = 0;

    unsafe { mutex_unlock(core::ptr::addr_of_mut!(crypto_default_rng_lock) as *mut c_void) };

    err
}

/// crypto_put_default_rng — exact; upstream-static.
unsafe fn crypto_put_default_rng() {
    unsafe { mutex_lock(core::ptr::addr_of_mut!(crypto_default_rng_lock) as *mut c_void) };
    unsafe { crypto_default_rng_refcnt = crypto_default_rng_refcnt.wrapping_sub(1) };
    unsafe { mutex_unlock(core::ptr::addr_of_mut!(crypto_default_rng_lock) as *mut c_void) };
}

/// __crypto_stdrng_get_bytes — exact.
#[no_mangle]
pub unsafe extern "C" fn __crypto_stdrng_get_bytes(buf: *mut c_void, len: c_uint) -> c_int {
    let err = unsafe { crypto_get_default_rng() };
    if err != 0 {
        return err;
    }

    let err = unsafe { crypto_rng_get_bytes(crypto_default_rng, buf as *mut u8, len) };
    unsafe { crypto_put_default_rng() };
    err
}
kernel::export_c_symbol_gpl!(__crypto_stdrng_get_bytes);

/// rng_default_set_ent — exact; upstream-static (empty).
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn rng_default_set_ent(
    _tfm: *mut crypto_rng,
    _data: *const u8,
    _len: c_uint,
) {
}

/// crypto_register_rng — exact. prepare composition inline upstream
/// (no separate prepare function — direct transcription).
#[no_mangle]
pub unsafe extern "C" fn crypto_register_rng(alg: *mut rng_alg) -> c_int {
    let base = unsafe { &mut (*alg).base as *mut crypto_alg };

    if unsafe { (*alg).seedsize } > 4096 / 8 {
        return -22; // -EINVAL
    }

    unsafe { (*base).cra_type = &crypto_rng_type };
    unsafe {
        (*base).cra_flags = ((*base).cra_flags & !CRYPTO_ALG_TYPE_MASK) | CRYPTO_ALG_TYPE_RNG
    };

    if unsafe { (*alg).set_ent }.is_none() {
        unsafe { (*alg).set_ent = Some(rng_default_set_ent) };
    }

    unsafe { crypto_register_alg(base) }
}
kernel::export_c_symbol_gpl!(crypto_register_rng);

/// crypto_unregister_rng — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_unregister_rng(alg: *mut rng_alg) {
    unsafe { crypto_unregister_alg(&mut (*alg).base) };
}
kernel::export_c_symbol_gpl!(crypto_unregister_rng);

/// crypto_register_rngs — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_register_rngs(algs: *mut rng_alg, count: c_int) -> c_int {
    let mut i = 0;
    while i < count {
        let ret = unsafe { crypto_register_rng(algs.offset(i as isize)) };
        if ret != 0 {
            unsafe { crypto_unregister_rngs(algs, i) };
            return ret;
        }
        i = i.wrapping_add(1);
    }

    0
}
kernel::export_c_symbol_gpl!(crypto_register_rngs);

/// crypto_unregister_rngs — exact.
#[no_mangle]
pub unsafe extern "C" fn crypto_unregister_rngs(algs: *mut rng_alg, count: c_int) {
    let mut i = count.wrapping_sub(1);
    while i >= 0 {
        unsafe { crypto_unregister_rng(algs.offset(i as isize)) };
        i = i.wrapping_sub(1);
    }
}
kernel::export_c_symbol_gpl!(crypto_unregister_rngs);

/// rng_exit — exact; compiles empty (crypto_del_default_rng is the
/// header-zero stub in this config: err always 0, pr_err dead).
/// .exit.text emission exact; discarded at vmlinux link for built-in.
#[link_section = ".exit.text"]
#[no_mangle]
unsafe extern "C" fn rng_exit() {
    // err = 0 always; if(err) never — zero-code exactly as upstream.
}

// ---------------------------------------------------------------------------
// MODULE_LICENSE("GPL") / MODULE_DESCRIPTION — exact .modinfo emission.

#[used]
#[link_section = ".modinfo"]
static MODINFO_FILE: [u8; 20] = *b"rng.file=crypto/rng\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_LICENSE: [u8; 16] = *b"rng.license=GPL\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_DESCRIPTION: [u8; 40] = *b"rng.description=Random Number Generator\0";

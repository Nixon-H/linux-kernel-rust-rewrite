// SPDX-License-Identifier: GPL-2.0-or-later
//! crypto/cbc.c — exact Rust transcription (batch 0228).
//!
//! CBC mode template: xor-chain walking loops + shared-simple lskcipher
//! instantiation. Mirrors/layouts identical to ecb (batch 0227 banking).
//!
//! Composition resolutions (object-verified against pristine cbc.o):
//! - crypto_lskcipher_encrypt/decrypt are EXTERN calls in this config
//!   (not indirect-call inlines) — object ground truth.
//! - crypto_xor with dynamic size externs to __crypto_xor.
//! - blocksize composition: cipher tfm+0x20 ctx ptr, cipher+0x18 crt_alg,
//!   cra_blocksize at alg+0x24 — object-verified.
//! - is_power_of_2 upstream exact form: n - 1 < (n ^ (n - 1)) — matches
//!   pristine leaq -1/xorq/cmpq/jae sequence.
//! - statesize at inst+0x40 (alg+0x38), cra_blocksize at inst+0x6c
//!   (co.base.cra_blocksize = 0x48+0x24) — object-verified.
//! - encrypt/decrypt fn stores at alg+0x8/+0x10 — object-verified.
//! - FINAL flag testb $0x2 with cmov chain — wrapping loop arithmetic.
//! - create error path: free indirect call at inst+0 — object-verified.
//! - MAX_CIPHER_BLOCKSIZE = 16 — decrypt_inplace last_iv stack array.
//! - no import_ns modinfo entry (externs not namespace-exported).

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
// crypto_xor / memcpy / lskcipher crypt externs (cbc's walking-loop externs).

extern "C" {
    fn __crypto_xor(dst: *mut u8, src1: *const u8, src2: *const u8, size: c_uint);
    fn memcpy(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void;
    fn crypto_lskcipher_encrypt(
        tfm: *mut crypto_lskcipher,
        src: *const u8,
        dst: *mut u8,
        len: c_uint,
        iv: *mut u8,
        flags: u32,
    ) -> c_int;
    fn crypto_lskcipher_decrypt(
        tfm: *mut crypto_lskcipher,
        src: *const u8,
        dst: *mut u8,
        len: c_uint,
        iv: *mut u8,
        flags: u32,
    ) -> c_int;
}

const CRYPTO_LSKCIPHER_FLAG_FINAL: u32 = 0x2;
const MAX_CIPHER_BLOCKSIZE: usize = 16;
const EINVAL: c_int = 22;

/// crypto_lskcipher_blocksize — object-verified composition: tfm+0x18
/// crt_alg, cra_blocksize read at alg+0x24.
#[inline]
unsafe fn crypto_lskcipher_blocksize(tfm: *mut crypto_lskcipher) -> c_uint {
    let tfm = tfm as *mut crypto_tfm;
    unsafe { (*(*tfm).__crt_alg).cra_blocksize }
}

/// is_power_of_2 — exact upstream form (log2.h): n - 1 < (n ^ (n - 1)).
/// unsigned-long wrapping arithmetic — object-verified against pristine
/// leaq -1/xorq/cmpq/jae sequence.
#[inline]
fn is_power_of_2(n: usize) -> bool {
    n.wrapping_sub(1) < (n ^ n.wrapping_sub(1))
}

// ---------------------------------------------------------------------------
// crypto_cbc_encrypt_segment — upstream-exact walking loop: xor iv, encrypt
// iv→dst, copy dst back to iv. Wrapping arithmetic throughout.

unsafe fn crypto_cbc_encrypt_segment(
    tfm: *mut crypto_lskcipher,
    mut src: *const u8,
    mut dst: *mut u8,
    mut nbytes: c_uint,
    iv: *mut u8,
) -> c_int {
    let bsize = unsafe { crypto_lskcipher_blocksize(tfm) };

    while nbytes >= bsize {
        unsafe {
            __crypto_xor(iv, iv, src, bsize);
            crypto_lskcipher_encrypt(tfm, iv, dst, bsize, core::ptr::null_mut(), 0);
            memcpy(iv as *mut c_void, dst as *const c_void, bsize as usize);
            src = src.add(bsize as usize);
            dst = dst.add(bsize as usize);
        }
        nbytes = nbytes.wrapping_sub(bsize);
    }

    nbytes as c_int
}

// ---------------------------------------------------------------------------
// crypto_cbc_encrypt_inplace — upstream-exact in-place variant.

unsafe fn crypto_cbc_encrypt_inplace(
    tfm: *mut crypto_lskcipher,
    mut src: *mut u8,
    mut nbytes: c_uint,
    oiv: *mut u8,
) -> c_int {
    let bsize = unsafe { crypto_lskcipher_blocksize(tfm) };
    let mut iv = oiv;

    if nbytes < bsize {
        return nbytes as c_int;
    }

    loop {
        unsafe {
            __crypto_xor(src, src, iv, bsize);
            crypto_lskcipher_encrypt(tfm, src, src, bsize, core::ptr::null_mut(), 0);
        }
        iv = src;

        src = unsafe { src.add(bsize as usize) };
        nbytes = nbytes.wrapping_sub(bsize);
        if nbytes < bsize {
            break;
        }
    }

    unsafe {
        memcpy(oiv as *mut c_void, iv as *const c_void, bsize as usize);
    }

    nbytes as c_int
}

// ---------------------------------------------------------------------------
// crypto_cbc_encrypt — dispatch wrapper: in-place vs segment; rem && final
// error composition.

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn crypto_cbc_encrypt(
    tfm: *mut crypto_lskcipher,
    src: *const u8,
    dst: *mut u8,
    len: c_uint,
    iv: *mut u8,
    flags: u32,
) -> c_int {
    let ctx = unsafe { crypto_lskcipher_ctx(tfm) } as *mut *mut crypto_lskcipher;
    let final_ = flags & CRYPTO_LSKCIPHER_FLAG_FINAL;
    let cipher = unsafe { *ctx };
    let rem;

    if core::ptr::eq(src, dst) {
        rem = unsafe { crypto_cbc_encrypt_inplace(cipher, dst, len, iv) };
    } else {
        rem = unsafe { crypto_cbc_encrypt_segment(cipher, src, dst, len, iv) };
    }

    if rem != 0 && final_ != 0 {
        -EINVAL
    } else {
        rem
    }
}

// ---------------------------------------------------------------------------
// crypto_cbc_decrypt_segment — upstream-exact: decrypt then xor with
// previous ciphertext block.

unsafe fn crypto_cbc_decrypt_segment(
    tfm: *mut crypto_lskcipher,
    mut src: *const u8,
    mut dst: *mut u8,
    mut nbytes: c_uint,
    oiv: *mut u8,
) -> c_int {
    let bsize = unsafe { crypto_lskcipher_blocksize(tfm) };
    let mut iv = oiv as *const u8;

    if nbytes < bsize {
        return nbytes as c_int;
    }

    loop {
        unsafe {
            crypto_lskcipher_decrypt(tfm, src, dst, bsize, core::ptr::null_mut(), 0);
            __crypto_xor(dst, dst, iv, bsize);
        }
        iv = src;

        src = unsafe { src.add(bsize as usize) };
        dst = unsafe { dst.add(bsize as usize) };
        nbytes = nbytes.wrapping_sub(bsize);
        if nbytes < bsize {
            break;
        }
    }

    unsafe {
        memcpy(oiv as *mut c_void, iv as *const c_void, bsize as usize);
    }

    nbytes as c_int
}

// ---------------------------------------------------------------------------
// crypto_cbc_decrypt_inplace — upstream-exact reverse walk with last_iv
// snapshot.

unsafe fn crypto_cbc_decrypt_inplace(
    tfm: *mut crypto_lskcipher,
    mut src: *mut u8,
    mut nbytes: c_uint,
    iv: *mut u8,
) -> c_int {
    let bsize = unsafe { crypto_lskcipher_blocksize(tfm) };
    let mut last_iv = [0u8; MAX_CIPHER_BLOCKSIZE];

    if nbytes < bsize {
        return nbytes as c_int;
    }

    // Start of the last block: src += nbytes - (nbytes & (bsize - 1)) - bsize.
    src = unsafe {
        src.add(
            (nbytes as usize)
                .wrapping_sub(nbytes as usize & (bsize as usize).wrapping_sub(1))
                .wrapping_sub(bsize as usize),
        )
    };
    unsafe {
        memcpy(
            last_iv.as_mut_ptr() as *mut c_void,
            src as *const c_void,
            bsize as usize,
        );
    }

    loop {
        unsafe {
            crypto_lskcipher_decrypt(tfm, src, src, bsize, core::ptr::null_mut(), 0);
        }
        nbytes = nbytes.wrapping_sub(bsize);
        if nbytes < bsize {
            break;
        }
        unsafe {
            __crypto_xor(src, src, src.sub(bsize as usize), bsize);
            src = src.sub(bsize as usize);
        }
    }

    unsafe {
        __crypto_xor(src, src, iv, bsize);
        memcpy(iv as *mut c_void, last_iv.as_ptr() as *const c_void, bsize as usize);
    }

    nbytes as c_int
}

// ---------------------------------------------------------------------------
// crypto_cbc_decrypt — dispatch wrapper.

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn crypto_cbc_decrypt(
    tfm: *mut crypto_lskcipher,
    src: *const u8,
    dst: *mut u8,
    len: c_uint,
    iv: *mut u8,
    flags: u32,
) -> c_int {
    let ctx = unsafe { crypto_lskcipher_ctx(tfm) } as *mut *mut crypto_lskcipher;
    let final_ = flags & CRYPTO_LSKCIPHER_FLAG_FINAL;
    let cipher = unsafe { *ctx };
    let rem;

    if core::ptr::eq(src, dst) {
        rem = unsafe { crypto_cbc_decrypt_inplace(cipher, dst, len, iv) };
    } else {
        rem = unsafe { crypto_cbc_decrypt_segment(cipher, src, dst, len, iv) };
    }

    if rem != 0 && final_ != 0 {
        -EINVAL
    } else {
        rem
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn crypto_cbc_create(
    tmpl: *mut crypto_template,
    tb: *mut *mut c_void,
) -> c_int {
    let inst = unsafe { lskcipher_alloc_instance_simple(tmpl, tb) };
    if is_err(inst as *const c_void) {
        return ptr_err(inst as *const c_void);
    }

    let alg = unsafe { &mut (*inst).u as *mut lskcipher_instance_u as *mut lskcipher_alg };
    let mut err: c_int = -EINVAL;
    if is_power_of_2(unsafe { (*alg).base.cra_blocksize } as usize)
        && unsafe { (*alg).statesize } == 0
    {
        unsafe {
            (*alg).encrypt = Some(crypto_cbc_encrypt);
            (*alg).decrypt = Some(crypto_cbc_decrypt);
        }
        err = unsafe { lskcipher_register_instance(tmpl, inst) };
        if err == 0 {
            return err;
        }
    }

    // out_free_inst — free indirect call at inst+0 (object-verified).
    unsafe {
        if let Some(free) = (*inst).free {
            free(inst);
        }
    }
    err
}

// ---------------------------------------------------------------------------
// template static — 208-byte object-verified composition (ecb banking).

static mut crypto_cbc_tmpl: crypto_template = crypto_template {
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
    create: Some(crypto_cbc_create),
    name: {
        let mut n = [0i8; 128];
        n[0] = b'c' as i8;
        n[1] = b'b' as i8;
        n[2] = b'c' as i8;
        n
    },
};

// ---------------------------------------------------------------------------
// module init/exit — no_mangle roots (rustc internalization cascade —
// batch 0227 finding) + initcall6 self-relative emission.

#[link_section = ".init.text"]
#[inline(never)]
#[no_mangle]
pub unsafe extern "C" fn crypto_cbc_module_init() -> c_int {
    unsafe { crypto_register_template(&raw mut crypto_cbc_tmpl) }
}

#[link_section = ".exit.text"]
#[inline(never)]
#[no_mangle]
pub unsafe extern "C" fn crypto_cbc_module_exit() {
    unsafe { crypto_unregister_template(&raw mut crypto_cbc_tmpl) }
}

core::arch::global_asm!(
    ".section \".initcall6.init\", \"a\"",
    "__initcall__kmod_cbc_crypto_cbc_module_init6:",
    ".long crypto_cbc_module_init - .",
    ".previous",
);

// ---------------------------------------------------------------------------
// MODULE_LICENSE/DESCRIPTION/ALIAS_CRYPTO — exact .modinfo emission.
// cbc has no import_ns entry (externs not namespace-imported).

#[used]
#[link_section = ".modinfo"]
static MODINFO_FILE: [u8; 20] = *b"cbc.file=crypto/cbc\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_LICENSE: [u8; 16] = *b"cbc.license=GPL\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_DESCRIPTION: [u8; 51] =
    *b"cbc.description=CBC block cipher mode of operation\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_ALIAS1: [u8; 14] = *b"cbc.alias=cbc\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_ALIAS2: [u8; 21] = *b"cbc.alias=crypto-cbc\0";

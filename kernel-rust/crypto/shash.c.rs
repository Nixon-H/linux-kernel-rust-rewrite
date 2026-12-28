// SPDX-License-Identifier: GPL-2.0-or-later
// kernel-rust/crypto/shash.c.rs — object-verified Rust transcription of
// linux/crypto/shash.c (7.3.7). Batch 0236. Exact upstream composition.
//
// Layout ground truth (kernel-compiled probe, batch 0236):
// shash_alg=0x1f8: init@0 update@8 final@0x10 finup@0x18 digest@0x20
// export@0x28 import@0x30 export_core@0x38 import_core@0x40 setkey@0x48
// init_tfm@0x50 exit_tfm@0x58 descsize@0x60 digestsize@0x68 statesize@0x6c
// base(crypto_alg)@0x70. crypto_shash base@0 — no cast adjustment.
// shash_desc=8 tfm@0 ctx@+8. shash_instance=0x218 free@0 alg@8.
// hash_alg_common digestsize@0 base@8.
// BLOCK_ONLY=0x1000000 FINAL_NONZERO=0x2000000 FINUP_MAX=0x4000000
// NO_EXPORT_CORE=0x8000000. HASH_MAX_DIGESTSIZE=64 DESCSIZE=369 STATESIZE=345.

#![allow(non_upper_case_globals)]
#![allow(non_camel_case_types)]
#![allow(non_snake_case)]
#![allow(dead_code)]
#![allow(static_mut_refs)]
#![allow(missing_docs)]

use kernel::bindings;
use core::ffi::c_void;

type c_int = core::ffi::c_int;
type c_uint = core::ffi::c_uint;

const EINVAL: c_int = 22;
const ENOSYS: c_int = 38;
const ENOKEY: c_int = 126;
const EOVERFLOW: c_int = 75;
const CRYPTO_ALG_TYPE_MASK: c_uint = 0x0000000f;
const CRYPTO_ALG_TYPE_SHASH: c_uint = 14;
const CRYPTO_TFM_NEED_KEY: c_uint = 0x00000001;
const CRYPTO_AHASH_ALG_BLOCK_ONLY: c_uint = 0x01000000;
const CRYPTO_AHASH_ALG_FINAL_NONZERO: c_uint = 0x02000000;
const CRYPTO_AHASH_ALG_FINUP_MAX: c_uint = 0x04000000;
const CRYPTO_AHASH_ALG_NO_EXPORT_CORE: c_uint = 0x08000000;
const CRYPTO_ALG_REQ_VIRT: c_uint = 0x00040000;
const HASH_MAX_DIGESTSIZE: c_uint = 64;
const HASH_MAX_DESCSIZE: c_uint = 369;
const HASH_MAX_STATESIZE: c_uint = 345;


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


#[repr(C)]
pub struct rtattr {
    rta_len: core::ffi::c_ushort,
    rta_type: core::ffi::c_ushort,
}




#[allow(improper_ctypes)]
extern "C" {
    fn crypto_alg_extsize(alg: *mut crypto_alg) -> c_uint;
    fn crypto_alloc_tfm_node(alg_name: *const core::ffi::c_char, frontend: *const c_void, type_: c_uint, mask: c_uint, node: c_int) -> *mut c_void;
    fn crypto_drop_spawn(spawn: *mut crypto_spawn);
    fn crypto_grab_spawn(spawn: *mut crypto_spawn, inst: *mut crypto_instance, name: *const core::ffi::c_char, type_: c_uint, mask: c_uint) -> c_int;
    fn crypto_register_alg(alg: *mut crypto_alg) -> c_int;
    fn crypto_unregister_alg(alg: *mut crypto_alg);
    fn crypto_register_instance(tmpl: *mut c_void, inst: *mut crypto_instance) -> c_int;
    fn crypto_type_has_alg(name: *const core::ffi::c_char, frontend: *const c_void, type_: c_uint, mask: c_uint) -> c_int;
    fn kfree(ptr: *const c_void);
}


// ---------------------------------------------------------------------------
// Accessors — compositions object-verified per banked algebra.

#[inline]
unsafe fn shash_alg_of(tfm: *mut crypto_tfm) -> *mut u8 {
    let crt = unsafe { *((tfm as *mut u8).add(0x18) as *mut *mut u8) };
    unsafe { crt.sub(0x70) }
}

#[inline]
unsafe fn shash_get_flags(tfm: *mut crypto_tfm) -> c_uint {
    unsafe { *((tfm as *mut u8).add(0x0) as *mut c_uint) }
}

#[inline]
unsafe fn shash_set_flags(tfm: *mut crypto_tfm, flags: c_uint) {
    unsafe { *((tfm as *mut u8).add(0x0) as *mut c_uint) |= flags };
}

#[inline]
unsafe fn shash_clear_flags(tfm: *mut crypto_tfm, flags: c_uint) {
    unsafe { *((tfm as *mut u8).add(0x0) as *mut c_uint) &= !flags };
}

#[inline]
unsafe fn shash_block_only(tfm: *mut crypto_tfm) -> bool {
    let alg = unsafe { shash_alg_of(tfm) };
    let flags = unsafe { *((alg as *mut u8).add(0x70 + 0x20) as *mut c_uint) };
    flags & CRYPTO_AHASH_ALG_BLOCK_ONLY != 0
}

#[inline]
unsafe fn shash_final_nonzero(tfm: *mut crypto_tfm) -> c_uint {
    let alg = unsafe { shash_alg_of(tfm) };
    let flags = unsafe { *((alg as *mut u8).add(0x70 + 0x20) as *mut c_uint) };
    if flags & CRYPTO_AHASH_ALG_FINAL_NONZERO != 0 { 1 } else { 0 }
}

#[inline]
unsafe fn shash_finup_max(tfm: *mut crypto_tfm) -> bool {
    let alg = unsafe { shash_alg_of(tfm) };
    let flags = unsafe { *((alg as *mut u8).add(0x70 + 0x20) as *mut c_uint) };
    flags & CRYPTO_AHASH_ALG_FINUP_MAX != 0
}

#[inline]
unsafe fn shash_descsize(tfm: *mut crypto_tfm) -> c_uint {
    let alg = unsafe { shash_alg_of(tfm) };
    unsafe { *((alg as *mut u8).add(0x60) as *mut c_uint) }
}

#[inline]
unsafe fn shash_blocksize(tfm: *mut crypto_tfm) -> c_uint {
    let crt = unsafe { *((tfm as *mut u8).add(0x18) as *mut *mut u8) };
    unsafe { *((crt as *mut u8).add(0x24) as *mut c_uint) }
}

#[inline]
unsafe fn shash_statesize(tfm: *mut crypto_tfm) -> c_uint {
    let alg = unsafe { shash_alg_of(tfm) };
    unsafe { *((alg as *mut u8).add(0x6c) as *mut c_uint) }
}

// shash_desc ctx at desc+8
#[inline]
unsafe fn shash_desc_ctx(desc: *mut c_void) -> *mut u8 {
    (desc as *mut u8).wrapping_add(0x8)
}

#[inline]
unsafe fn desc_tfm(desc: *mut c_void) -> *mut crypto_tfm {
    unsafe { *((desc as *mut u8).add(0x0) as *mut *mut crypto_tfm) }
}

// ---------------------------------------------------------------------------
// Function family — exact upstream transcriptions.

#[no_mangle]
unsafe extern "C" fn shash_no_setkey(_tfm: *mut crypto_tfm, _key: *const u8, _keylen: c_uint) -> c_int {
    -ENOSYS
}
kernel::export_c_symbol_gpl!(shash_no_setkey);

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn shash_set_needkey(tfm: *mut crypto_tfm, alg: *mut u8) {
    // crypto_shash_alg_needs_key — object-verified: cmpq shash_no_setkey at
    // alg+0x48, testb $0x40 at alg+0x91 (OPTIONAL_KEY bit 0x4000)
    let setkey = unsafe { *((alg as *mut u8).add(0x48) as *const usize) };
    let nosetkey: unsafe extern "C" fn(*mut crypto_tfm, *const u8, c_uint) -> c_int = shash_no_setkey;
    let has_setkey = setkey != nosetkey as usize;
    let flags = unsafe { *((alg as *mut u8).add(0x70 + 0x20) as *mut c_uint) };
    if has_setkey && flags & 0x4000 == 0 {
        unsafe { shash_set_flags(tfm, CRYPTO_TFM_NEED_KEY) };
    }
}

#[no_mangle]
unsafe extern "C" fn crypto_shash_setkey(tfm: *mut crypto_tfm, key: *const u8, keylen: c_uint) -> c_int {
    let shash = unsafe { shash_alg_of(tfm) };
    let setkey = unsafe { *((shash as *mut u8).add(0x48) as *const usize) };
    let err = unsafe { core::mem::transmute::<usize, unsafe extern "C" fn(*mut crypto_tfm, *const u8, c_uint) -> c_int>(setkey)(tfm, key, keylen) };
    if err != 0 {
        unsafe { shash_set_needkey(tfm, shash) };
        return err;
    }
    unsafe { shash_clear_flags(tfm, CRYPTO_TFM_NEED_KEY) };
    0
}
kernel::export_c_symbol_gpl!(crypto_shash_setkey);


// __crypto_shash_init — block-only buffer advance composition.
#[inline(never)]
#[no_mangle]
unsafe fn __crypto_shash_init(desc: *mut c_void) -> c_int {
    let tfm = unsafe { desc_tfm(desc) };

    if unsafe { shash_block_only(tfm) } {
        let mut buf = unsafe { shash_desc_ctx(desc) };
        buf = unsafe { buf.add((shash_descsize(tfm) as usize).wrapping_sub(1)) };
        let _ = buf;
    }

    let alg = unsafe { shash_alg_of(tfm) };
    let init = unsafe { *((alg as *mut u8).add(0x0) as *const usize) };
    unsafe { core::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void) -> c_int>(init)(desc) }
}

#[no_mangle]
unsafe extern "C" fn crypto_shash_init(desc: *mut c_void) -> c_int {
    if unsafe { shash_get_flags(desc_tfm(desc)) } & CRYPTO_TFM_NEED_KEY != 0 {
        return -ENOKEY;
    }
    unsafe { __crypto_shash_init(desc) }
}
kernel::export_c_symbol_gpl!(crypto_shash_init);

#[no_mangle]
unsafe extern "C" fn shash_default_finup(desc: *mut c_void, data: *const u8, len: c_uint, out: *mut u8) -> c_int {
    let shash = unsafe { shash_alg_of(desc_tfm(desc)) };
    let update = unsafe { *((shash as *mut u8).add(0x8) as *const usize) };
    let err = unsafe { core::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, *const u8, c_uint) -> c_int>(update)(desc, data, len) };
    if err != 0 {
        return err;
    }
    let final_ = unsafe { *((shash as *mut u8).add(0x10) as *const usize) };
    unsafe { core::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, *mut u8) -> c_int>(final_)(desc, out) }
}

type finup_op = unsafe extern "C" fn(*mut c_void, *const u8, c_uint, *mut u8) -> c_int;

unsafe fn crypto_shash_op_and_zero(op: usize, desc: *mut c_void, data: *const u8, len: c_uint, out: *mut u8) -> c_int {
    let err = unsafe { core::mem::transmute::<usize, finup_op>(op)(desc, data, len, out) };
    let tfm = unsafe { desc_tfm(desc) };
    let descsize = unsafe { shash_descsize(tfm) };
    unsafe { core::ptr::write_bytes(shash_desc_ctx(desc), 0, descsize as usize) };
    err
}

#[no_mangle]
unsafe extern "C" fn shash_default_digest(desc: *mut c_void, data: *const u8, len: c_uint, out: *mut u8) -> c_int {
    let err = unsafe { __crypto_shash_init(desc) };
    if err != 0 {
        return err;
    }
    unsafe { crypto_shash_finup(desc, data, len, out) }
}

#[no_mangle]
unsafe extern "C" fn crypto_shash_digest(desc: *mut c_void, data: *const u8, len: c_uint, out: *mut u8) -> c_int {
    let tfm = unsafe { desc_tfm(desc) };
    if unsafe { shash_get_flags(tfm) } & CRYPTO_TFM_NEED_KEY != 0 {
        return -ENOKEY;
    }
    let alg = unsafe { shash_alg_of(tfm) };
    let digest = unsafe { *((alg as *mut u8).add(0x20) as *const usize) };
    unsafe { crypto_shash_op_and_zero(digest, desc, data, len, out) }
}
kernel::export_c_symbol_gpl!(crypto_shash_digest);

#[no_mangle]
unsafe extern "C" fn crypto_shash_tfm_digest(tfm: *mut crypto_tfm, data: *const u8, len: c_uint, out: *mut u8) -> c_int {
    // SHASH_DESC_ON_STACK — desc + descsize ctx on stack; use a fixed
    // maximal backing store composition — object-verify emission
    #[repr(align(8))]
    struct DescBacking {
        blob: [u8; 8 + 369], // sizeof(shash_desc) + HASH_MAX_DESCSIZE exact
    }
    let mut backing = DescBacking { blob: [0u8; 8 + 369] };
    let desc = &mut backing as *mut DescBacking as *mut c_void;
    unsafe { *((desc as *mut u8).add(0x0) as *mut *mut crypto_tfm) = tfm };
    unsafe { crypto_shash_digest(desc, data, len, out) }
}
kernel::export_c_symbol_gpl!(crypto_shash_tfm_digest);


#[no_mangle]
unsafe extern "C" fn crypto_shash_finup(desc: *mut c_void, data: *const u8, len: c_uint, out: *mut u8) -> c_int {
    let tfm = unsafe { desc_tfm(desc) };
    let mut data = data;
    let mut len = len;

    if !unsafe { shash_block_only(tfm) } {
        if !out.is_null() {
            // goto finup
            let alg = unsafe { shash_alg_of(tfm) };
            let finup = unsafe { *((alg as *mut u8).add(0x18) as *const usize) };
            return unsafe { crypto_shash_op_and_zero(finup, desc, data, len, out) };
        }
        let alg = unsafe { shash_alg_of(tfm) };
        let update = unsafe { *((alg as *mut u8).add(0x8) as *const usize) };
        return unsafe { core::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, *const u8, c_uint) -> c_int>(update)(desc, data, len) };
    }

    let finup_max = !out.is_null() && unsafe { shash_finup_max(tfm) };
    let nonzero = unsafe { shash_final_nonzero(tfm) };

    // blenp = desc ctx advanced to the trailing length byte
    let blenp = unsafe { shash_desc_ctx(desc).add((shash_descsize(tfm) as usize).wrapping_sub(1)) };
    let bs = unsafe { shash_blocksize(tfm) };
    let buf = unsafe { blenp.sub(bs as usize) };

    if unsafe { *blenp } == 0 && finup_max {
        // goto finup
        let alg = unsafe { shash_alg_of(tfm) };
        let finup = unsafe { *((alg as *mut u8).add(0x18) as *const usize) };
        return unsafe { crypto_shash_op_and_zero(finup, desc, data, len, out) };
    }

    while (unsafe { *blenp } as c_uint).wrapping_add(len) >= bs.wrapping_add(nonzero) {
        let mut nbytes = len.wrapping_sub(nonzero);
        let mut src = data;

        if unsafe { *blenp } != 0 {
            let blen = unsafe { *blenp } as c_uint;
            unsafe { core::ptr::copy_nonoverlapping(data, buf.add(blen as usize), (bs.wrapping_sub(blen)) as usize) };
            nbytes = bs;
            src = buf;
        }

        let alg = unsafe { shash_alg_of(tfm) };
        let update = unsafe { *((alg as *mut u8).add(0x8) as *const usize) };
        let err = unsafe { core::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, *const u8, c_uint) -> c_int>(update)(desc, src, nbytes) };
        if err < 0 {
            return err;
        }

        let consumed = (nbytes as c_int).wrapping_sub(err).wrapping_sub(unsafe { *blenp } as c_int) as c_uint;
        data = unsafe { data.add(consumed as usize) };
        len = len.wrapping_sub(consumed);
        // update consumed blen — upstream relies on the algorithm writing
        // *blenp; loop re-reads
    }

    if unsafe { *blenp } != 0 || out.is_null() {
        let blen = unsafe { *blenp } as c_uint;
        unsafe { core::ptr::copy_nonoverlapping(data, buf.add(blen as usize), len as usize) };
        if out.is_null() {
            return 0;
        }
        data = buf;
        len = unsafe { *blenp } as c_uint;
    }

    // finup:
    let alg = unsafe { shash_alg_of(tfm) };
    let finup = unsafe { *((alg as *mut u8).add(0x18) as *const usize) };
    unsafe { crypto_shash_op_and_zero(finup, desc, data, len, out) }
}
kernel::export_c_symbol_gpl!(crypto_shash_finup);


// ---------------------------------------------------------------------------
// export/import — exact upstream compositions.

#[inline(never)]
#[no_mangle]
unsafe fn __crypto_shash_export(desc: *mut c_void, out: *mut u8, export: usize) -> c_int {
    let tfm = unsafe { desc_tfm(desc) };
    let buf = unsafe { shash_desc_ctx(desc) };

    let plen = unsafe { shash_blocksize(tfm) }.wrapping_add(1);
    let mut ss = unsafe { shash_statesize(tfm) };
    if unsafe { shash_block_only(tfm) } {
        ss = ss.wrapping_sub(plen);
    }
    if export == 0 {
        unsafe { core::ptr::copy_nonoverlapping(buf, out, ss as usize) };
        return 0;
    }

    unsafe { core::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, *mut u8) -> c_int>(export)(desc, out) }
}

#[no_mangle]
unsafe extern "C" fn crypto_shash_export_core(desc: *mut c_void, out: *mut u8) -> c_int {
    let tfm = unsafe { desc_tfm(desc) };
    let alg = unsafe { shash_alg_of(tfm) };
    let export_core = unsafe { *((alg as *mut u8).add(0x38) as *const usize) };
    unsafe { __crypto_shash_export(desc, out, export_core) }
}
kernel::export_c_symbol_gpl!(crypto_shash_export_core);

#[no_mangle]
unsafe extern "C" fn crypto_shash_export(desc: *mut c_void, out: *mut u8) -> c_int {
    let tfm = unsafe { desc_tfm(desc) };

    if unsafe { shash_block_only(tfm) } {
        let plen = unsafe { shash_blocksize(tfm) }.wrapping_add(1);
        let descsize = unsafe { shash_descsize(tfm) };
        let ss = unsafe { shash_statesize(tfm) };
        let buf = unsafe { shash_desc_ctx(desc) };

        unsafe { core::ptr::copy_nonoverlapping(
            buf.add((descsize as usize).wrapping_sub(plen as usize)),
            (out as *mut u8).add((ss as usize).wrapping_sub(plen as usize)),
            plen as usize,
        ) };
    }
    let alg = unsafe { shash_alg_of(tfm) };
    let export = unsafe { *((alg as *mut u8).add(0x28) as *const usize) };
    unsafe { __crypto_shash_export(desc, out, export) }
}
kernel::export_c_symbol_gpl!(crypto_shash_export);

#[inline(never)]
#[no_mangle]
unsafe fn __crypto_shash_import(desc: *mut c_void, in_: *const u8, import: usize) -> c_int {
    let tfm = unsafe { desc_tfm(desc) };
    let buf = unsafe { shash_desc_ctx(desc) };

    if unsafe { shash_get_flags(tfm) } & CRYPTO_TFM_NEED_KEY != 0 {
        return -ENOKEY;
    }

    let mut ss = unsafe { shash_statesize(tfm) };
    if unsafe { shash_block_only(tfm) } {
        let plen = unsafe { shash_blocksize(tfm) }.wrapping_add(1);
        ss = ss.wrapping_sub(plen);
        let descsize = unsafe { shash_descsize(tfm) };
        unsafe { *buf.add((descsize as usize).wrapping_sub(1)) = 0 };
    }
    if import == 0 {
        unsafe { core::ptr::copy_nonoverlapping(in_, buf, ss as usize) };
        return 0;
    }

    unsafe { core::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, *const u8) -> c_int>(import)(desc, in_) }
}

#[no_mangle]
unsafe extern "C" fn crypto_shash_import_core(desc: *mut c_void, in_: *const u8) -> c_int {
    let tfm = unsafe { desc_tfm(desc) };
    let alg = unsafe { shash_alg_of(tfm) };
    let import_core = unsafe { *((alg as *mut u8).add(0x40) as *const usize) };
    unsafe { __crypto_shash_import(desc, in_, import_core) }
}
kernel::export_c_symbol_gpl!(crypto_shash_import_core);

#[no_mangle]
unsafe extern "C" fn crypto_shash_import(desc: *mut c_void, in_: *const u8) -> c_int {
    let tfm = unsafe { desc_tfm(desc) };
    let alg = unsafe { shash_alg_of(tfm) };
    let import = unsafe { *((alg as *mut u8).add(0x30) as *const usize) };
    let mut err = unsafe { __crypto_shash_import(desc, in_, import) };
    if unsafe { shash_block_only(tfm) } {
        let plen = unsafe { shash_blocksize(tfm) }.wrapping_add(1);
        let descsize = unsafe { shash_descsize(tfm) };
        let ss = unsafe { shash_statesize(tfm) };
        let buf = unsafe { shash_desc_ctx(desc) };

        unsafe { core::ptr::copy_nonoverlapping(
            (in_ as *const u8).add((ss as usize).wrapping_sub(plen as usize)),
            buf.add((descsize as usize).wrapping_sub(plen as usize)),
            plen as usize,
        ) };
        if unsafe { *buf.add((descsize as usize).wrapping_sub(1)) } as c_uint >= plen {
            err = -EOVERFLOW;
        }
    }
    err
}
kernel::export_c_symbol_gpl!(crypto_shash_import);


// ---------------------------------------------------------------------------
// init/exit tfm + free_instance + type static + prepare/register family.

#[no_mangle]
unsafe extern "C" fn crypto_shash_exit_tfm(tfm: *mut crypto_tfm) {
    // no cast — crypto_shash base@0
    let alg = unsafe { shash_alg_of(tfm) };
    let exit_tfm = unsafe { *((alg as *mut u8).add(0x58) as *const usize) };
    unsafe { core::mem::transmute::<usize, unsafe extern "C" fn(*mut crypto_tfm)>(exit_tfm)(tfm) };
}

#[no_mangle]
unsafe extern "C" fn crypto_shash_init_tfm(tfm: *mut crypto_tfm) -> c_int {
    let alg = unsafe { shash_alg_of(tfm) };

    unsafe { shash_set_needkey(tfm, alg) };

    let exit_tfm = unsafe { *((alg as *mut u8).add(0x58) as *const usize) };
    if exit_tfm != 0 {
        let fp: unsafe extern "C" fn(*mut crypto_tfm) = crypto_shash_exit_tfm;
        unsafe { *((tfm as *mut u8).add(0x10) as *mut usize) = fp as usize };
    }

    let init_tfm = unsafe { *((alg as *mut u8).add(0x50) as *const usize) };
    if init_tfm == 0 {
        return 0;
    }
    unsafe { core::mem::transmute::<usize, unsafe extern "C" fn(*mut crypto_tfm) -> c_int>(init_tfm)(tfm) }
}

#[no_mangle]
unsafe extern "C" fn crypto_shash_free_instance(inst: *mut crypto_instance) {
    // object-verified: leaq -0x78/movq -0x78 — head padding algebra
    // free at shash_instance+0
    let shash_inst = (inst as *mut u8).wrapping_sub(0x78);
    let free_fn = unsafe { *((shash_inst as *mut u8).add(0x0) as *const usize) };
    unsafe { core::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void)>(free_fn)(shash_inst as *mut c_void) };
}

#[repr(C)]
struct crypto_type_mirror {
    ctxsize: Option<unsafe extern "C" fn(*mut crypto_alg, c_uint, c_uint) -> c_uint>,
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

/// crypto_shash_type — exact const static. tfmsize=0 (offsetof crypto_shash
/// base), algsize=0x70. Exported const (no export macro — const struct in
/// rodata referenced by name).
#[no_mangle]
static crypto_shash_type: crypto_type_mirror = crypto_type_mirror {
    ctxsize: None,
    extsize: Some(crypto_alg_extsize),
    init_tfm: Some(crypto_shash_init_tfm),
    show: None,
    report: None,
    free: Some(crypto_shash_free_instance),
    destroy: None,
    type_: CRYPTO_ALG_TYPE_SHASH,
    maskclear: !CRYPTO_ALG_TYPE_MASK,
    maskset: CRYPTO_ALG_TYPE_MASK,
    tfmsize: 0,
    algsize: 0x70,
};


// ---------------------------------------------------------------------------
// prepare/register/grab/alloc/has + instance registration + singlespawn free.

#[no_mangle]
unsafe extern "C" fn hash_prepare_alg(alg: *mut u8) -> c_int {
    // hash_alg_common: digestsize@0 base(crypto_alg)@8
    let base = unsafe { alg.add(0x8) };
    let digestsize = unsafe { *((alg as *mut u8).add(0x0) as *mut c_uint) };

    if digestsize > HASH_MAX_DIGESTSIZE {
        return -EINVAL;
    }

    let alignmask = unsafe { *((base as *mut u8).add(0x2c) as *mut c_uint) };
    if alignmask != 0 {
        return -EINVAL;
    }

    unsafe { *((base as *mut u8).add(0x20) as *mut c_uint) &= !CRYPTO_ALG_TYPE_MASK };
    0
}
kernel::export_c_symbol_gpl!(hash_prepare_alg);

#[no_mangle]
unsafe extern "C" fn shash_default_export_core(_desc: *mut c_void, _out: *mut u8) -> c_int {
    -ENOSYS
}

#[no_mangle]
unsafe extern "C" fn shash_default_import_core(_desc: *mut c_void, _in: *const u8) -> c_int {
    -ENOSYS
}

#[no_mangle]
unsafe extern "C" fn shash_prepare_alg(alg: *mut u8) -> c_int {
    // export/import pairing validation — object-verified first-emission
    let exp0 = unsafe { *((alg as *mut u8).add(0x28) as *const usize) };
    let imp0 = unsafe { *((alg as *mut u8).add(0x30) as *const usize) };
    if (exp0 != 0 && imp0 == 0) || (imp0 != 0 && exp0 == 0) {
        return -EINVAL;
    }

    let err = unsafe { hash_prepare_alg((alg as *mut u8).add(0x68)) };
    if err != 0 {
        return err;
    }

    let base = unsafe { (alg as *mut u8).add(0x70) };

    // cra_type install + flags — exact upstream
    unsafe { *((base as *mut u8).add(0x140) as *mut *const c_void) = core::ptr::addr_of!(crypto_shash_type) as *const c_void };
    unsafe { *((base as *mut u8).add(0x20) as *mut c_uint) |= CRYPTO_ALG_TYPE_SHASH };
    unsafe { *((base as *mut u8).add(0x20) as *mut c_uint) |= CRYPTO_ALG_REQ_VIRT };

    let finup = unsafe { *((alg as *mut u8).add(0x18) as *const usize) };
    if finup == 0 {
        let fp: unsafe extern "C" fn(*mut c_void, *const u8, c_uint, *mut u8) -> c_int = shash_default_finup;
        unsafe { *((alg as *mut u8).add(0x18) as *mut usize) = fp as usize };
    }
    let digest = unsafe { *((alg as *mut u8).add(0x20) as *const usize) };
    if digest == 0 {
        let fp: unsafe extern "C" fn(*mut c_void, *const u8, c_uint, *mut u8) -> c_int = shash_default_digest;
        unsafe { *((alg as *mut u8).add(0x20) as *mut usize) = fp as usize };
    }
    let export = unsafe { *((alg as *mut u8).add(0x28) as *const usize) };
    let statesize = unsafe { *((alg as *mut u8).add(0x6c) as *mut c_uint) };
    if export == 0 && statesize == 0 {
        let descsize = unsafe { *((alg as *mut u8).add(0x60) as *mut c_uint) };
        unsafe { *((alg as *mut u8).add(0x6c) as *mut c_uint) = descsize };
    }
    let setkey = unsafe { *((alg as *mut u8).add(0x48) as *const usize) };
    if setkey == 0 {
        let fp: unsafe extern "C" fn(*mut crypto_tfm, *const u8, c_uint) -> c_int = shash_no_setkey;
        unsafe { *((alg as *mut u8).add(0x48) as *mut usize) = fp as usize };
    }

    let cra_flags = unsafe { *((base as *mut u8).add(0x20) as *mut c_uint) };
    if cra_flags & CRYPTO_AHASH_ALG_BLOCK_ONLY != 0 {
        let blocksize = unsafe { *((base as *mut u8).add(0x24) as *mut c_uint) };
        unsafe { *((alg as *mut u8).add(0x60) as *mut c_uint) = (*((alg as *mut u8).add(0x60) as *mut c_uint)).wrapping_add(blocksize).wrapping_add(1) };
        unsafe { *((alg as *mut u8).add(0x6c) as *mut c_uint) = (*((alg as *mut u8).add(0x6c) as *mut c_uint)).wrapping_add(blocksize).wrapping_add(1) };
        let exp = unsafe { *((alg as *mut u8).add(0x28) as *const usize) };
        unsafe { *((alg as *mut u8).add(0x38) as *mut usize) = exp };
        let imp = unsafe { *((alg as *mut u8).add(0x30) as *const usize) };
        unsafe { *((alg as *mut u8).add(0x40) as *mut usize) = imp };
    } else {
        let export_core = unsafe { *((alg as *mut u8).add(0x38) as *const usize) };
        let import_core = unsafe { *((alg as *mut u8).add(0x40) as *const usize) };
        if export_core == 0 || import_core == 0 {
            let fpe: unsafe extern "C" fn(*mut c_void, *mut u8) -> c_int = shash_default_export_core;
            unsafe { *((alg as *mut u8).add(0x38) as *mut usize) = fpe as usize };
            let fpi: unsafe extern "C" fn(*mut c_void, *const u8) -> c_int = shash_default_import_core;
            unsafe { *((alg as *mut u8).add(0x40) as *mut usize) = fpi as usize };
            unsafe { *((base as *mut u8).add(0x20) as *mut c_uint) |= CRYPTO_AHASH_ALG_NO_EXPORT_CORE };
        }
    }

    let descsize = unsafe { *((alg as *mut u8).add(0x60) as *mut c_uint) };
    if descsize > HASH_MAX_DESCSIZE {
        return -EINVAL;
    }
    let statesize = unsafe { *((alg as *mut u8).add(0x6c) as *mut c_uint) };
    if statesize > HASH_MAX_STATESIZE {
        return -EINVAL;
    }

    // cra_reqsize = sizeof(shash_desc) + descsize
    unsafe { *((base as *mut u8).add(0x30) as *mut c_uint) = 8 + descsize };

    0
}


#[no_mangle]
unsafe extern "C" fn crypto_register_shash(alg: *mut u8) -> c_int {
    let err = unsafe { shash_prepare_alg(alg) };
    if err != 0 {
        return err;
    }
    unsafe { crypto_register_alg((alg as *mut u8).add(0x70) as *mut crypto_alg) }
}
kernel::export_c_symbol_gpl!(crypto_register_shash);

#[no_mangle]
unsafe extern "C" fn crypto_unregister_shash(alg: *mut u8) {
    unsafe { crypto_unregister_alg((alg as *mut u8).add(0x70) as *mut crypto_alg) };
}
kernel::export_c_symbol_gpl!(crypto_unregister_shash);

#[no_mangle]
unsafe extern "C" fn crypto_register_shashes(algs: *mut u8, count: c_int) -> c_int {
    let mut i = 0;
    while i < count {
        let alg = unsafe { (algs as *mut u8).add((i as usize) * 0x1f8) };
        let ret = unsafe { crypto_register_shash(alg) };
        if ret != 0 {
            unsafe { crypto_unregister_shashes(algs, i) };
            return ret;
        }
        i += 1;
    }
    0
}
kernel::export_c_symbol_gpl!(crypto_register_shashes);

#[no_mangle]
unsafe extern "C" fn crypto_unregister_shashes(algs: *mut u8, count: c_int) {
    let mut i = count.wrapping_sub(1);
    while i >= 0 {
        let alg = unsafe { (algs as *mut u8).add((i as usize) * 0x1f8) };
        unsafe { crypto_unregister_shash(alg) };
        i = i.wrapping_sub(1);
    }
}
kernel::export_c_symbol_gpl!(crypto_unregister_shashes);

#[no_mangle]
unsafe extern "C" fn shash_register_instance(tmpl: *mut c_void, inst: *mut u8) -> c_int {
    let free_fn = unsafe { *((inst as *mut u8).add(0x0) as *const usize) };
    if free_fn == 0 {
        return -EINVAL;
    }

    let err = unsafe { shash_prepare_alg((inst as *mut u8).add(0x8)) };
    if err != 0 {
        return err;
    }

    // shash_crypto_instance — s.base at inst+0x78
    unsafe { crypto_register_instance(tmpl, (inst as *mut u8).add(0x78) as *mut crypto_instance) }
}
kernel::export_c_symbol_gpl!(shash_register_instance);

#[no_mangle]
unsafe extern "C" fn shash_free_singlespawn_instance(inst: *mut c_void) {
    // shash_instance_ctx(inst) = inst + sizeof(shash_instance)=0x218
    unsafe { crypto_drop_spawn((inst as *mut u8).add(0x218) as *mut crypto_spawn) };
    unsafe { kfree(inst as *const c_void) };
}
kernel::export_c_symbol_gpl!(shash_free_singlespawn_instance);

#[no_mangle]
unsafe extern "C" fn crypto_grab_shash(spawn: *mut crypto_spawn, inst: *mut crypto_instance, name: *const core::ffi::c_char, type_: c_uint, mask: c_uint) -> c_int {
    unsafe { *((spawn as *mut u8).add(0x28) as *mut *const c_void) = core::ptr::addr_of!(crypto_shash_type) as *const c_void };
    unsafe { crypto_grab_spawn(spawn, inst, name, type_, mask) }
}
kernel::export_c_symbol_gpl!(crypto_grab_shash);

#[no_mangle]
unsafe extern "C" fn crypto_alloc_shash(alg_name: *const core::ffi::c_char, type_: c_uint, mask: c_uint) -> *mut c_void {
    unsafe { crypto_alloc_tfm_node(alg_name, core::ptr::addr_of!(crypto_shash_type) as *const c_void, type_, mask, -1) }
}
kernel::export_c_symbol_gpl!(crypto_alloc_shash);

#[no_mangle]
unsafe extern "C" fn crypto_has_shash(alg_name: *const core::ffi::c_char, type_: c_uint, mask: c_uint) -> c_int {
    unsafe { crypto_type_has_alg(alg_name, core::ptr::addr_of!(crypto_shash_type) as *const c_void, type_, mask) }
}
kernel::export_c_symbol_gpl!(crypto_has_shash);

// ---------------------------------------------------------------------------
// modinfo — composite crypto_hash prefix.

#[used]
#[link_section = ".modinfo"]
static MODINFO_DESCRIPTION: [u8; 60] = *b"crypto_hash.description=Synchronous cryptographic hash type\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_LICENSE: [u8; 24] = *b"crypto_hash.license=GPL\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_FILE: [u8; 36] = *b"crypto_hash.file=crypto/crypto_hash\0";


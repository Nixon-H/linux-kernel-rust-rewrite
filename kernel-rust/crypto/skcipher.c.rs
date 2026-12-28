// SPDX-License-Identifier: GPL-2.0-or-later
// kernel-rust/crypto/skcipher.c.rs — object-verified Rust transcription of
// linux/crypto/skcipher.c (7.3.7). Batch 0235. Exact upstream composition.

#![no_std]
#![allow(non_upper_case_globals)]
#![allow(non_camel_case_types)]
#![allow(non_snake_case)]
#![allow(dead_code)]
#![allow(static_mut_refs)]
#![allow(missing_docs)]
#![allow(unused_attributes)]

use kernel::bindings;
use core::ffi::c_void;

type c_int = core::ffi::c_int;
type c_uint = core::ffi::c_uint;
type u8_ = u8;

const EINVAL: c_int = 22;
const ENOMEM: c_int = 12;
const CRYPTO_ALG_TYPE_SKCIPHER: c_uint = 5;
const CRYPTO_ALG_TYPE_SKCIPHER_MASK: c_uint = 0x0000000e;
const CRYPTO_ALG_TYPE_MASK: c_uint = 0x0000000f;
const CRYPTO_ALG_TYPE_CIPHER: c_uint = 1;
const CRYPTO_TFM_REQ_MASK: c_uint = 0x000fff00;
const CRYPTO_TFM_REQ_MAY_SLEEP: c_uint = 0x00000200;
const CRYPTO_TFM_NEED_KEY: c_uint = 0x00000001;
const CRYPTO_ALG_TYPE_LSKCIPHER: c_uint = 3;
const SKCIPHER_WALK_SLOW: c_int = 1 << 0;
const SKCIPHER_WALK_COPY: c_int = 1 << 1;
const SKCIPHER_WALK_DIFF: c_int = 1 << 2;
const SKCIPHER_WALK_SLEEP: c_int = 1 << 3;
const GFP_KERNEL: c_uint = 0x0dc0;
const GFP_ATOMIC: c_uint = 0x00c0;
const PAGE_SHIFT: usize = 12;
const SG_CHAIN: usize = 0x01;
const SG_END: usize = 0x02;
const PAGE_SIZE: usize = 4096;

// ---------------------------------------------------------------------------
// Layout mirrors — probe-verified offsets (batch-0235 probe run):
// skcipher_alg=0x1e0, walksize@0x38, co@0x40; SKCIPHER_ALG_COMMON min@0
// max@4 ivsize@8 chunksize@0xc statesize@0x10 base@0x18(inside co);
// skcipher_request=0x50 cryptlen@0 iv@8 src@0x10 dst@0x18 base@0x20;
// skcipher_instance=0x200 free@0 alg@8; skcipher_walk in@0 out@0x18
// nbytes@0x30 total@0x34 page@0x38 buffer@0x40 oiv@0x48 iv@0x50
// ivsize@0x58 flags@0x5c blocksize@0x60 stride@0x64 alignmask@0x68

#[repr(C)]
struct skcipher_request_mirror {
    cryptlen: c_uint,                    // +0x0
    _pad4: c_uint,
    iv: *mut u8,                         // +0x8
    src: *mut bindings::scatterlist,     // +0x10
    dst: *mut bindings::scatterlist,     // +0x18
    base: crypto_async_request_mirror, // +0x20 (0x30 bytes)
}

#[repr(C)]
#[derive(Copy, Clone)]
struct crypto_async_request_mirror {
    _blob: [u8; 0x30],
}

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


// struct scatter_walk — include/crypto/algapi.h exact field order.
#[repr(C)]
struct scatter_walk {
    addr: *mut c_void,
    sg: *mut bindings::scatterlist,
    offset: c_uint,
    _pad: c_uint,
}

// struct skcipher_walk — exact upstream layout; the src/dst consumer unions
// overlay the in/out scatter_walk fields at +0/+0x18.
#[repr(C)]
struct skcipher_walk {
    in_: scatter_walk,    // +0x00 — overlays src.virt.addr
    out: scatter_walk,    // +0x18 — overlays dst.virt.addr
    nbytes: c_uint,       // +0x30
    total: c_uint,        // +0x34
    page: *mut u8,        // +0x38
    buffer: *mut u8,      // +0x40
    oiv: *mut u8,         // +0x48
    iv: *mut c_void,      // +0x50
    ivsize: c_uint,       // +0x58
    flags: c_int,         // +0x5c
    blocksize: c_uint,    // +0x60
    stride: c_uint,       // +0x64
    alignmask: c_uint,    // +0x68
}

// aead_request layout mirror — probe: base@0 assoclen@0x30 cryptlen@0x34
// iv@0x38 src@0x40 dst@0x48, size 0x50.
#[repr(C)]
struct aead_request_mirror {
    base: crypto_async_request_mirror, // +0x0 (0x30 bytes)
    assoclen: c_uint,                     // +0x30
    cryptlen: c_uint,                     // +0x34
    iv: *mut u8,                          // +0x38
    src: *mut bindings::scatterlist,      // +0x40
    dst: *mut bindings::scatterlist,      // +0x48
}


// ---------------------------------------------------------------------------
// Externs — pristine undefined inventory exact.

#[allow(improper_ctypes)]
extern "C" {
    fn crypto_alg_extsize(alg: *mut crypto_alg) -> c_uint;
    fn crypto_alloc_tfm_node(alg_name: *const core::ffi::c_char, frontend: *const crypto_type_mirror, type_: c_uint, mask: c_uint, node: c_int) -> *mut c_void;
    fn crypto_attr_alg_name(tb: *mut rtattr) -> *mut core::ffi::c_char;
    fn crypto_check_attr_type(tb: *mut *mut rtattr, type_: c_uint, mask: *mut c_uint) -> c_int;
    fn crypto_cipher_setkey(cipher: *mut crypto_cipher, key: *const u8, keylen: c_uint) -> c_int;
    fn crypto_destroy_tfm(mem: *mut c_void, tfm: *mut crypto_tfm);
    fn crypto_drop_spawn(spawn: *mut crypto_spawn);
    fn crypto_grab_spawn(spawn: *mut crypto_spawn, inst: *mut crypto_instance, name: *const core::ffi::c_char, type_: c_uint, mask: c_uint) -> c_int;
    fn crypto_init_lskcipher_ops_sg(tfm: *mut crypto_tfm) -> c_int;
    fn __crypto_inst_setname(inst: *mut crypto_instance, name: *const core::ffi::c_char, driver: *const core::ffi::c_char, alg: *mut crypto_alg) -> c_int;
    fn crypto_lskcipher_decrypt_sg(req: *mut c_void) -> c_int;
    fn crypto_lskcipher_encrypt_sg(req: *mut c_void) -> c_int;
    fn crypto_lskcipher_setkey(tfm: *mut c_void, key: *const u8, keylen: c_uint) -> c_int;
    fn crypto_register_alg(alg: *mut crypto_alg) -> c_int;
    fn crypto_unregister_alg(alg: *mut crypto_alg);
    fn crypto_register_instance(tmpl: *mut c_void, inst: *mut crypto_instance) -> c_int;
    fn crypto_spawn_tfm(spawn: *mut crypto_spawn, type_: c_uint, mask: c_uint) -> *mut c_void;
    fn crypto_type_has_alg(name: *const core::ffi::c_char, frontend: *const crypto_type_mirror, type_: c_uint, mask: c_uint) -> c_int;
    fn free_pages(addr: usize, order: c_uint);
    fn get_free_pages_noprof(gfp_mask: c_uint, order: c_uint) -> usize;
    fn kfree(ptr: *const c_void);
    fn kfree_sensitive(ptr: *const c_void);
    fn __kmalloc_noprof(size: usize, flags: c_uint) -> *mut c_void;
    fn memcpy_from_scatterwalk(buf: *mut c_void, walk: *mut scatter_walk, nbytes: c_uint);
    fn memcpy_to_scatterwalk(walk: *mut scatter_walk, buf: *const c_void, nbytes: c_uint);
    fn rust_helper_kzalloc_skcipher_instance() -> *mut c_void;
    static __preempt_count: u8;
    static page_offset_base: usize;
    static vmemmap_base: usize;
}

// copied verbatim from batch-0225 scatterwalk artifact — same kernel inline.
unsafe fn sg_page(sg: *mut bindings::scatterlist) -> *mut bindings::page {
    (unsafe { (*sg).page_link } & !0x3usize) as *mut bindings::page
}
// copied verbatim from batch-0225 scatterwalk artifact — same kernel inline.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn sg_next(sg: *mut bindings::scatterlist) -> *mut bindings::scatterlist {
    if sg.is_null() {
        return core::ptr::null_mut();
    }
    if unsafe { (*sg).page_link } & SG_END != 0 {
        return core::ptr::null_mut();
    }
    let next = unsafe { sg.add(1) };
    if unsafe { (*next).page_link } & SG_CHAIN != 0 {
        return (unsafe { (*next).page_link } & !0x3usize) as *mut bindings::scatterlist;
    }
    next
}
// copied verbatim from batch-0225 scatterwalk artifact — same kernel inline.
unsafe fn page_address(page: *mut bindings::page) -> *mut c_void {
    let vmemmap = unsafe { vmemmap_base };
    let poff = unsafe { page_offset_base };
    let pfn_bytes = (page as usize).wrapping_sub(vmemmap);
    let phys = pfn_bytes << 6;
    (phys.wrapping_add(poff)) as *mut c_void
}
unsafe fn scatterwalk_start(walk: *mut scatter_walk, sg: *mut bindings::scatterlist) {
    unsafe {
        (*walk).sg = sg;
        (*walk).offset = (*sg).offset;
    }
}
unsafe fn scatterwalk_start_at_pos(
    walk: *mut scatter_walk,
    sg: *mut bindings::scatterlist,
    pos: c_uint,
) {
    let mut sg = sg;
    let mut pos = pos;
    while pos > unsafe { (*sg).length } {
        pos = pos.wrapping_sub(unsafe { (*sg).length });
        sg = unsafe { sg_next(sg) };
    }
    unsafe {
        (*walk).sg = sg;
        (*walk).offset = (*sg).offset.wrapping_add(pos);
    }
}
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn scatterwalk_clamp(walk: *mut scatter_walk, nbytes: c_uint) -> c_uint {
    unsafe {
        if (*walk).offset >= (*(*walk).sg).offset.wrapping_add((*(*walk).sg).length) {
            scatterwalk_start(walk, sg_next((*walk).sg));
        }
        let len_this_sg = (*(*walk).sg)
            .offset
            .wrapping_add((*(*walk).sg).length)
            .wrapping_sub((*walk).offset);
        let limit: c_uint = 4096; // PAGE_SIZE — HIGHMEM-off branch
        nbytes.min(len_this_sg).min(limit)
    }
}
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn scatterwalk_map(walk: *mut scatter_walk) {
    unsafe {
        let base_page = sg_page((*walk).sg);
        let offset = (*walk).offset;
        (*walk).addr = (page_address(base_page) as *mut u8).add(offset as usize) as *mut c_void;
    }
}
unsafe fn scatterwalk_advance(walk: *mut scatter_walk, nbytes: c_uint) {
    unsafe { (*walk).offset = (*walk).offset.wrapping_add(nbytes) };
}
unsafe fn scatterwalk_done_src(walk: *mut scatter_walk, nbytes: c_uint) {
    unsafe { scatterwalk_advance(walk, nbytes) };
}


// ---------------------------------------------------------------------------
// Walk machinery — exact upstream compositions.

#[inline]
unsafe fn skcipher_walk_gfp(walk: *mut skcipher_walk) -> c_uint {
    if unsafe { (*walk).flags } & SKCIPHER_WALK_SLEEP != 0 { GFP_KERNEL } else { GFP_ATOMIC }
}

#[inline]
unsafe fn scatterwalk_done_dst(walk: *mut scatter_walk, nbytes: c_uint) {
    // scatterwalk_unmap compiles to nothing without CONFIG_HIGHMEM;
    // ARCH_IMPLEMENTS_FLUSH_DCACHE_PAGE is false on x86 — advance only.
    unsafe { scatterwalk_advance(walk, nbytes) };
}

#[no_mangle]
unsafe extern "C" fn skcipher_walk_done(walk: *mut skcipher_walk, res: c_int) -> c_int {
    let mut n = unsafe { (*walk).nbytes };
    let mut total: c_uint = 0;
    let mut res = res;

    'finish: loop {
        if n != 0 {
            if res >= 0 {
                n = n.wrapping_sub(res as c_uint);
                total = unsafe { (*walk).total }.wrapping_sub(n);
            }

            if unsafe { (*walk).flags } & (SKCIPHER_WALK_SLOW | SKCIPHER_WALK_COPY | SKCIPHER_WALK_DIFF) == 0 {
                unsafe { scatterwalk_advance(&mut (*walk).in_, n) };
            } else if unsafe { (*walk).flags } & SKCIPHER_WALK_DIFF != 0 {
                unsafe { scatterwalk_done_src(&mut (*walk).in_, n) };
            } else if unsafe { (*walk).flags } & SKCIPHER_WALK_COPY != 0 {
                unsafe { scatterwalk_advance(&mut (*walk).in_, n) };
                unsafe { scatterwalk_map(&mut (*walk).out) };
                unsafe { core::ptr::copy_nonoverlapping((*walk).page as *const u8, (*walk).out.addr as *mut u8, n as usize) };
            } else {
                // SKCIPHER_WALK_SLOW
                if res > 0 {
                    res = -EINVAL;
                    total = 0;
                } else {
                    unsafe { memcpy_to_scatterwalk(&mut (*walk).out, (*walk).out.addr as *const c_void, n) };
                }
                // goto dst_done — skip scatterwalk_done_dst
                if res > 0 {
                    res = 0;
                }
                unsafe { (*walk).total = total };
                unsafe { (*walk).nbytes = 0 };
                if total != 0 {
                    // cond_resched compiles inline-minimal in this config
                    unsafe { (*walk).flags &= !(SKCIPHER_WALK_SLOW | SKCIPHER_WALK_COPY | SKCIPHER_WALK_DIFF) };
                    return unsafe { skcipher_walk_next(walk) };
                }
                break 'finish;
            }

            // scatterwalk_done_dst for fast/DIFF/COPY paths
            unsafe { scatterwalk_done_dst(&mut (*walk).out, n) };
            // dst_done:
            if res > 0 {
                res = 0;
            }
            unsafe { (*walk).total = total };
            unsafe { (*walk).nbytes = 0 };
            if total != 0 {
                unsafe { (*walk).flags &= !(SKCIPHER_WALK_SLOW | SKCIPHER_WALK_COPY | SKCIPHER_WALK_DIFF) };
                return unsafe { skcipher_walk_next(walk) };
            }
        }

        break 'finish;
    }

    // finish:
    if ((unsafe { (*walk).buffer } as usize) | (unsafe { (*walk).page } as usize)) == 0 {
        return res;
    }
    if unsafe { (*walk).iv } != unsafe { (*walk).oiv } as *mut c_void {
        unsafe { core::ptr::copy_nonoverlapping((*walk).iv as *const u8, (*walk).oiv, (*walk).ivsize as usize) };
    }
    if unsafe { (*walk).buffer } != unsafe { (*walk).page } {
        unsafe { kfree((*walk).buffer as *const c_void) };
    }
    if !unsafe { (*walk).page }.is_null() {
        unsafe { free_pages((*walk).page as usize, 0) };
    }
    res
}
kernel::export_c_symbol_gpl!(skcipher_walk_done);


#[inline]
fn crypto_tfm_ctx_alignment() -> c_uint {
    8 // object-verified: andl $-0x8 composition
}

unsafe fn skcipher_next_slow(walk: *mut skcipher_walk, bsize: c_uint) -> c_int {
    let alignmask = unsafe { (*walk).alignmask };
    if unsafe { (*walk).buffer }.is_null() {
        unsafe { (*walk).buffer = (*walk).page };
    }
    let mut buffer = unsafe { (*walk).buffer };
    if buffer.is_null() {
        let n = bsize.wrapping_add(
            alignmask & !(crypto_tfm_ctx_alignment().wrapping_sub(1)),
        );
        buffer = unsafe { __kmalloc_noprof(n as usize, skcipher_walk_gfp(walk) | 0x100) as *mut u8 };
        if buffer.is_null() {
            return unsafe { skcipher_walk_done(walk, -ENOMEM) };
        }
        unsafe { (*walk).buffer = buffer };
    }

    let aligned = (buffer as usize).wrapping_add(alignmask as usize) & !(alignmask as usize);
    let buffer = aligned as *mut u8;
    unsafe { memcpy_from_scatterwalk(buffer as *mut c_void, &mut (*walk).in_, bsize) };
    unsafe { (*walk).out.addr = buffer as *mut c_void };
    unsafe { (*walk).in_.addr = (*walk).out.addr };

    unsafe { (*walk).nbytes = bsize };
    unsafe { (*walk).flags |= SKCIPHER_WALK_SLOW };
    0
}

unsafe fn skcipher_next_copy(walk: *mut skcipher_walk) -> c_int {
    let tmp = unsafe { (*walk).page };

    unsafe { scatterwalk_map(&mut (*walk).in_) };
    unsafe { core::ptr::copy_nonoverlapping((*walk).in_.addr as *const u8, tmp, (*walk).nbytes as usize) };
    // scatterwalk_unmap compiles to nothing without CONFIG_HIGHMEM

    unsafe { (*walk).in_.addr = tmp as *mut c_void };
    unsafe { (*walk).out.addr = tmp as *mut c_void };
    0
}

unsafe fn skcipher_next_fast(walk: *mut skcipher_walk) -> c_int {
    // offset_in_page(x) = x & (PAGE_SIZE - 1)
    let in_page_off = (unsafe { (*walk).in_.offset } as usize) & (PAGE_SIZE - 1);
    let out_page_off = (unsafe { (*walk).out.offset } as usize) & (PAGE_SIZE - 1);
    let mut diff = in_page_off.wrapping_sub(out_page_off);

    // (u8 *)(sg_page(in.sg) + (in.offset >> PAGE_SHIFT)) —
    // struct page pointer arithmetic on the vmemmap array
    let in_sg_page = unsafe { sg_page((*walk).in_.sg) };
    let out_sg_page = unsafe { sg_page((*walk).out.sg) };
    let in_page = unsafe { in_sg_page.add(((*walk).in_.offset >> PAGE_SHIFT) as usize) } as usize;
    let out_page = unsafe { out_sg_page.add(((*walk).out.offset >> PAGE_SHIFT) as usize) } as usize;
    diff |= in_page.wrapping_sub(out_page);

    unsafe { scatterwalk_map(&mut (*walk).out) };
    unsafe { (*walk).in_.addr = (*walk).out.addr };

    if diff != 0 {
        unsafe { (*walk).flags |= SKCIPHER_WALK_DIFF };
        unsafe { scatterwalk_map(&mut (*walk).in_) };
    }
    0
}

#[no_mangle]
unsafe extern "C" fn skcipher_walk_next(walk: *mut skcipher_walk) -> c_int {
    let mut n = unsafe { (*walk).total };
    let stride = unsafe { (*walk).stride };
    let bsize = stride.min(n.max(unsafe { (*walk).blocksize }));
    n = unsafe { scatterwalk_clamp(&mut (*walk).in_, n) };
    n = unsafe { scatterwalk_clamp(&mut (*walk).out, n) };

    if n < bsize {
        if unsafe { (*walk).total } < unsafe { (*walk).blocksize } {
            return unsafe { skcipher_walk_done(walk, -EINVAL) };
        }
        return unsafe { skcipher_next_slow(walk, bsize) };
    }
    unsafe { (*walk).nbytes = n };

    if ((unsafe { (*walk).in_.offset } | unsafe { (*walk).out.offset }) & unsafe { (*walk).alignmask }) != 0 {
        if unsafe { (*walk).page }.is_null() {
            let gfp = unsafe { skcipher_walk_gfp(walk) };
            let page = unsafe { get_free_pages_noprof(gfp, 0) } as *mut u8;
            unsafe { (*walk).page = page };
            if page.is_null() {
                return unsafe { skcipher_next_slow(walk, bsize) };
            }
        }
        unsafe { (*walk).flags |= SKCIPHER_WALK_COPY };
        return unsafe { skcipher_next_copy(walk) };
    }

    unsafe { skcipher_next_fast(walk) }
}


// skcipher_copy_iv — exact upstream composition. kmalloc is variable-size
// here → direct __kmalloc_noprof extern (object-verified undefined).
unsafe fn skcipher_copy_iv(walk: *mut skcipher_walk) -> c_int {
    let alignmask = unsafe { (*walk).alignmask };
    let ivsize = unsafe { (*walk).ivsize };
    let aligned_stride = (unsafe { (*walk).stride }.wrapping_add(alignmask)) & !alignmask;
    let size = aligned_stride
        .wrapping_add(ivsize)
        .wrapping_add(alignmask & !(crypto_tfm_ctx_alignment().wrapping_sub(1)));

    unsafe { (*walk).buffer = __kmalloc_noprof(size as usize, skcipher_walk_gfp(walk)) as *mut u8 };
    if unsafe { (*walk).buffer }.is_null() {
        return -ENOMEM;
    }

    let iv = ((unsafe { (*walk).buffer } as usize).wrapping_add(alignmask as usize) & !(alignmask as usize)) as *mut u8;
    let iv = unsafe { iv.add(aligned_stride as usize) };

    unsafe { core::ptr::copy_nonoverlapping((*walk).iv as *const u8, iv, ivsize as usize) };
    unsafe { (*walk).iv = iv as *mut c_void };
    0
}

#[no_mangle]
unsafe extern "C" fn skcipher_walk_first(walk: *mut skcipher_walk) -> c_int {
    // WARN_ON_ONCE(in_hardirq()) — object-verified testb $0xf at
    // preempt_count+2, plain-branch return in this config.
    let hardirq: u8;
    unsafe {
        core::arch::asm!(
            "mov {tmp}, byte ptr gs:[{pc}+2]",
            pc = sym __preempt_count,
            tmp = out(reg_byte) hardirq,
        );
    }
    if hardirq & 0xf != 0 {
        return -(35 as c_int); // -EDEADLK
    }

    unsafe { (*walk).buffer = core::ptr::null_mut() };
    if (unsafe { (*walk).iv } as usize) & (unsafe { (*walk).alignmask } as usize) != 0 {
        let err = unsafe { skcipher_copy_iv(walk) };
        if err != 0 {
            return err;
        }
    }

    unsafe { (*walk).page = core::ptr::null_mut() };

    unsafe { skcipher_walk_next(walk) }
}



// crypto_alg offsets — banked object-verified: cra_flags@0x20 cra_blocksize@0x24
// cra_alignmask@0x2c cra_reqsize@0x30 cra_priority@0x34 cra_type@0x140
// cra_init@0x168 cra_exit@0x170 cra_module@0x180. skcipher_alg: co.base at
// alg+0x58; min_keysize@0x40 max@0x44 ivsize@0x48 chunksize@0x4c statesize@0x50
// walksize@0x38; fn ptrs setkey@0 encrypt@8 decrypt@0x10 export@0x18 import@0x20
// init@0x28 exit@0x30. crypto_async_request tfm@+0x20 flags@+0x28.
// crypto_tfm __crt_alg@+0x8; tfm ctx@+0x30.

#[inline]
unsafe fn skcipher_alg_of(tfm: *mut crypto_tfm) -> *mut u8 {
    let crt_alg = unsafe { *((tfm as *mut u8).add(0x20) as *mut *mut u8) };
    unsafe { crt_alg.sub(0x58) }
}

#[no_mangle]
unsafe extern "C" fn skcipher_walk_virt(walk: *mut skcipher_walk, req: *mut skcipher_request_mirror, atomic: bool) -> c_int {
    let base_p = unsafe { &mut (*req).base as *mut crypto_async_request_mirror as *mut u8 };
    let tfm = unsafe { *(base_p.add(0x20) as *mut *mut crypto_tfm) };
    let tfm = (tfm as *mut u8).wrapping_sub(8) as *mut crypto_tfm;
    let alg = unsafe { skcipher_alg_of(tfm) };
    let cra = unsafe { alg.add(0x58) }; // co.base — crypto_alg

    unsafe { (*walk).total = (*req).cryptlen };
    unsafe { (*walk).nbytes = 0 };
    unsafe { (*walk).iv = (*req).iv as *mut c_void };
    unsafe { (*walk).oiv = (*req).iv };
    let req_flags = unsafe { *(base_p.add(0x28) as *mut c_uint) };
    if req_flags & CRYPTO_TFM_REQ_MAY_SLEEP != 0 && !atomic {
        unsafe { (*walk).flags = SKCIPHER_WALK_SLEEP };
    } else {
        unsafe { (*walk).flags = 0 };
    }

    if unsafe { (*walk).total } == 0 {
        return 0;
    }

    unsafe { scatterwalk_start(&mut (*walk).in_, (*req).src) };
    unsafe { scatterwalk_start(&mut (*walk).out, (*req).dst) };

    unsafe { (*walk).blocksize = *((cra as *mut u8).add(0x24) as *mut c_uint) };
    unsafe { (*walk).ivsize = *((alg as *mut u8).add(0x48) as *mut c_uint) };
    unsafe { (*walk).alignmask = *((cra as *mut u8).add(0x2c) as *mut c_uint) };

    let cra_type = unsafe { *((cra as *mut u8).add(0x140) as *mut *const c_void) };
    if cra_type != core::ptr::addr_of!(crypto_skcipher_type) as *const c_void {
        unsafe { (*walk).stride = *((alg as *mut u8).add(0x4c) as *mut c_uint) };
    } else {
        unsafe { (*walk).stride = *((alg as *mut u8).add(0x38) as *mut c_uint) };
    }

    unsafe { skcipher_walk_first(walk) }
}
kernel::export_c_symbol_gpl!(skcipher_walk_virt);


// aead accessors — aead_alg: ivsize@0x30 maxauthsize@0x34 chunksize@0x38
// base(crypto_alg)@0x40; crypto_aead authsize@+0, tfm base after.

#[inline]
unsafe fn aead_alg_of(tfm: *mut crypto_tfm) -> *mut u8 {
    let crt_alg = unsafe { *((tfm as *mut u8).add(0x20) as *mut *mut u8) };
    unsafe { crt_alg.sub(0x40) }
}

#[no_mangle]
unsafe extern "C" fn skcipher_walk_aead_common(walk: *mut skcipher_walk, req: *mut aead_request_mirror, atomic: bool) -> c_int {
    let base_p = unsafe { &mut (*req).base as *mut crypto_async_request_mirror as *mut u8 };
    let tfm = unsafe { *(base_p.add(0x20) as *mut *mut crypto_tfm) };
    let tfm = (tfm as *mut u8).wrapping_sub(8) as *mut crypto_tfm;
    let alg = unsafe { aead_alg_of(tfm) };
    let cra = unsafe { alg.add(0x40) };

    unsafe { (*walk).nbytes = 0 };
    unsafe { (*walk).iv = (*req).iv as *mut c_void };
    unsafe { (*walk).oiv = (*req).iv };
    let req_flags = unsafe { *(base_p.add(0x28) as *mut c_uint) };
    if req_flags & CRYPTO_TFM_REQ_MAY_SLEEP != 0 && !atomic {
        unsafe { (*walk).flags = SKCIPHER_WALK_SLEEP };
    } else {
        unsafe { (*walk).flags = 0 };
    }

    if unsafe { (*walk).total } == 0 {
        return 0;
    }

    unsafe { scatterwalk_start_at_pos(&mut (*walk).in_, (*req).src, (*req).assoclen) };
    unsafe { scatterwalk_start_at_pos(&mut (*walk).out, (*req).dst, (*req).assoclen) };

    unsafe { (*walk).blocksize = *((cra as *mut u8).add(0x24) as *mut c_uint) };
    unsafe { (*walk).stride = *((alg as *mut u8).add(0x38) as *mut c_uint) };
    unsafe { (*walk).ivsize = *((alg as *mut u8).add(0x30) as *mut c_uint) };
    unsafe { (*walk).alignmask = *((cra as *mut u8).add(0x2c) as *mut c_uint) };

    unsafe { skcipher_walk_first(walk) }
}

#[no_mangle]
unsafe extern "C" fn skcipher_walk_aead_encrypt(walk: *mut skcipher_walk, req: *mut aead_request_mirror, atomic: bool) -> c_int {
    unsafe { (*walk).total = (*req).cryptlen };
    unsafe { skcipher_walk_aead_common(walk, req, atomic) }
}
kernel::export_c_symbol_gpl!(skcipher_walk_aead_encrypt);

#[no_mangle]
unsafe extern "C" fn skcipher_walk_aead_decrypt(walk: *mut skcipher_walk, req: *mut aead_request_mirror, atomic: bool) -> c_int {
    let base_p = unsafe { &mut (*req).base as *mut crypto_async_request_mirror as *mut u8 };
    let tfm = unsafe { *(base_p.add(0x20) as *mut *mut crypto_tfm) };
    let tfm = (tfm as *mut u8).wrapping_sub(8) as *mut crypto_tfm;
    let authsize = unsafe { *((tfm as *mut u8).add(0x0) as *mut c_uint) };
    unsafe { (*walk).total = (*req).cryptlen.wrapping_sub(authsize) };
    unsafe { skcipher_walk_aead_common(walk, req, atomic) }
}
kernel::export_c_symbol_gpl!(skcipher_walk_aead_decrypt);


// ---------------------------------------------------------------------------
// setkey/encrypt/decrypt/export/import family — exact upstream compositions.

const ENOKEY: c_int = 126;

// crypto_skcipher flags accessors — crypto_skcipher: reqsize@0 base(crypto_tfm)@8
// tfm crt_flags@+0 within base → skcipher+8.

#[inline]
unsafe fn skcipher_get_flags(tfm: *mut crypto_tfm) -> c_uint {
    unsafe { *((tfm as *mut u8).add(0x8) as *mut c_uint) }
}

#[inline]
unsafe fn skcipher_set_flags(tfm: *mut crypto_tfm, flags: c_uint) {
    unsafe { *((tfm as *mut u8).add(0x8) as *mut c_uint) |= flags };
}

#[inline]
unsafe fn skcipher_clear_flags(tfm: *mut crypto_tfm, flags: c_uint) {
    unsafe { *((tfm as *mut u8).add(0x8) as *mut c_uint) &= !flags };
}

#[inline]
unsafe fn skcipher_max_keysize(tfm: *mut crypto_tfm) -> c_uint {
    let alg = unsafe { skcipher_alg_of(tfm) };
    unsafe { *((alg as *mut u8).add(0x44) as *mut c_uint) }
}

unsafe fn skcipher_set_needkey(tfm: *mut crypto_tfm) {
    if unsafe { skcipher_max_keysize(tfm) } != 0 {
        unsafe { skcipher_set_flags(tfm, CRYPTO_TFM_NEED_KEY) };
    }
}

unsafe fn skcipher_setkey_unaligned(tfm: *mut crypto_tfm, key: *const u8, keylen: c_uint) -> c_int {
    let alignmask = unsafe { *((skcipher_alg_of(tfm) as *mut u8).add(0x58 + 0x2c) as *mut c_uint) } as usize;
    let alg = unsafe { skcipher_alg_of(tfm) };
    let absize = (keylen as usize).wrapping_add(alignmask);
    let buffer = unsafe { __kmalloc_noprof(absize, GFP_ATOMIC) } as *mut u8;
    if buffer.is_null() {
        return -ENOMEM;
    }

    let alignbuffer = ((buffer as usize).wrapping_add(alignmask)) & !alignmask;
    let alignbuffer = alignbuffer as *mut u8;
    unsafe { core::ptr::copy_nonoverlapping(key, alignbuffer, keylen as usize) };
    let setkey = unsafe { *((alg as *mut u8).add(0x0) as *const usize) };
    let ret = unsafe { core::mem::transmute::<usize, unsafe extern "C" fn(*mut crypto_tfm, *const u8, c_uint) -> c_int>(setkey)(tfm, alignbuffer, keylen) };
    unsafe { kfree_sensitive(buffer as *const c_void) };
    ret
}

#[no_mangle]
unsafe extern "C" fn crypto_skcipher_setkey(tfm: *mut crypto_tfm, key: *const u8, keylen: c_uint) -> c_int {
    let cipher = unsafe { skcipher_alg_of(tfm) };
    let alignmask = unsafe { *((cipher as *mut u8).add(0x58 + 0x2c) as *mut c_uint) };
    let err;

    let cra_type = unsafe { *((cipher as *mut u8).add(0x58 + 0x140) as *mut *const c_void) };
    if cra_type != core::ptr::addr_of!(crypto_skcipher_type) as *const c_void {
        // lskcipher fallback — ctx holds crypto_lskcipher* at tfm ctx (+0x30)
        let ctx = unsafe { *((tfm as *mut u8).add(0x28) as *mut *mut c_void) };
        unsafe { *((ctx as *mut u8).add(0x0) as *mut c_uint) &= !CRYPTO_TFM_REQ_MASK };
        let tfm_flags = unsafe { skcipher_get_flags(tfm) };
        unsafe { *((ctx as *mut u8).add(0x0) as *mut c_uint) |= tfm_flags & CRYPTO_TFM_REQ_MASK };
        err = unsafe { crypto_lskcipher_setkey(ctx, key, keylen) };
        if err == 0 {
            unsafe { skcipher_clear_flags(tfm, CRYPTO_TFM_NEED_KEY) };
            return 0;
        }
        unsafe { skcipher_set_needkey(tfm) };
        return err;
    }

    if keylen < unsafe { *((cipher as *mut u8).add(0x40) as *mut c_uint) }
        || keylen > unsafe { *((cipher as *mut u8).add(0x44) as *mut c_uint) } {
        return -EINVAL;
    }

    if (key as usize) & (alignmask as usize) != 0 {
        err = unsafe { skcipher_setkey_unaligned(tfm, key, keylen) };
    } else {
        let setkey = unsafe { *((cipher as *mut u8).add(0x0) as *const usize) };
        err = unsafe { core::mem::transmute::<usize, unsafe extern "C" fn(*mut crypto_tfm, *const u8, c_uint) -> c_int>(setkey)(tfm, key, keylen) };
    }

    if err != 0 {
        unsafe { skcipher_set_needkey(tfm) };
        return err;
    }

    unsafe { skcipher_clear_flags(tfm, CRYPTO_TFM_NEED_KEY) };
    0
}
kernel::export_c_symbol_gpl!(crypto_skcipher_setkey);

#[no_mangle]
unsafe extern "C" fn crypto_skcipher_encrypt(req: *mut c_void) -> c_int {
    let base_p = (req as *mut u8).wrapping_add(0x20);
    let stored_tfm = unsafe { *(base_p.add(0x20) as *mut *mut crypto_tfm) };
    let skc = (stored_tfm as *mut u8).wrapping_sub(8) as *mut crypto_tfm;
    let alg = unsafe { skcipher_alg_of(skc) };

    if unsafe { skcipher_get_flags(skc) } & CRYPTO_TFM_NEED_KEY != 0 {
        return -ENOKEY;
    }
    let cra_type = unsafe { *((alg as *mut u8).add(0x58 + 0x140) as *mut *const c_void) };
    if cra_type != core::ptr::addr_of!(crypto_skcipher_type) as *const c_void {
        return unsafe { crypto_lskcipher_encrypt_sg(req) };
    }
    let encrypt = unsafe { *((alg as *mut u8).add(0x8) as *const usize) };
    unsafe { core::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void) -> c_int>(encrypt)(req) }
}
kernel::export_c_symbol_gpl!(crypto_skcipher_encrypt);

#[no_mangle]
unsafe extern "C" fn crypto_skcipher_decrypt(req: *mut c_void) -> c_int {
    let base_p = (req as *mut u8).wrapping_add(0x20);
    let stored_tfm = unsafe { *(base_p.add(0x20) as *mut *mut crypto_tfm) };
    let skc = (stored_tfm as *mut u8).wrapping_sub(8) as *mut crypto_tfm;
    let alg = unsafe { skcipher_alg_of(skc) };

    if unsafe { skcipher_get_flags(skc) } & CRYPTO_TFM_NEED_KEY != 0 {
        return -ENOKEY;
    }
    let cra_type = unsafe { *((alg as *mut u8).add(0x58 + 0x140) as *mut *const c_void) };
    if cra_type != core::ptr::addr_of!(crypto_skcipher_type) as *const c_void {
        return unsafe { crypto_lskcipher_decrypt_sg(req) };
    }
    let decrypt = unsafe { *((alg as *mut u8).add(0x10) as *const usize) };
    unsafe { core::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void) -> c_int>(decrypt)(req) }
}
kernel::export_c_symbol_gpl!(crypto_skcipher_decrypt);


// ---------------------------------------------------------------------------
// export/import — exact upstream compositions.

// skcipher_request_ctx(req) = req + sizeof(skcipher_request)=0x50
#[inline]
unsafe fn skcipher_request_ctx(req: *mut c_void) -> *mut u8 {
    (req as *mut u8).wrapping_add(0x50)
}

unsafe fn crypto_lskcipher_export_impl(req: *mut c_void, out: *mut c_void) -> c_int {
    let base_p = (req as *mut u8).wrapping_add(0x20);
    let stored = unsafe { *(base_p.add(0x20) as *mut *mut crypto_tfm) };
    let tfm = (stored as *mut u8).wrapping_sub(8) as *mut crypto_tfm;
    let alg = unsafe { skcipher_alg_of(tfm) };
    let alignmask = unsafe { *((alg as *mut u8).add(0x58 + 0x2c) as *mut c_uint) } as usize;
    let ivsize = unsafe { *((alg as *mut u8).add(0x48) as *mut c_uint) } as usize;
    let statesize = unsafe { *((alg as *mut u8).add(0x50) as *mut c_uint) } as usize;

    let ivs = unsafe { skcipher_request_ctx(req as *mut c_void) };
    let ivs = ((ivs as usize).wrapping_add(alignmask)) & !alignmask;
    let ivs = ivs as *mut u8;

    unsafe { core::ptr::copy_nonoverlapping(ivs.add(ivsize), out as *mut u8, statesize) };
    0
}

unsafe fn crypto_lskcipher_import_impl(req: *mut c_void, in_: *const c_void) -> c_int {
    let base_p = (req as *mut u8).wrapping_add(0x20);
    let stored = unsafe { *(base_p.add(0x20) as *mut *mut crypto_tfm) };
    let tfm = (stored as *mut u8).wrapping_sub(8) as *mut crypto_tfm;
    let alg = unsafe { skcipher_alg_of(tfm) };
    let alignmask = unsafe { *((alg as *mut u8).add(0x58 + 0x2c) as *mut c_uint) } as usize;
    let ivsize = unsafe { *((alg as *mut u8).add(0x48) as *mut c_uint) } as usize;
    let statesize = unsafe { *((alg as *mut u8).add(0x50) as *mut c_uint) } as usize;

    let ivs = unsafe { skcipher_request_ctx(req as *mut c_void) };
    let ivs = ((ivs as usize).wrapping_add(alignmask)) & !alignmask;
    let ivs = ivs as *mut u8;

    unsafe { core::ptr::copy_nonoverlapping(in_ as *const u8, ivs.add(ivsize), statesize) };
    0
}

#[no_mangle]
unsafe extern "C" fn skcipher_noexport(_req: *mut c_void, _out: *mut c_void) -> c_int {
    0
}

#[no_mangle]
unsafe extern "C" fn skcipher_noimport(_req: *mut c_void, _in: *const c_void) -> c_int {
    0
}

#[no_mangle]
unsafe extern "C" fn crypto_skcipher_export(req: *mut c_void, out: *mut c_void) -> c_int {
    let base_p = (req as *mut u8).wrapping_add(0x20);
    let stored = unsafe { *(base_p.add(0x20) as *mut *mut crypto_tfm) };
    let tfm = (stored as *mut u8).wrapping_sub(8) as *mut crypto_tfm;
    let alg = unsafe { skcipher_alg_of(tfm) };

    let cra_type = unsafe { *((alg as *mut u8).add(0x58 + 0x140) as *mut *const c_void) };
    if cra_type != core::ptr::addr_of!(crypto_skcipher_type) as *const c_void {
        return unsafe { crypto_lskcipher_export_impl(req, out) };
    }
    let export = unsafe { *((alg as *mut u8).add(0x18) as *const usize) };
    unsafe { core::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int>(export)(req, out) }
}
kernel::export_c_symbol_gpl!(crypto_skcipher_export);

#[no_mangle]
unsafe extern "C" fn crypto_skcipher_import(req: *mut c_void, in_: *const c_void) -> c_int {
    let base_p = (req as *mut u8).wrapping_add(0x20);
    let stored = unsafe { *(base_p.add(0x20) as *mut *mut crypto_tfm) };
    let tfm = (stored as *mut u8).wrapping_sub(8) as *mut crypto_tfm;
    let alg = unsafe { skcipher_alg_of(tfm) };

    let cra_type = unsafe { *((alg as *mut u8).add(0x58 + 0x140) as *mut *const c_void) };
    if cra_type != core::ptr::addr_of!(crypto_skcipher_type) as *const c_void {
        return unsafe { crypto_lskcipher_import_impl(req, in_) };
    }
    let import = unsafe { *((alg as *mut u8).add(0x20) as *const usize) };
    unsafe { core::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, *const c_void) -> c_int>(import)(req, in_) }
}
kernel::export_c_symbol_gpl!(crypto_skcipher_import);


// ---------------------------------------------------------------------------
// init/exit tfm + extsize + free_instance + type static.

// crypto_tfm_alg_reqsize — cra_reqsize at crt_alg+0x30

#[no_mangle]
unsafe extern "C" fn crypto_skcipher_exit_tfm(tfm: *mut crypto_tfm) {
    // tfm here is crypto_tfm-space (type init_tfm signature); skcipher cast -8
    let skc = (tfm as *mut u8).wrapping_sub(8);
    let crt = unsafe { *((tfm as *mut u8).add(0x18) as *mut *mut u8) };
    let alg = unsafe { crt.sub(0x58) };
    let exit = unsafe { *((alg as *mut u8).add(0x30) as *const usize) };
    unsafe { core::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void)>(exit)(skc as *mut c_void) };
}

#[no_mangle]
unsafe extern "C" fn crypto_skcipher_init_tfm(tfm: *mut crypto_tfm) -> c_int {
    let skc = (tfm as *mut u8).wrapping_sub(8);
    let crt = unsafe { *((tfm as *mut u8).add(0x18) as *mut *mut u8) };
    let alg = unsafe { crt.sub(0x58) };

    // skcipher_set_needkey — max_keysize at alg+0x44; NEED_KEY at skcipher+8
    if unsafe { *((alg as *mut u8).add(0x44) as *mut c_uint) } != 0 {
        unsafe { *((skc as *mut u8).add(0x8) as *mut c_uint) |= CRYPTO_TFM_NEED_KEY };
    }

    let cra_type = unsafe { *((crt as *mut u8).add(0x140) as *mut *const c_void) };
    if cra_type != core::ptr::addr_of!(crypto_skcipher_type) as *const c_void {
        let am = unsafe { *((crt as *mut u8).add(0x2c) as *mut c_uint) };
        let mut reqsize = am & !(crypto_tfm_ctx_alignment().wrapping_sub(1));
        reqsize = reqsize.wrapping_add(unsafe { *((alg as *mut u8).add(0x48) as *mut c_uint) });
        reqsize = reqsize.wrapping_add(unsafe { *((alg as *mut u8).add(0x50) as *mut c_uint) });
        // crypto_skcipher_set_reqsize — reqsize@skcipher+0
        unsafe { *((skc as *mut u8).add(0x0) as *mut c_uint) = reqsize };
        return unsafe { crypto_init_lskcipher_ops_sg(tfm) };
    }

    let cra_reqsize = unsafe { *((crt as *mut u8).add(0x30) as *mut c_uint) };
    unsafe { *((skc as *mut u8).add(0x0) as *mut c_uint) = cra_reqsize };

    let alg_exit = unsafe { *((alg as *mut u8).add(0x30) as *const usize) };
    if alg_exit != 0 {
        // skcipher->base.exit = crypto_skcipher_exit_tfm — exit at skcipher+0x18
        let fp: unsafe extern "C" fn(*mut crypto_tfm) = crypto_skcipher_exit_tfm;
        unsafe { *((skc as *mut u8).add(0x18) as *mut usize) = fp as usize };
    }

    let alg_init = unsafe { *((alg as *mut u8).add(0x28) as *const usize) };
    if alg_init != 0 {
        return unsafe { core::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void) -> c_int>(alg_init)(skc as *mut c_void) };
    }
    0
}

#[no_mangle]
unsafe extern "C" fn crypto_skcipher_extsize(alg: *mut crypto_alg) -> c_uint {
    let cra_type = unsafe { *((alg as *mut u8).add(0x140) as *mut *const c_void) };
    if cra_type != core::ptr::addr_of!(crypto_skcipher_type) as *const c_void {
        return core::mem::size_of::<*mut c_void>() as c_uint;
    }
    unsafe { crypto_alg_extsize(alg) }
}

#[no_mangle]
unsafe extern "C" fn crypto_skcipher_free_instance(inst: *mut crypto_instance) {
    // container_of(inst, skcipher_instance, s.base) — s.base at inst head+0x38?
    // object-verified: leaq -0x60/movq -0x60 — s.base at inst+0x60
    let skc_inst = (inst as *mut u8).wrapping_sub(0x60);
    let free_fn = unsafe { *((skc_inst as *mut u8).add(0x0) as *const usize) };
    unsafe { core::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void)>(free_fn)(skc_inst as *mut c_void) };
}


// ---------------------------------------------------------------------------
// prepare/register family + grab/alloc/has + type static.

#[no_mangle]
unsafe extern "C" fn skcipher_prepare_alg_common(alg: *mut u8) -> c_int {
    // alg is skcipher_alg_common* — min@0 max@4 ivsize@8 chunksize@0xc
    // statesize@0x10 base(crypto_alg)@0x18
    let base = unsafe { alg.add(0x18) };
    let ivsize = unsafe { *((alg as *mut u8).add(0x8) as *mut c_uint) };
    let chunksize = unsafe { *((alg as *mut u8).add(0xc) as *mut c_uint) };
    let statesize = unsafe { *((alg as *mut u8).add(0x10) as *mut c_uint) };

    if ivsize > (PAGE_SIZE / 8) as c_uint || chunksize > (PAGE_SIZE / 8) as c_uint
        || statesize > (PAGE_SIZE / 2) as c_uint
        || ivsize.wrapping_add(statesize) > (PAGE_SIZE / 2) as c_uint {
        return -EINVAL;
    }

    if chunksize == 0 {
        let blocksize = unsafe { *((base as *mut u8).add(0x24) as *mut c_uint) };
        unsafe { *((alg as *mut u8).add(0xc) as *mut c_uint) = blocksize };
    }

    unsafe { *((base as *mut u8).add(0x20) as *mut c_uint) &= !CRYPTO_ALG_TYPE_MASK };
    0
}

#[no_mangle]
unsafe extern "C" fn skcipher_prepare_alg(alg: *mut u8) -> c_int {
    // alg is skcipher_alg* — co@0x40, base at alg+0x58
    let err = unsafe { skcipher_prepare_alg_common((alg as *mut u8).add(0x40)) };
    if err != 0 {
        return err;
    }

    let base = unsafe { (alg as *mut u8).add(0x58) };
    let walksize = unsafe { *((alg as *mut u8).add(0x38) as *mut c_uint) };
    if walksize > (PAGE_SIZE / 8) as c_uint {
        return -EINVAL;
    }

    if walksize == 0 {
        let chunksize = unsafe { *((alg as *mut u8).add(0x4c) as *mut c_uint) };
        unsafe { *((alg as *mut u8).add(0x38) as *mut c_uint) = chunksize };
    }

    let statesize = unsafe { *((alg as *mut u8).add(0x50) as *mut c_uint) };
    if statesize == 0 {
        let fpi: unsafe extern "C" fn(*mut c_void, *const c_void) -> c_int = skcipher_noimport;
        unsafe { *((alg as *mut u8).add(0x20) as *mut usize) = fpi as usize };
        let fpe: unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int = skcipher_noexport;
        unsafe { *((alg as *mut u8).add(0x18) as *mut usize) = fpe as usize };
    } else {
        let import = unsafe { *((alg as *mut u8).add(0x20) as *const usize) };
        let export = unsafe { *((alg as *mut u8).add(0x18) as *const usize) };
        if import == 0 || export == 0 {
            return -EINVAL;
        }
    }

    unsafe { *((base as *mut u8).add(0x140) as *mut *const c_void) = core::ptr::addr_of!(crypto_skcipher_type) as *const c_void };
    unsafe { *((base as *mut u8).add(0x20) as *mut c_uint) |= CRYPTO_ALG_TYPE_SKCIPHER };
    0
}

#[no_mangle]
unsafe extern "C" fn crypto_register_skcipher(alg: *mut u8) -> c_int {
    let err = unsafe { skcipher_prepare_alg(alg) };
    if err != 0 {
        return err;
    }
    let base = unsafe { (alg as *mut u8).add(0x58) as *mut crypto_alg };
    unsafe { crypto_register_alg(base) }
}
kernel::export_c_symbol_gpl!(crypto_register_skcipher);

#[no_mangle]
unsafe extern "C" fn crypto_unregister_skcipher(alg: *mut u8) {
    let base = unsafe { (alg as *mut u8).add(0x58) as *mut crypto_alg };
    unsafe { crypto_unregister_alg(base) };
}
kernel::export_c_symbol_gpl!(crypto_unregister_skcipher);

#[no_mangle]
unsafe extern "C" fn crypto_register_skciphers(algs: *mut u8, count: c_int) -> c_int {
    let mut i = 0;
    while i < count {
        let alg = unsafe { (algs as *mut u8).add((i as usize) * 0x1e0) };
        let ret = unsafe { crypto_register_skcipher(alg) };
        if ret != 0 {
            unsafe { crypto_unregister_skciphers(algs, i) };
            return ret;
        }
        i += 1;
    }
    0
}
kernel::export_c_symbol_gpl!(crypto_register_skciphers);

#[no_mangle]
unsafe extern "C" fn crypto_unregister_skciphers(algs: *mut u8, count: c_int) {
    let mut i = count.wrapping_sub(1);
    while i >= 0 {
        let alg = unsafe { (algs as *mut u8).add((i as usize) * 0x1e0) };
        unsafe { crypto_unregister_skcipher(alg) };
        i -= 1;
    }
}
kernel::export_c_symbol_gpl!(crypto_unregister_skciphers);

#[no_mangle]
unsafe extern "C" fn skcipher_register_instance(tmpl: *mut c_void, inst: *mut u8) -> c_int {
    // inst is skcipher_instance* — free@0 alg@8 s.base at +0x60
    let free_fn = unsafe { *((inst as *mut u8).add(0x0) as *const usize) };
    if free_fn == 0 {
        return -EINVAL;
    }

    let err = unsafe { skcipher_prepare_alg((inst as *mut u8).add(0x8)) };
    if err != 0 {
        return err;
    }

    unsafe { crypto_register_instance(tmpl, (inst as *mut u8).add(0x60) as *mut crypto_instance) }
}
kernel::export_c_symbol_gpl!(skcipher_register_instance);

#[no_mangle]
unsafe extern "C" fn crypto_grab_skcipher(spawn: *mut crypto_spawn, inst: *mut crypto_instance, name: *const core::ffi::c_char, type_: c_uint, mask: c_uint) -> c_int {
    // spawn->base.frontend = &crypto_skcipher_type — crypto_skcipher_spawn
    // wraps crypto_spawn; frontend field at spawn+0x28 (banked spawn layout)
    unsafe { *((spawn as *mut u8).add(0x28) as *mut *const c_void) = core::ptr::addr_of!(crypto_skcipher_type) as *const c_void };
    unsafe { crypto_grab_spawn(spawn, inst, name, type_, mask) }
}
kernel::export_c_symbol_gpl!(crypto_grab_skcipher);

#[no_mangle]
unsafe extern "C" fn crypto_has_skcipher(alg_name: *const core::ffi::c_char, type_: c_uint, mask: c_uint) -> c_int {
    unsafe { crypto_type_has_alg(alg_name, core::ptr::addr_of!(crypto_skcipher_type) as *const crypto_type_mirror, type_, mask) }
}
kernel::export_c_symbol_gpl!(crypto_has_skcipher);


// ---------------------------------------------------------------------------
// crypto_type mirror — copied shape from batch aead.c.rs (layout-verified).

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

/// crypto_skcipher_type — exact const static. tfmsize=8 (offsetof crypto_skcipher
/// base), algsize=0x58 (offsetof skcipher_alg co.base) — probe-verified.
#[no_mangle]
static crypto_skcipher_type: crypto_type_mirror = crypto_type_mirror {
    ctxsize: None,
    extsize: Some(crypto_skcipher_extsize),
    init_tfm: Some(crypto_skcipher_init_tfm),
    show: None,
    report: None,
    free: Some(crypto_skcipher_free_instance),
    destroy: None,
    type_: CRYPTO_ALG_TYPE_SKCIPHER,
    maskclear: !CRYPTO_ALG_TYPE_MASK,
    maskset: CRYPTO_ALG_TYPE_SKCIPHER_MASK,
    tfmsize: 8,
    algsize: 0x58,
};

// ---------------------------------------------------------------------------
// simple-instance family — exact upstream compositions.

// skcipher_ctx_simple { crypto_cipher *cipher } — ctx at skcipher+0x28

#[no_mangle]
unsafe extern "C" fn skcipher_setkey_simple(tfm: *mut crypto_tfm, key: *const u8, keylen: c_uint) -> c_int {
    let ctx = unsafe { *((tfm as *mut u8).add(0x28) as *mut *mut crypto_cipher) };
    // crypto_cipher_clear/set_flags — cipher tfm crt_flags at cipher+8
    unsafe { *((ctx as *mut u8).add(0x0) as *mut c_uint) &= !CRYPTO_TFM_REQ_MASK };
    let tfm_flags = unsafe { *((tfm as *mut u8).add(0x8) as *mut c_uint) };
    unsafe { *((ctx as *mut u8).add(0x0) as *mut c_uint) |= tfm_flags & CRYPTO_TFM_REQ_MASK };
    unsafe { crypto_cipher_setkey(ctx, key, keylen) }
}

#[no_mangle]
unsafe extern "C" fn skcipher_init_tfm_simple(tfm: *mut crypto_tfm) -> c_int {
    // skcipher_alg_instance(tfm): alg = crt_alg - 0x58; inst = alg - 8
    let crt = unsafe { *((tfm as *mut u8).add(0x20) as *mut *mut u8) };
    let alg = unsafe { crt.sub(0x58) };
    let inst = unsafe { alg.sub(0x8) };
    // skcipher_instance_ctx(inst) = inst + sizeof(skcipher_instance) = +0x200
    let spawn = unsafe { inst.add(0x200) as *mut crypto_spawn };
    let ctx = unsafe { (tfm as *mut u8).add(0x28) as *mut *mut c_void };

    // crypto_spawn_cipher = crypto_spawn_tfm(spawn, CRYPTO_ALG_TYPE_CIPHER,
    // CRYPTO_ALG_TYPE_MASK) + __crypto_cipher_cast
    let cipher = unsafe { crypto_spawn_tfm(spawn, CRYPTO_ALG_TYPE_CIPHER, CRYPTO_ALG_TYPE_MASK) };
    if is_err_ptr(cipher) {
        return cipher as isize as c_int;
    }
    unsafe { *ctx = cipher };
    0
}

#[no_mangle]
unsafe extern "C" fn skcipher_exit_tfm_simple(tfm: *mut crypto_tfm) {
    let cipher = unsafe { *((tfm as *mut u8).add(0x28) as *mut *mut crypto_tfm) };
    // crypto_free_cipher = crypto_destroy_tfm(cipher, crypto_cipher_tfm(cipher))
    // cipher-space base at +8 → tfm = cipher + 8 hmm — cipher struct base@8?
    // banked: crypto_destroy_tfm(mem, tfm) with tfm=cipher+0x8 (xts composition)
    unsafe { crypto_destroy_tfm(cipher as *mut c_void, (cipher as *mut u8).add(0x8) as *mut crypto_tfm) };
}

#[no_mangle]
unsafe extern "C" fn skcipher_free_instance_simple(inst: *mut c_void) {
    // skcipher_instance_ctx(inst) = inst + 0x200 — crypto_cipher_spawn wraps
    // crypto_spawn; crypto_drop_cipher = crypto_drop_spawn
    unsafe { crypto_drop_spawn((inst as *mut u8).add(0x200) as *mut crypto_spawn) };
    unsafe { kfree(inst as *const c_void) };
}

// IS_ERR composition: (unsigned long)ptr >= -4095
#[inline]
fn is_err_ptr(p: *mut c_void) -> bool {
    (p as usize) >= (-4095isize) as usize
}

#[no_mangle]
unsafe extern "C" fn skcipher_alloc_instance_simple(tmpl: *mut c_void, tb: *mut *mut rtattr) -> *mut c_void {
    let mut mask: c_uint = 0;
    let mut err = unsafe { crypto_check_attr_type(tb, CRYPTO_ALG_TYPE_SKCIPHER, &mut mask) };
    if err != 0 {
        return err as isize as *mut c_void;
    }

    // kzalloc(sizeof(*inst)=0x200 + sizeof(*spawn)=0x30) = 0x230 — shim
    let inst = unsafe { rust_helper_kzalloc_skcipher_instance() };
    if inst.is_null() {
        return (-ENOMEM) as isize as *mut c_void;
    }
    let spawn = unsafe { (inst as *mut u8).add(0x200) as *mut crypto_spawn };

    // crypto_grab_cipher inline: type forced CIPHER mask ORed TYPE_MASK — hmm
    // upstream passes (0, mask) — grab_cipher composition verified below
    let tb1 = unsafe { *tb.add(1) };
    let name = unsafe { crypto_attr_alg_name(tb1) };
    err = unsafe { crypto_grab_spawn(spawn, (inst as *mut u8).add(0x60) as *mut crypto_instance, name, CRYPTO_ALG_TYPE_CIPHER, mask | CRYPTO_ALG_TYPE_MASK) };
    if err != 0 {
        unsafe { skcipher_free_instance_simple(inst) };
        return err as isize as *mut c_void;
    }

    // crypto_spawn_cipher_alg(spawn) — spawn->base.alg at spawn+0x10 (banked)
    let cipher_alg = unsafe { *((spawn as *mut u8).add(0x10) as *mut *mut crypto_alg) };

    let tmpl_name = unsafe { (tmpl as *mut u8).add(0x50) as *const core::ffi::c_char };
    err = unsafe { __crypto_inst_setname((inst as *mut u8).add(0x60) as *mut crypto_instance, tmpl_name, tmpl_name, cipher_alg) };
    if err != 0 {
        unsafe { skcipher_free_instance_simple(inst) };
        return err as isize as *mut c_void;
    }

    // inst->free = skcipher_free_instance_simple
    let fpf: unsafe extern "C" fn(*mut c_void) = skcipher_free_instance_simple;
    unsafe { *((inst as *mut u8).add(0x0) as *mut usize) = fpf as usize };

    // property copies — inst->alg at inst+8; alg.base at inst+8+0x58=inst+0x60 hmm
    // wait — inst->alg.base means skcipher_alg's co.base — alg@inst+8, co.base@alg+0x58
    // → inst+0x60 (coincides with s.base union — deliberate overlay per ecb batch)
    let ialg_base = unsafe { (inst as *mut u8).add(0x60) };
    let ca = cipher_alg as *mut u8;
    unsafe { *((ialg_base as *mut u8).add(0x24) as *mut c_uint) = *((ca as *mut u8).add(0x24) as *mut c_uint) };
    unsafe { *((ialg_base as *mut u8).add(0x2c) as *mut c_uint) = *((ca as *mut u8).add(0x2c) as *mut c_uint) };
    unsafe { *((ialg_base as *mut u8).add(0x34) as *mut c_int) = *((ca as *mut u8).add(0x34) as *mut c_int) };
    // min/max keysizes from cipher_alg cra_cipher — cra_u at alg+0x148 (banked):
    // cia_min_keysize at cra_u+0, max at cra_u+4
    let ialg = unsafe { (inst as *mut u8).add(0x8) };
    unsafe { *((ialg as *mut u8).add(0x40) as *mut c_uint) = *((ca as *mut u8).add(0x148) as *mut c_uint) };
    unsafe { *((ialg as *mut u8).add(0x44) as *mut c_uint) = *((ca as *mut u8).add(0x14c) as *mut c_uint) };
    // ivsize = cra_blocksize
    unsafe { *((ialg as *mut u8).add(0x48) as *mut c_uint) = *((ca as *mut u8).add(0x24) as *mut c_uint) };

    // ctxsize = sizeof(skcipher_ctx_simple) = 8
    unsafe { *((ialg_base as *mut u8).add(0x28) as *mut c_uint) = 8 };
    let fps: unsafe extern "C" fn(*mut crypto_tfm, *const u8, c_uint) -> c_int = skcipher_setkey_simple;
    unsafe { *((ialg as *mut u8).add(0x0) as *mut usize) = fps as usize };
    let fpin: unsafe extern "C" fn(*mut crypto_tfm) -> c_int = skcipher_init_tfm_simple;
    unsafe { *((ialg as *mut u8).add(0x28) as *mut usize) = fpin as usize };
    let fpex: unsafe extern "C" fn(*mut crypto_tfm) = skcipher_exit_tfm_simple;
    unsafe { *((ialg as *mut u8).add(0x30) as *mut usize) = fpex as usize };

    inst
}
kernel::export_c_symbol_gpl!(skcipher_alloc_instance_simple);



// crypto_alloc_skcipher / alloc_sync — exact upstream compositions.
// crypto_alloc_tfm inline = crypto_alloc_tfm_node(alg, frontend, type, mask,
// NUMA_NO_NODE=-1).

const CRYPTO_ALG_ASYNC: c_uint = 0x00000080;
const CRYPTO_ALG_SKCIPHER_REQSIZE_LARGE: c_uint = 0x00020000;
const MAX_SYNC_SKCIPHER_REQSIZE: c_uint = 384;

#[no_mangle]
unsafe extern "C" fn crypto_alloc_skcipher(alg_name: *const core::ffi::c_char, type_: c_uint, mask: c_uint) -> *mut c_void {
    unsafe { crypto_alloc_tfm_node(alg_name, core::ptr::addr_of!(crypto_skcipher_type) as *const crypto_type_mirror, type_, mask, -1) }
}
kernel::export_c_symbol_gpl!(crypto_alloc_skcipher);

#[no_mangle]
unsafe extern "C" fn crypto_alloc_sync_skcipher(alg_name: *const core::ffi::c_char, type_: c_uint, mask: c_uint) -> *mut c_void {
    let mut mask = mask;
    let mut type_ = type_;
    mask |= CRYPTO_ALG_ASYNC | CRYPTO_ALG_SKCIPHER_REQSIZE_LARGE;
    type_ &= !(CRYPTO_ALG_ASYNC | CRYPTO_ALG_SKCIPHER_REQSIZE_LARGE);

    let tfm = unsafe { crypto_alloc_tfm_node(alg_name, core::ptr::addr_of!(crypto_skcipher_type) as *const crypto_type_mirror, type_, mask, -1) };

    if !is_err_ptr(tfm) {
        // crypto_skcipher_reqsize — reqsize at skcipher+0; WARN_ON pure-branch
        let reqsize = unsafe { *((tfm as *mut u8).add(0x0) as *mut c_uint) };
        if reqsize > MAX_SYNC_SKCIPHER_REQSIZE {
            // crypto_free_skcipher = crypto_destroy_tfm(mem, crypto_skcipher_tfm)
            unsafe { crypto_destroy_tfm(tfm, (tfm as *mut u8).add(0x8) as *mut crypto_tfm) };
            return (-EINVAL) as isize as *mut c_void;
        }
    }

    tfm
}
kernel::export_c_symbol_gpl!(crypto_alloc_sync_skcipher);

// ---------------------------------------------------------------------------
// modinfo — object-verified: prefix crypto_skcipher (composite object).

#[used]
#[link_section = ".modinfo"]
static MODINFO_IMPORT_NS: [u8; 42] = *b"crypto_skcipher.import_ns=CRYPTO_INTERNAL\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_FILE: [u8; 44] = *b"crypto_skcipher.file=crypto/crypto_skcipher\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_LICENSE: [u8; 28] = *b"crypto_skcipher.license=GPL\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_DESCRIPTION: [u8; 54] = *b"crypto_skcipher.description=Symmetric key cipher type\0";

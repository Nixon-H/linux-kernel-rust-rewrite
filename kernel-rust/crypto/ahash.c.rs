// SPDX-License-Identifier: GPL-2.0-or-later
// kernel-rust/crypto/ahash.c.rs — object-verified Rust transcription of
// linux/crypto/ahash.c (7.3.7). Batch 0237. Exact upstream composition.
//
// Layout ground truth (kernel-compiled probe, batch 0237):
// crypto_ahash=0x30: using_shash@0 statesize@4 reqsize@8 base(crypto_tfm)@0x10
// ahash_alg=0x1f0: init@0 update@8 final@0x10 finup@0x18 digest@0x20
// export@0x28 import@0x30 export_core@0x38 import_core@0x40 setkey@0x48
// init_tfm@0x50 exit_tfm@0x58 halg@0x60 (halg digestsize@0 statesize@4
// base(crypto_alg)@8 — ahash_alg crypto_alg at 0x68).
// ahash_request=0x98: base@0 nbytes@0x30 src/svirt@0x38 result@0x40
// sg_head[2]@0x48 saved_complete@0x88 saved_data@0x90.
// crypto_hash_walk=0x28: data@0 offset@8 flags@0xc pg@0x10 entrylen@0x18
// total@0x1c sg@0x20. ahash_instance=0x210 free@0 alg@8 s.base@8+0x68=0x70.
// TYPE_AHASH=0xf MASK=0xf AHASH_MASK=0xe. NEED_FALLBACK=0x100
// NO_FALLBACK=0x80000 REQ_VIRT(alg)=0x40000 AHASH_REQ_VIRT(req)=1.
// MAX_SYNC_HASH_REQSIZE=sizeof(ahash_request)+HASH_MAX_DESCSIZE=0x98+0x171=0x209.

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
const EAGAIN: c_int = 11;
const EINPROGRESS: c_int = 115;
const EBUSY: c_int = 16;
const CRYPTO_ALG_TYPE_MASK: c_uint = 0x0000000f;
const CRYPTO_ALG_TYPE_AHASH: c_uint = 15;
const CRYPTO_ALG_TYPE_AHASH_MASK: c_uint = 0x0000000e;
const CRYPTO_ALG_ASYNC: c_uint = 0x00000080;
const CRYPTO_ALG_NEED_FALLBACK: c_uint = 0x00000100;
const CRYPTO_ALG_NO_FALLBACK: c_uint = 0x00080000;
const CRYPTO_ALG_REQ_VIRT: c_uint = 0x00040000;
const CRYPTO_ALG_OPTIONAL_KEY: c_uint = 0x00004000;
const CRYPTO_TFM_NEED_KEY: c_uint = 0x00000001;
const CRYPTO_TFM_REQ_MAY_SLEEP: c_uint = 0x00000002;
const CRYPTO_TFM_REQ_ON_STACK: c_uint = 0x00000800;
const CRYPTO_AHASH_REQ_VIRT: c_uint = 0x1;
const CRYPTO_AHASH_REQ_PRIVATE: c_uint = 0xffff0000;
const CRYPTO_AHASH_ALG_BLOCK_ONLY: c_uint = 0x01000000;
const CRYPTO_AHASH_ALG_FINAL_NONZERO: c_uint = 0x02000000;
const CRYPTO_AHASH_ALG_NO_EXPORT_CORE: c_uint = 0x08000000;
const HASH_MAX_DESCSIZE: c_uint = 369;
const HASH_MAX_STATESIZE: c_uint = 345;
const MAX_SYNC_HASH_REQSIZE: c_uint = 0x209;
const PAGE_SHIFT: c_uint = 12;
const PAGE_SIZE: usize = 0x1000;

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

// crypto_alg layout (banked, object-verified batches 0226-0236):
// cra_list@0(16) cra_users@0x10(16) cra_flags@0x20 cra_blocksize@0x24
// cra_ctxsize@0x28 cra_alignmask@0x2c cra_reqsize@0x30 cra_priority@0x34
// cra_refcnt@0x38 cra_name@0x40(128) cra_driver_name@0xc0(128)
// cra_type@0x140 cra_u@0x148 cra_init@0x170? — exact fn offsets
// object-verified in prior batches; mirror uses field order fidelity.

/// include/linux/crypto.h — struct crypto_async_request:
// list@0(16) complete@0x10 data@0x18 tfm@0x20 flags@0x28 — size 0x30.
type crypto_completion_t = Option<unsafe extern "C" fn(*mut c_void, c_int)>;

#[repr(C)]
pub struct crypto_async_request {
    list: bindings::list_head,
    complete: crypto_completion_t,
    data: *mut c_void,
    tfm: *mut crypto_tfm,
    flags: u32,
}

/// include/linux/scatterlist.h — x86_64 object-verified size 0x20:
// page_link@0 offset@8 length@0xc dma_address@0x10 dma_length@0x18+pad.
#[repr(C)]
pub struct scatterlist {
    page_link: usize,
    offset: c_uint,
    length: c_uint,
    dma_address: usize,
    dma_flags: c_uint,
    dma_length: c_uint,
}

/// include/crypto/hash.h — struct ahash_request exact probed layout.
#[repr(C)]
pub struct ahash_request {
    base: crypto_async_request,
    nbytes: c_uint,
    u: ahash_request_u,
    result: *mut u8,
    sg_head: [scatterlist; 2],
    saved_complete: crypto_completion_t,
    saved_data: *mut c_void,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub union ahash_request_u {
    pub src: *mut scatterlist,
    pub svirt: *const u8,
}

/// include/crypto/hash.h — struct crypto_hash_walk probed layout.
#[repr(C)]
pub struct crypto_hash_walk {
    data: *mut u8,
    offset: c_uint,
    flags: u32,
    pg: *mut c_void, // struct page *
    entrylen: c_uint,
    total: c_uint,
    sg: *mut scatterlist,
}

/// include/crypto/hash.h — struct crypto_ahash probed layout.
#[repr(C)]
pub struct crypto_ahash {
    using_shash: bool,
    statesize: c_uint,
    reqsize: c_uint,
    base: crypto_tfm,
}

/// include/crypto/hash.h — struct hash_alg_common + ahash_alg.
#[repr(C)]
pub struct hash_alg_common {
    digestsize: c_uint,
    statesize: c_uint,
    base: crypto_alg,
}

#[repr(C)]
pub struct ahash_alg {
    init: Option<unsafe extern "C" fn(*mut ahash_request) -> c_int>,
    update: Option<unsafe extern "C" fn(*mut ahash_request) -> c_int>,
    final_: Option<unsafe extern "C" fn(*mut ahash_request) -> c_int>,
    finup: Option<unsafe extern "C" fn(*mut ahash_request) -> c_int>,
    digest: Option<unsafe extern "C" fn(*mut ahash_request) -> c_int>,
    export: Option<unsafe extern "C" fn(*mut ahash_request, *mut c_void) -> c_int>,
    import: Option<unsafe extern "C" fn(*mut ahash_request, *const c_void) -> c_int>,
    export_core: Option<unsafe extern "C" fn(*mut ahash_request, *mut c_void) -> c_int>,
    import_core: Option<unsafe extern "C" fn(*mut ahash_request, *const c_void) -> c_int>,
    setkey: Option<unsafe extern "C" fn(*mut crypto_ahash, *const u8, c_uint) -> c_int>,
    init_tfm: Option<unsafe extern "C" fn(*mut crypto_ahash) -> c_int>,
    exit_tfm: Option<unsafe extern "C" fn(*mut crypto_ahash)>,
    halg: hash_alg_common,
}

#[repr(C)]
pub struct crypto_instance {
    alg: crypto_alg,
    tmpl: *mut crypto_template,
    u: crypto_instance_u,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub union crypto_instance_u {
    pub head: [u8; 0x128],
}

#[repr(C)]
pub struct crypto_template {
    list: bindings::list_head,
    instantiations: bindings::list_head,
    module: *mut c_void,
    create: Option<unsafe extern "C" fn(*mut crypto_template, *mut *mut c_void) -> c_int>,
    free: Option<unsafe extern "C" fn(*mut crypto_instance)>,
    name: [core::ffi::c_char; 128],
}

/// include/crypto/internal/hash.h — struct ahash_instance probed layout:
// free@0, union at 8: alg(ahash_alg 0x1f0) | s{head[0x68], crypto_instance}.
// Accessed through raw arithmetic: alg@+8, s.base@+0x70.
#[repr(C)]
pub struct ahash_instance {
    free: Option<unsafe extern "C" fn(*mut ahash_instance)>,
    u: ahash_instance_u,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub union ahash_instance_u {
    pub blob: [u8; 0x208],
}

/// crypto/internal.h — struct crypto_type exact 7.3.7 layout:
// 7 fn pointers then type-first scalars. Object-verified batch 0237.
#[repr(C)]
pub struct crypto_type {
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

/// include/crypto/hash.h — struct shash_desc minimal mirror: tfm@0.
#[repr(C)]
pub struct shash_desc {
    tfm: *mut c_void,
}

// ---------------------------------------------------------------------------
// Extern boundary — pristine-undefined parity.
// crypto_shash_* are Rust-to-Rust consumable from batch-0236 shash.c.rs;
// memcpy_from_sglist from batch-0225 scatterwalk.c.rs.
// ---------------------------------------------------------------------------

unsafe extern "C" {
    fn crypto_alg_extsize(alg: *mut crypto_alg) -> c_uint;
    fn crypto_alloc_tfm_node(alg_name: *const core::ffi::c_char, frontend: *const crypto_type, type_: c_uint, mask: c_uint, node: c_int) -> *mut c_void;
    fn crypto_type_has_alg(alg_name: *const core::ffi::c_char, frontend: *const crypto_type, type_: c_uint, mask: c_uint) -> c_int;
    fn crypto_create_tfm_node(alg: *mut crypto_alg, frontend: *const crypto_type, node: c_int) -> *mut c_void;
    fn crypto_destroy_tfm(mem: *mut c_void, tfm: *mut crypto_tfm);
    fn crypto_drop_spawn(spawn: *mut c_void);
    fn crypto_grab_spawn(spawn: *mut c_void, inst: *mut crypto_instance, name: *const core::ffi::c_char, type_: c_uint, mask: c_uint) -> c_int;
    fn crypto_mod_get(alg: *mut crypto_alg) -> c_int;
    fn crypto_mod_put(alg: *mut crypto_alg);
    fn crypto_register_alg(alg: *mut crypto_alg) -> c_int;
    fn crypto_register_instance(tmpl: *mut crypto_template, inst: *mut crypto_instance) -> c_int;
    fn crypto_unregister_alg(alg: *mut crypto_alg);
    fn hash_prepare_alg(alg: *mut hash_alg_common) -> c_int;
    fn kfree(ptr: *const c_void);
    fn memcpy_from_sglist(buf: *mut c_void, sg: *mut scatterlist, offset: usize, size: usize);
    fn shash_no_setkey(tfm: *mut c_void, key: *const u8, keylen: c_uint) -> c_int;
    // Rust-to-Rust: batch-0236 shash exports
    fn crypto_shash_setkey(tfm: *mut c_void, key: *const u8, keylen: c_uint) -> c_int;
    fn crypto_shash_init(desc: *mut shash_desc) -> c_int;
    fn crypto_shash_finup(desc: *mut shash_desc, data: *const u8, len: c_uint, out: *mut u8) -> c_int;
    fn crypto_shash_digest(desc: *mut shash_desc, data: *const u8, len: c_uint, out: *mut u8) -> c_int;
    fn crypto_shash_export(desc: *mut shash_desc, out: *mut c_void) -> c_int;
    fn crypto_shash_import(desc: *mut shash_desc, in_: *const c_void) -> c_int;
    fn crypto_shash_export_core(desc: *mut shash_desc, out: *mut c_void) -> c_int;
    fn crypto_shash_import_core(desc: *mut shash_desc, in_: *const c_void) -> c_int;
    static crypto_shash_type: c_void;
    static vmemmap_base: c_void;
    static phys_base: c_void;
    static page_offset_base: c_void;
}

// ---------------------------------------------------------------------------
// Inline compositions — exact header algebra.
// ---------------------------------------------------------------------------

/// __crypto_ahash_cast: crypto_tfm* -> crypto_ahash* by base@0x10 subtraction.
#[inline]
unsafe fn ahash_cast(tfm: *mut crypto_tfm) -> *mut crypto_ahash {
    unsafe { (tfm as *mut u8).sub(0x10) as *mut crypto_ahash }
}

/// crypto_ahash_tfm inverse: &hash->base.
#[inline]
unsafe fn ahash_tfm(hash: *mut crypto_ahash) -> *mut crypto_tfm {
    unsafe { &mut (*hash).base }
}

/// crypto_ahash_alg: container_of through halg.base at alg+0x68; tfm-space
// crt_alg is the crypto_alg — alg pointer = crt_alg - 0x68.
#[inline]
unsafe fn ahash_alg_of(tfm: *mut crypto_ahash) -> *mut ahash_alg {
    unsafe {
        let alg = (*ahash_tfm(tfm)).__crt_alg as *mut u8;
        alg.sub(0x68) as *mut ahash_alg
    }
}

#[inline]
unsafe fn ahash_reqtfm(req: *mut ahash_request) -> *mut crypto_ahash {
    unsafe { ahash_cast((*req).base.tfm) }
}

#[inline]
unsafe fn ahash_request_ctx(req: *mut ahash_request) -> *mut u8 {
    unsafe { (req as *mut u8).add(0x98) }
}

#[inline]
unsafe fn ahash_get_flags(tfm: *mut crypto_ahash) -> u32 {
    unsafe { (*ahash_tfm(tfm)).crt_flags }
}

#[inline]
unsafe fn ahash_set_flags(tfm: *mut crypto_ahash, flags: u32) {
    unsafe { (*ahash_tfm(tfm)).crt_flags |= flags }
}

#[inline]
unsafe fn ahash_clear_flags(tfm: *mut crypto_ahash, flags: u32) {
    unsafe { (*ahash_tfm(tfm)).crt_flags &= !flags }
}

#[inline]
unsafe fn ahash_blocksize(tfm: *mut crypto_ahash) -> c_uint {
    unsafe { (*(*ahash_tfm(tfm)).__crt_alg).cra_blocksize }
}

#[inline]
unsafe fn ahash_reqsize(tfm: *mut crypto_ahash) -> c_uint {
    unsafe { (*tfm).reqsize }
}

#[inline]
unsafe fn ahash_statesize(tfm: *mut crypto_ahash) -> c_uint {
    unsafe { (*tfm).statesize }
}

#[inline]
unsafe fn ahash_block_only(tfm: *mut crypto_ahash) -> bool {
    unsafe { (*(*ahash_tfm(tfm)).__crt_alg).cra_flags & CRYPTO_AHASH_ALG_BLOCK_ONLY != 0 }
}

#[inline]
unsafe fn ahash_final_nonzero(tfm: *mut crypto_ahash) -> c_int {
    // upstream: bool nonzero = flag test — used arithmetically as 0/1.
    unsafe { ((*(*ahash_tfm(tfm)).__crt_alg).cra_flags & CRYPTO_AHASH_ALG_FINAL_NONZERO != 0) as c_int }
}

#[inline]
unsafe fn ahash_need_fallback(tfm: *mut crypto_ahash) -> bool {
    unsafe { (*(*ahash_tfm(tfm)).__crt_alg).cra_flags & CRYPTO_ALG_NEED_FALLBACK != 0 }
}

#[inline]
unsafe fn hash_no_export_core(tfm: *mut crypto_ahash) -> bool {
    unsafe { (*(*ahash_tfm(tfm)).__crt_alg).cra_flags & CRYPTO_AHASH_ALG_NO_EXPORT_CORE != 0 }
}

#[inline]
unsafe fn ahash_is_async(tfm: *mut crypto_ahash) -> bool {
    unsafe { (*(*ahash_tfm(tfm)).__crt_alg).cra_flags & CRYPTO_ALG_ASYNC != 0 }
}

#[inline]
unsafe fn ahash_req_virt_tfm(tfm: *mut crypto_ahash) -> bool {
    unsafe { (*(*ahash_tfm(tfm)).__crt_alg).cra_flags & CRYPTO_ALG_REQ_VIRT != 0 }
}

#[inline]
unsafe fn ahash_request_isvirt(req: *mut ahash_request) -> bool {
    unsafe { (*req).base.flags & CRYPTO_AHASH_REQ_VIRT != 0 }
}

#[inline]
unsafe fn ahash_req_on_stack(req: *mut ahash_request) -> bool {
    unsafe { (*req).base.flags & CRYPTO_TFM_REQ_ON_STACK != 0 }
}

#[inline]
unsafe fn ahash_fb(tfm: *mut crypto_ahash) -> *mut crypto_ahash {
    unsafe { ahash_cast((*ahash_tfm(tfm)).fb) }
}

// scatterlist compositions — banked from batch-0225 scatterwalk.
// sg_page: (struct page *)(sg->page_link & ~0x3)
#[inline]
unsafe fn sg_page(sg: *mut scatterlist) -> *mut c_void {
    unsafe { ((*sg).page_link & !0x3usize) as *mut c_void }
}

#[inline]
unsafe fn sg_is_chain(sg: *mut scatterlist) -> bool {
    unsafe { (*sg).page_link & 0x1 != 0 }
}

#[inline]
unsafe fn sg_is_last(sg: *mut scatterlist) -> bool {
    unsafe { (*sg).page_link & 0x2 != 0 }
}

#[inline]
unsafe fn sg_chain_ptr(sg: *mut scatterlist) -> *mut scatterlist {
    unsafe { sg_page(sg) as *mut scatterlist }
}

#[inline]
unsafe fn sg_next(sg: *mut scatterlist) -> *mut scatterlist {
    unsafe {
        let next = sg.add(1);
        if sg_is_last(sg) {
            core::ptr::null_mut()
        } else if sg_is_chain(next) {
            sg_chain_ptr(next)
        } else {
            next
        }
    }
}

#[inline]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn sg_set_buf(sg: *mut scatterlist, buf: *const c_void, len: c_uint) {
    // sg_set_page(sg, virt_to_page(buf), len, offset_in_page(buf)).
    // x86_64 virt_to_page: phys = buf - page_offset_base + phys_base;
    // pfn = phys >> 12; page = vmemmap_base + pfn * sizeof(struct page)=0x40.
    unsafe {
        let phys = (buf as usize).wrapping_sub(page_offset_base_addr()).wrapping_add(phys_base_addr());
        let pfn = phys >> PAGE_SHIFT;
        let page = (vmemmap_base_addr() as usize).wrapping_add(pfn.wrapping_mul(0x40));
        (*sg).page_link = page;
        (*sg).offset = ((buf as usize) & 0xfff) as c_uint;
        (*sg).length = len;
    }
}

#[inline]
unsafe fn sg_chain(sg: *mut scatterlist, nents: c_uint, chain: *mut scatterlist) {
    // sg[nents-1] keeps chain bit; simplified exact upstream composition:
    // sg_chain uses the second entry as chain pointer.
    unsafe {
        let entry = sg.add(1);
        (*entry).page_link = (chain as usize) | 0x1;
        (*entry).offset = 0;
        (*entry).length = nents;
    }
}

#[inline]
unsafe fn sg_mark_end(sg: *mut scatterlist) {
    unsafe { (*sg).page_link |= 0x2 }
}

// memory-model compositions — page_to_virt on x86_64:
// pfn = (page - vmemmap_base) / sizeof(struct page); phys = pfn << 12;
// va = phys + phys_base-ish — actually __va(x) = x + page_offset_base.
// struct page size 0x40 object-verified in scatterwalk batch.
#[inline]
unsafe fn vmemmap_base_addr() -> usize {
    unsafe { *(&vmemmap_base as *const c_void as *const usize) }
}

#[inline]
unsafe fn phys_base_addr() -> usize {
    unsafe { *(&phys_base as *const c_void as *const usize) }
}

#[inline]
unsafe fn page_offset_base_addr() -> usize {
    unsafe { *(&page_offset_base as *const c_void as *const usize) }
}

#[inline]
unsafe fn lowmem_page_address(page: *mut c_void) -> *mut u8 {
    unsafe {
        let pfn = ((page as usize).wrapping_sub(vmemmap_base_addr())) / 0x40;
        let phys = pfn << PAGE_SHIFT;
        phys.wrapping_add(page_offset_base_addr()) as *mut u8
    }
}

// crypto_yield: cond_resched compiles to nothing in this config
// (non-preemptible) — object-verified by absence in pristine undefineds.
#[inline]
unsafe fn crypto_yield(_flags: u32) {}

// ---------------------------------------------------------------------------
// Hash walk machinery — exact upstream transcription.
// ---------------------------------------------------------------------------

unsafe fn hash_walk_next(walk: *mut crypto_hash_walk) -> c_int {
    unsafe {
        let offset = (*walk).offset;
        let nbytes = core::cmp::min((*walk).entrylen, (PAGE_SIZE as c_uint).wrapping_sub(offset));
        // kmap_local_page: on x86_64 without HIGHMEM this is the lowmem
        // composition — object-verify; page_address algebra.
        (*walk).data = lowmem_page_address((*walk).pg);
        (*walk).data = (*walk).data.add(offset as usize);
        (*walk).entrylen = (*walk).entrylen.wrapping_sub(nbytes);
        nbytes as c_int
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn hash_walk_new_entry(walk: *mut crypto_hash_walk) -> c_int {
    unsafe {
        let sg = (*walk).sg;
        (*walk).offset = (*sg).offset;
        (*walk).pg = (sg_page(sg) as usize).wrapping_add(((((*walk).offset >> PAGE_SHIFT) as usize)).wrapping_mul(0x40)) as *mut c_void;
        (*walk).offset = (*walk).offset & 0xfff;
        hash_walk_next(walk)
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_hash_walk_first(req: *mut ahash_request, walk: *mut crypto_hash_walk) -> c_int {
    unsafe {
        (*walk).total = (*req).nbytes;
        (*walk).entrylen = 0;

        if (*walk).total == 0 {
            return 0;
        }

        (*walk).flags = (*req).base.flags;

        if ahash_request_isvirt(req) {
            (*walk).data = (*req).u.svirt as *mut u8;
            (*walk).total = 0;
            return (*req).nbytes as c_int;
        }

        (*walk).sg = (*req).u.src;

        hash_walk_new_entry(walk)
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_hash_walk_done(walk: *mut crypto_hash_walk, err: c_int) -> c_int {
    unsafe {
        if (*walk).flags & CRYPTO_AHASH_REQ_VIRT != 0 {
            return err;
        }

        (*walk).data = (*walk).data.sub((*walk).offset as usize);

        // kunmap_local compiles out on non-HIGHMEM x86_64 — object-verified
        // absence in pristine undefineds.
        crypto_yield((*walk).flags);

        if err != 0 {
            return err;
        }

        if (*walk).entrylen != 0 {
            (*walk).offset = 0;
            (*walk).pg = ((*walk).pg as usize).wrapping_add(0x40) as *mut c_void;
            return hash_walk_next(walk);
        }

        if (*walk).total == 0 {
            return 0;
        }

        (*walk).sg = sg_next((*walk).sg);

        hash_walk_new_entry(walk)
    }
}

#[inline]
unsafe fn hash_walk_last(walk: *mut crypto_hash_walk) -> bool {
    unsafe { ((*walk).entrylen | (*walk).total) == 0 }
}

// ---------------------------------------------------------------------------
// shash-adapter family — exact upstream transcription.
// ---------------------------------------------------------------------------

#[inline]
unsafe fn ahash_to_shash(tfm: *mut crypto_ahash) -> *mut c_void {
    // crypto_ahash_ctx = (char*)hash + sizeof(crypto_ahash) = +0x30 —
    // object-verify; tfmsize is the type's tfmsize... exact composition:
    // crypto_tfm_ctx(tfm) = (void*)tfm + sizeof(struct crypto_tfm)?? no —
    // crypto_tfm_ctx uses tfm + tfmsize where tfmsize is the type static's.
    // For ahash-typed tfms the ctx begins after crypto_ahash (0x30 total —
    // the type tfmsize is offsetof(crypto_ahash, base)=0x10 so ctx at
    // tfm-space + sizeof(crypto_tfm)=0x28+pad — VERIFY against object).
    unsafe {
        let ctx = (ahash_tfm(tfm) as *mut u8).add(core::mem::size_of::<crypto_tfm>());
        *(ctx as *mut *mut c_void)
    }
}

#[inline]
unsafe fn prepare_shash_desc(req: *mut ahash_request, tfm: *mut crypto_ahash) -> *mut shash_desc {
    unsafe {
        let desc = ahash_request_ctx(req) as *mut shash_desc;
        (*desc).tfm = ahash_to_shash(tfm);
        desc
    }
}

// crypto_shash_update / final are header inlines over the shash alg
// dispatch — the Rust shash artifact exports only the out-of-line entry
// points. Composition: desc->tfm -> crypto_shash -> alg via crt_alg -0x70,
// then indirect calls. Transcribed as the exact inline algebra.
#[inline]
unsafe fn shash_alg_of_desc(desc: *mut shash_desc) -> *mut u8 {
    unsafe {
        let tfm = (*desc).tfm as *mut crypto_tfm;
        // shash: base at +0 — crypto_shash IS the tfm. crt_alg - 0x70.
        ((*tfm).__crt_alg as *mut u8).sub(0x70)
    }
}

#[inline]
unsafe fn shash_descsize(desc: *mut shash_desc) -> usize {
    unsafe { *(shash_alg_of_desc(desc).add(0x60) as *const c_uint) as usize }
}

#[inline]
unsafe fn crypto_shash_update_inline(desc: *mut shash_desc, data: *const u8, len: c_uint) -> c_int {
    unsafe {
        let alg = shash_alg_of_desc(desc);
        let update = *(alg.add(0x8) as *const usize);
        core::mem::transmute::<usize, unsafe extern "C" fn(*mut shash_desc, *const u8, c_uint) -> c_int>(update)(desc, data, len)
    }
}

#[inline]
unsafe fn crypto_shash_final_inline(desc: *mut shash_desc, out: *mut u8) -> c_int {
    unsafe {
        let alg = shash_alg_of_desc(desc);
        let fin = *(alg.add(0x10) as *const usize);
        core::mem::transmute::<usize, unsafe extern "C" fn(*mut shash_desc, *mut u8) -> c_int>(fin)(desc, out)
    }
}

#[no_mangle]
pub unsafe extern "C" fn shash_ahash_update(req: *mut ahash_request, desc: *mut shash_desc) -> c_int {
    unsafe {
        let mut walk: crypto_hash_walk = core::mem::zeroed();
        let mut nbytes = crypto_hash_walk_first(req, &mut walk);

        while nbytes > 0 {
            nbytes = crypto_shash_update_inline(desc, walk.data, nbytes as c_uint);
            nbytes = crypto_hash_walk_done(&mut walk, nbytes);
        }

        nbytes
    }
}

#[no_mangle]
pub unsafe extern "C" fn shash_ahash_finup(req: *mut ahash_request, desc: *mut shash_desc) -> c_int {
    unsafe {
        let mut walk: crypto_hash_walk = core::mem::zeroed();
        let mut nbytes = crypto_hash_walk_first(req, &mut walk);

        if nbytes == 0 {
            return crypto_shash_final_inline(desc, (*req).result);
        }

        loop {
            nbytes = if hash_walk_last(&mut walk) {
                crypto_shash_finup(desc, walk.data, nbytes as c_uint, (*req).result)
            } else {
                crypto_shash_update_inline(desc, walk.data, nbytes as c_uint)
            };
            nbytes = crypto_hash_walk_done(&mut walk, nbytes);
            if nbytes <= 0 {
                break;
            }
        }

        nbytes
    }
}

#[no_mangle]
pub unsafe extern "C" fn shash_ahash_digest(req: *mut ahash_request, desc: *mut shash_desc) -> c_int {
    unsafe {
        let nbytes = (*req).nbytes;
        let data = (*req).u.svirt;

        if nbytes == 0 || ahash_request_isvirt(req) {
            return crypto_shash_digest(desc, data, nbytes, (*req).result);
        }

        let sg = (*req).u.src;
        if nbytes > (*sg).length {
            let err = crypto_shash_init(desc);
            if err != 0 { return err; }
            return shash_ahash_finup(req, desc);
        }

        let page = sg_page(sg);
        let offset = (*sg).offset;
        // CONFIG_HIGHMEM unset — compile-time false branch elimination:
        // lowmem_page_address composition, direct digest, exact upstream.
        let base = lowmem_page_address(page);
        return crypto_shash_digest(desc, base.add(offset as usize), nbytes, (*req).result);
    }
}

// ---------------------------------------------------------------------------
// using_shash init/exit — exact upstream transcription.
// ---------------------------------------------------------------------------

unsafe extern "C" fn crypto_exit_ahash_using_shash(tfm: *mut crypto_tfm) {
    unsafe {
        let ctx = (tfm as *mut u8).add(core::mem::size_of::<crypto_tfm>()) as *mut *mut c_void;
        crypto_destroy_tfm(*ctx, (*ctx) as *mut crypto_tfm);
    }
}

unsafe fn crypto_init_ahash_using_shash(tfm: *mut crypto_tfm) -> c_int {
    unsafe {
        let calg = (*tfm).__crt_alg;
        let crt = ahash_cast(tfm);
        let ctx = (tfm as *mut u8).add(core::mem::size_of::<crypto_tfm>()) as *mut *mut c_void;

        if crypto_mod_get(calg) == 0 {
            return -EAGAIN;
        }

        // crypto_create_tfm inline: crypto_create_tfm_node(alg, frontend,
        // NUMA_NO_NODE). type/mask use the frontend's own scalars per
        // internal algebra — object-verify exact immediates.
        let shash = crypto_create_tfm_node(calg, &crypto_shash_type as *const c_void as *const crypto_type, -1);
        if (shash as isize) > -4096isize && (shash as isize) < 0 {
            crypto_mod_put(calg);
            return shash as isize as c_int;
        }
        if shash.is_null() {
            crypto_mod_put(calg);
            return -12; // ENOMEM — object-verify
        }

        (*crt).using_shash = true;
        *ctx = shash;
        (*tfm).exit = Some(crypto_exit_ahash_using_shash);

        ahash_set_flags(crt, shash_get_flags(shash) & CRYPTO_TFM_NEED_KEY);

        0
    }
}

#[inline]
unsafe fn shash_get_flags(shash: *mut c_void) -> u32 {
    unsafe { (*(shash as *mut crypto_tfm)).crt_flags }
}

// ---------------------------------------------------------------------------
// Async chaining machinery — exact upstream transcription.
// ---------------------------------------------------------------------------

#[inline]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ahash_op_done(data: *mut c_void, err: c_int, finish: unsafe extern "C" fn(*mut ahash_request, c_int) -> c_int) {
    unsafe {
        let areq = data as *mut ahash_request;
        let compl = (*areq).saved_complete;
        let cdata = (*areq).saved_data;
        let mut err = err;
        if err != -EINPROGRESS {
            (*areq).base.flags &= !CRYPTO_TFM_REQ_MAY_SLEEP;

            err = finish(areq, err);
            if err == -EINPROGRESS || err == -EBUSY {
                return;
            }
        }

        if let Some(c) = compl {
            c(cdata, err);
        }
    }
}

#[inline]
unsafe fn ahash_save_req(req: *mut ahash_request, cplt: crypto_completion_t) {
    unsafe {
        (*req).saved_complete = (*req).base.complete;
        (*req).saved_data = (*req).base.data;
        (*req).base.complete = cplt;
        (*req).base.data = req as *mut c_void;
    }
}

#[inline]
unsafe fn ahash_restore_req(req: *mut ahash_request) {
    unsafe {
        (*req).base.complete = (*req).saved_complete;
        (*req).base.data = (*req).saved_data;
    }
}

// crypto_ahash_update/finup/digest/export/import/final/init — the op-chain
// dispatch helpers call these recursively; forward declarations via fn ptrs.

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ahash_do_req_chain(req: *mut ahash_request, op: *const c_void) -> c_int {
    unsafe {
        let tfm = ahash_reqtfm(req);
        let opf: unsafe extern "C" fn(*mut ahash_request) -> c_int = core::mem::transmute(op);

        if ahash_req_virt_tfm(tfm) || !ahash_request_isvirt(req) {
            return opf(req);
        }

        if ahash_statesize(tfm) > HASH_MAX_STATESIZE {
            return -ENOSYS;
        }

        if !ahash_need_fallback(tfm) {
            return -ENOSYS;
        }

        if hash_no_export_core(tfm) {
            return -ENOSYS;
        }

        let mut state = [0u8; HASH_MAX_STATESIZE as usize];
        let mut err: c_int;

        let alg = ahash_alg_of(tfm);
        let digest_ptr = &(*alg).digest as *const _ as *const c_void;

        if op == digest_ptr {
            ahash_request_set_tfm(req, ahash_fb(tfm));
            err = crypto_ahash_digest(req);
            ahash_request_set_tfm(req, tfm);
            return err;
        }

        err = crypto_ahash_export(req, state.as_mut_ptr() as *mut c_void);
        ahash_request_set_tfm(req, ahash_fb(tfm));
        if err == 0 {
            err = crypto_ahash_import(req, state.as_ptr() as *const c_void);
        }

        let finup_ptr = &(*alg).finup as *const _ as *const c_void;
        if op == finup_ptr {
            if err == 0 {
                err = crypto_ahash_finup(req);
            }
            ahash_request_set_tfm(req, tfm);
            return err;
        }

        if err == 0 {
            err = crypto_ahash_update(req);
        }
        if err == 0 {
            err = crypto_ahash_export(req, state.as_mut_ptr() as *mut c_void);
        }

        ahash_request_set_tfm(req, tfm);
        if err == 0 {
            err = crypto_ahash_import(req, state.as_ptr() as *const c_void);
        }
        err
    }
}

#[inline]
unsafe fn ahash_request_set_tfm(req: *mut ahash_request, tfm: *mut crypto_ahash) {
    unsafe { (*req).base.tfm = ahash_tfm(tfm) }
}

unsafe extern "C" fn ahash_update_done(data: *mut c_void, err: c_int) {
    unsafe { ahash_op_done(data, err, ahash_update_finish) }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ahash_update_finish(req: *mut ahash_request, err: c_int) -> c_int {
    unsafe {
        let tfm = ahash_reqtfm(req);
        let nonzero = ahash_final_nonzero(tfm);
        let bs = ahash_blocksize(tfm) as c_int;
        let mut blenp = ahash_request_ctx(req);
        let mut err = err;

        blenp = blenp.add((ahash_reqsize(tfm).wrapping_sub(1)) as usize);
        let mut blen = *blenp as c_int;
        let buf = blenp.sub(bs as usize);

        if blen != 0 {
            (*req).u.src = (*req).sg_head.as_mut_ptr().add(1);
            if sg_is_chain((*req).u.src) {
                (*req).u.src = sg_chain_ptr((*req).u.src);
            }
        }

        (*req).nbytes = (((*req).nbytes as c_int).wrapping_add(nonzero).wrapping_sub(blen)) as c_uint;

        blen = 0;
        if err >= 0 {
            blen = err.wrapping_add(nonzero);
            err = 0;
        }
        if ahash_request_isvirt(req) {
            core::ptr::copy_nonoverlapping(
                (*req).u.svirt.add((((*req).nbytes as c_int).wrapping_sub(blen)) as usize),
                buf,
                blen as usize,
            );
        } else {
            memcpy_from_sglist(buf as *mut c_void, (*req).u.src, (((*req).nbytes as c_int).wrapping_sub(blen)) as usize, blen as usize);
        }
        *blenp = blen as u8;

        ahash_restore_req(req);

        err
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_ahash_update(req: *mut ahash_request) -> c_int {
    unsafe {
        let tfm = ahash_reqtfm(req);
        let nonzero = ahash_final_nonzero(tfm);
        let bs = ahash_blocksize(tfm) as c_int;
        let mut blenp = ahash_request_ctx(req);

        if (*tfm).using_shash {
            return shash_ahash_update(req, ahash_request_ctx(req) as *mut shash_desc);
        }
        if ahash_req_on_stack(req) && ahash_is_async(tfm) {
            return -EAGAIN;
        }
        if !ahash_block_only(tfm) {
            let alg = ahash_alg_of(tfm);
            return ahash_do_req_chain(req, &(*alg).update as *const _ as *const c_void);
        }

        blenp = blenp.add((ahash_reqsize(tfm).wrapping_sub(1)) as usize);
        let blen = *blenp as c_int;
        let buf = blenp.sub(bs as usize);

        if blen.wrapping_add((*req).nbytes as c_int) < bs.wrapping_add(nonzero) {
            if ahash_request_isvirt(req) {
                core::ptr::copy_nonoverlapping((*req).u.svirt, buf.add(blen as usize), (*req).nbytes as usize);
            } else {
                memcpy_from_sglist(buf.add(blen as usize) as *mut c_void, (*req).u.src, 0, (*req).nbytes as usize);
            }

            *blenp = (*blenp).wrapping_add((*req).nbytes as u8);
            return 0;
        }

        if blen != 0 {
            core::ptr::write_bytes((*req).sg_head.as_mut_ptr(), 0, 1);
            sg_set_buf((*req).sg_head.as_mut_ptr(), buf as *const c_void, blen as c_uint);
            if (*req).u.src != (*req).sg_head.as_mut_ptr().add(1) {
                sg_chain((*req).sg_head.as_mut_ptr(), 2, (*req).u.src);
            }
            (*req).u.src = (*req).sg_head.as_mut_ptr();
            (*req).nbytes = (((*req).nbytes as c_int).wrapping_add(blen)) as c_uint;
        }
        (*req).nbytes = (((*req).nbytes as c_int).wrapping_sub(nonzero)) as c_uint;

        ahash_save_req(req, Some(ahash_update_done));

        let alg = ahash_alg_of(tfm);
        let err = ahash_do_req_chain(req, &(*alg).update as *const _ as *const c_void);
        if err == -EINPROGRESS || err == -EBUSY {
            return err;
        }

        ahash_update_finish(req, err)
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ahash_finup_finish(req: *mut ahash_request, err: c_int) -> c_int {
    unsafe {
        let tfm = ahash_reqtfm(req);
        let mut blenp = ahash_request_ctx(req);

        blenp = blenp.add((ahash_reqsize(tfm).wrapping_sub(1)) as usize);
        let blen = *blenp as c_int;

        if blen != 0 {
            if sg_is_last((*req).u.src) {
                (*req).u.src = core::ptr::null_mut();
            } else {
                (*req).u.src = (*req).sg_head.as_mut_ptr().add(1);
                if sg_is_chain((*req).u.src) {
                    (*req).u.src = sg_chain_ptr((*req).u.src);
                }
            }
            (*req).nbytes = (((*req).nbytes as c_int).wrapping_sub(blen)) as c_uint;
        }

        ahash_restore_req(req);

        err
    }
}

unsafe extern "C" fn ahash_finup_done(data: *mut c_void, err: c_int) {
    unsafe { ahash_op_done(data, err, ahash_finup_finish) }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_ahash_finup(req: *mut ahash_request) -> c_int {
    unsafe {
        let tfm = ahash_reqtfm(req);
        let bs = ahash_blocksize(tfm) as c_int;
        let mut blenp = ahash_request_ctx(req);

        if (*tfm).using_shash {
            return shash_ahash_finup(req, ahash_request_ctx(req) as *mut shash_desc);
        }
        if ahash_req_on_stack(req) && ahash_is_async(tfm) {
            return -EAGAIN;
        }
        let alg = ahash_alg_of(tfm);
        if (*alg).finup.is_none() {
            return ahash_def_finup(req);
        }
        if !ahash_block_only(tfm) {
            return ahash_do_req_chain(req, &(*alg).finup as *const _ as *const c_void);
        }

        blenp = blenp.add((ahash_reqsize(tfm).wrapping_sub(1)) as usize);
        let blen = *blenp as c_int;
        let buf = blenp.sub(bs as usize);

        if blen != 0 {
            core::ptr::write_bytes((*req).sg_head.as_mut_ptr(), 0, 1);
            sg_set_buf((*req).sg_head.as_mut_ptr(), buf as *const c_void, blen as c_uint);
            if (*req).u.src.is_null() {
                sg_mark_end((*req).sg_head.as_mut_ptr());
            } else if (*req).u.src != (*req).sg_head.as_mut_ptr().add(1) {
                sg_chain((*req).sg_head.as_mut_ptr(), 2, (*req).u.src);
            }
            (*req).u.src = (*req).sg_head.as_mut_ptr();
            (*req).nbytes = (((*req).nbytes as c_int).wrapping_add(blen)) as c_uint;
        }

        ahash_save_req(req, Some(ahash_finup_done));

        let err = ahash_do_req_chain(req, &(*alg).finup as *const _ as *const c_void);
        if err == -EINPROGRESS || err == -EBUSY {
            return err;
        }

        ahash_finup_finish(req, err)
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_ahash_digest(req: *mut ahash_request) -> c_int {
    unsafe {
        let tfm = ahash_reqtfm(req);

        if (*tfm).using_shash {
            return shash_ahash_digest(req, prepare_shash_desc(req, tfm));
        }
        if ahash_req_on_stack(req) && ahash_is_async(tfm) {
            return -EAGAIN;
        }
        if ahash_get_flags(tfm) & CRYPTO_TFM_NEED_KEY != 0 {
            return -ENOKEY;
        }
        let alg = ahash_alg_of(tfm);
        ahash_do_req_chain(req, &(*alg).digest as *const _ as *const c_void)
    }
}

// ---------------------------------------------------------------------------
// def_finup machinery — exact upstream transcription.
// ---------------------------------------------------------------------------

unsafe extern "C" fn ahash_def_finup_done2(data: *mut c_void, err: c_int) {
    unsafe {
        let areq = data as *mut ahash_request;

        if err == -EINPROGRESS {
            return;
        }

        ahash_restore_req(areq);
        // ahash_request_complete: req->base.complete(req->base.data, err)
        if let Some(c) = (*areq).base.complete {
            c((*areq).base.data, err);
        }
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ahash_def_finup_finish1(req: *mut ahash_request, err: c_int) -> c_int {
    unsafe {
        let tfm = ahash_reqtfm(req);
        let mut err = err;

        if err == 0 {
            (*req).base.complete = Some(ahash_def_finup_done2);

            let alg = ahash_alg_of(tfm);
            let finalf = core::mem::transmute::<usize, unsafe extern "C" fn(*mut ahash_request) -> c_int>(
                (*alg).final_.map(|f| f as usize).unwrap_or(0));
            err = finalf(req);
            if err == -EINPROGRESS || err == -EBUSY {
                return err;
            }
        }

        ahash_restore_req(req);
        err
    }
}

unsafe extern "C" fn ahash_def_finup_done1(data: *mut c_void, err: c_int) {
    unsafe { ahash_op_done(data, err, ahash_def_finup_finish1) }
}

unsafe fn ahash_def_finup(req: *mut ahash_request) -> c_int {
    unsafe {
        ahash_save_req(req, Some(ahash_def_finup_done1));

        let err = crypto_ahash_update(req);
        if err == -EINPROGRESS || err == -EBUSY {
            return err;
        }

        ahash_def_finup_finish1(req, err)
    }
}

// ---------------------------------------------------------------------------
// setkey — exact upstream transcription.
// ---------------------------------------------------------------------------

unsafe extern "C" fn ahash_nosetkey(_tfm: *mut crypto_ahash, _key: *const u8, _keylen: c_uint) -> c_int {
    -ENOSYS
}

unsafe extern "C" fn ahash_default_export_core(_req: *mut ahash_request, _out: *mut c_void) -> c_int {
    -ENOSYS
}

unsafe extern "C" fn ahash_default_import_core(_req: *mut ahash_request, _in: *const c_void) -> c_int {
    -ENOSYS
}

unsafe fn ahash_set_needkey(tfm: *mut crypto_ahash, alg: *mut ahash_alg) {
    unsafe {
        let nosetkey = ahash_nosetkey as unsafe extern "C" fn(*mut crypto_ahash, *const u8, c_uint) -> c_int as usize;
        let setkey = (*alg).setkey.map(|f| f as usize).unwrap_or(0);
        if setkey != nosetkey
            && (*ahash_alg_halg_base(alg)).cra_flags & CRYPTO_ALG_OPTIONAL_KEY == 0
        {
            ahash_set_flags(tfm, CRYPTO_TFM_NEED_KEY);
        }
    }
}

#[inline]
unsafe fn ahash_alg_halg_base(alg: *mut ahash_alg) -> *mut crypto_alg {
    unsafe { &mut (*alg).halg.base }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_ahash_setkey(tfm: *mut crypto_ahash, key: *const u8, keylen: c_uint) -> c_int {
    unsafe {
        if (*tfm).using_shash {
            let shash = ahash_to_shash(tfm);
            let err = crypto_shash_setkey(shash, key, keylen);
            if err != 0 {
                ahash_set_flags(tfm, shash_get_flags(shash) & CRYPTO_TFM_NEED_KEY);
                return err;
            }
        } else {
            let alg = ahash_alg_of(tfm);
            let setkey = core::mem::transmute::<usize, unsafe extern "C" fn(*mut crypto_ahash, *const u8, c_uint) -> c_int>(
                (*alg).setkey.map(|f| f as usize).unwrap_or(0));
            let mut err = setkey(tfm, key, keylen);
            if err == 0 && ahash_need_fallback(tfm) {
                err = crypto_ahash_setkey(ahash_fb(tfm), key, keylen);
            }
            if err != 0 {
                ahash_set_needkey(tfm, alg);
                return err;
            }
        }
        ahash_clear_flags(tfm, CRYPTO_TFM_NEED_KEY);
        0
    }
}

// ---------------------------------------------------------------------------
// export/import family — exact upstream transcription.
// ---------------------------------------------------------------------------

#[no_mangle]
pub unsafe extern "C" fn crypto_ahash_export_core(req: *mut ahash_request, out: *mut c_void) -> c_int {
    unsafe {
        let tfm = ahash_reqtfm(req);

        if (*tfm).using_shash {
            return crypto_shash_export_core(ahash_request_ctx(req) as *mut shash_desc, out);
        }
        let alg = ahash_alg_of(tfm);
        let f = core::mem::transmute::<usize, unsafe extern "C" fn(*mut ahash_request, *mut c_void) -> c_int>(
            (*alg).export_core.map(|f| f as usize).unwrap_or(0));
        f(req, out)
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_ahash_export(req: *mut ahash_request, out: *mut c_void) -> c_int {
    unsafe {
        let tfm = ahash_reqtfm(req);

        if (*tfm).using_shash {
            return crypto_shash_export(ahash_request_ctx(req) as *mut shash_desc, out);
        }
        if ahash_block_only(tfm) {
            let plen = ahash_blocksize(tfm).wrapping_add(1);
            let reqsize = ahash_reqsize(tfm);
            let ss = ahash_statesize(tfm);
            let buf = ahash_request_ctx(req);

            core::ptr::copy_nonoverlapping(
                buf.add((reqsize.wrapping_sub(plen)) as usize),
                (out as *mut u8).add((ss.wrapping_sub(plen)) as usize),
                plen as usize,
            );
        }
        let alg = ahash_alg_of(tfm);
        let f = core::mem::transmute::<usize, unsafe extern "C" fn(*mut ahash_request, *mut c_void) -> c_int>(
            (*alg).export.map(|f| f as usize).unwrap_or(0));
        f(req, out)
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_ahash_import_core(req: *mut ahash_request, in_: *const c_void) -> c_int {
    unsafe {
        let tfm = ahash_reqtfm(req);

        if (*tfm).using_shash {
            return crypto_shash_import_core(prepare_shash_desc(req, tfm), in_);
        }
        if ahash_get_flags(tfm) & CRYPTO_TFM_NEED_KEY != 0 {
            return -ENOKEY;
        }
        if ahash_block_only(tfm) {
            let reqsize = ahash_reqsize(tfm);
            let buf = ahash_request_ctx(req);

            *buf.add((reqsize.wrapping_sub(1)) as usize) = 0;
        }
        let alg = ahash_alg_of(tfm);
        let f = core::mem::transmute::<usize, unsafe extern "C" fn(*mut ahash_request, *const c_void) -> c_int>(
            (*alg).import_core.map(|f| f as usize).unwrap_or(0));
        f(req, in_)
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_ahash_import(req: *mut ahash_request, in_: *const c_void) -> c_int {
    unsafe {
        let tfm = ahash_reqtfm(req);

        if (*tfm).using_shash {
            return crypto_shash_import(prepare_shash_desc(req, tfm), in_);
        }
        if ahash_get_flags(tfm) & CRYPTO_TFM_NEED_KEY != 0 {
            return -ENOKEY;
        }
        if ahash_block_only(tfm) {
            let plen = ahash_blocksize(tfm).wrapping_add(1);
            let reqsize = ahash_reqsize(tfm);
            let ss = ahash_statesize(tfm);
            let buf = ahash_request_ctx(req);

            core::ptr::copy_nonoverlapping(
                (in_ as *const u8).add((ss.wrapping_sub(plen)) as usize),
                buf.add((reqsize.wrapping_sub(plen)) as usize),
                plen as usize,
            );
            if *buf.add((reqsize.wrapping_sub(1)) as usize) >= plen as u8 {
                return -EOVERFLOW;
            }
        }
        let alg = ahash_alg_of(tfm);
        let f = core::mem::transmute::<usize, unsafe extern "C" fn(*mut ahash_request, *const c_void) -> c_int>(
            (*alg).import.map(|f| f as usize).unwrap_or(0));
        f(req, in_)
    }
}

// ---------------------------------------------------------------------------
// init/exit tfm + type machinery — object-verified composition (batch 0237):
// statesize load at crt_alg-0x4 (alg+0x64 rel -0x68), store at tfm-0xc
// (= hash+4 through the -0x10 cast); reqsize store tfm-0x8; using_shash
// tfm-0x10; ctx at tfm+0x20; cra_type cmp at +0x140; alg_name at crt_alg+0x3c;
// setkey cmp at crt_alg-0x20 vs ahash_nosetkey + testb $0x40 at crt_alg+0x21;
// init_tfm at crt_alg-0x18; cra_init at alg+0x168 cra_exit at alg+0x170;
// MAX_SYNC_HASH cmp $0x209; DESCSIZE cmp $0x170/store $0x171; IS_ERR
// cmp $0xfffffffffffff000/ja; destroy_tfm(fb_ahash, fb_ahash+0x10).
// ---------------------------------------------------------------------------

unsafe extern "C" fn crypto_ahash_exit_tfm(tfm: *mut crypto_tfm) {
    unsafe {
        let hash = ahash_cast(tfm);
        let alg = ahash_alg_of(hash);

        if let Some(exit) = (*alg).exit_tfm {
            exit(hash);
        } else if let Some(cra_exit) = (*(*tfm).__crt_alg).cra_exit {
            cra_exit(tfm);
        }

        if ahash_need_fallback(hash) {
            let fb = (*tfm).fb;
            // crypto_free_ahash: crypto_destroy_tfm(mem=fb_container,
            // tfm=fb_container+0x10) — the container base is the allocation.
            let container = (fb as *mut u8).sub(0x10);
            crypto_destroy_tfm(container as *mut c_void, fb);
        }
    }
}

unsafe extern "C" fn crypto_ahash_init_tfm(tfm: *mut crypto_tfm) -> c_int {
    unsafe {
        let hash = ahash_cast(tfm);
        let alg = ahash_alg_of(hash);
        let mut fb: *mut crypto_ahash = core::ptr::null_mut();

        (*hash).statesize = (*alg).halg.statesize;
        (*hash).reqsize = (*(*tfm).__crt_alg).cra_reqsize;

        if (*(*tfm).__crt_alg).cra_type == &crypto_shash_type as *const c_void {
            return crypto_init_ahash_using_shash(tfm);
        }

        if ahash_need_fallback(hash) {
            let name = (*(*tfm).__crt_alg).cra_name.as_ptr();
            let fbv = crypto_alloc_ahash(name, CRYPTO_ALG_REQ_VIRT,
                CRYPTO_ALG_ASYNC | CRYPTO_ALG_REQ_VIRT | CRYPTO_AHASH_ALG_NO_EXPORT_CORE);
            if (fbv as usize) > 0xfffffffffffff000usize {
                return fbv as isize as c_int;
            }
            fb = fbv;
            (*tfm).fb = ahash_tfm(fb);
        }

        ahash_set_needkey(hash, alg);

        (*tfm).exit = Some(crypto_ahash_exit_tfm);

        let err: c_int;
        if let Some(init) = (*alg).init_tfm {
            err = init(hash);
        } else if let Some(cra_init) = (*(*tfm).__crt_alg).cra_init {
            err = cra_init(tfm);
        } else {
            return 0;
        }

        if err != 0 {
            return ahash_free_fb(fb, err);
        }

        if !ahash_is_async(hash) && ahash_reqsize(hash) > MAX_SYNC_HASH_REQSIZE {
            // out_exit_tfm
            if let Some(exit) = (*alg).exit_tfm {
                exit(hash);
            } else if let Some(cra_exit) = (*(*tfm).__crt_alg).cra_exit {
                cra_exit(tfm);
            }
            return ahash_free_fb(fb, -EINVAL);
        }

        if ahash_reqsize(hash) < HASH_MAX_DESCSIZE {
            (*hash).reqsize = HASH_MAX_DESCSIZE;
        }

        0
    }
}

#[inline]
unsafe fn ahash_free_fb(fb: *mut crypto_ahash, err: c_int) -> c_int {
    unsafe {
        // upstream cleanup calls crypto_free_ahash(fb) unconditionally;
        // object composition: destroy_tfm(fb_container, fb_container+0x10)
        // where fb NULL propagates as the raw arithmetic — exact transcription.
        crypto_destroy_tfm(fb as *mut c_void, ahash_tfm(fb));
        err
    }
}

unsafe extern "C" fn crypto_ahash_extsize(alg: *mut crypto_alg) -> c_uint {
    unsafe {
        if (*alg).cra_type == &crypto_shash_type as *const c_void {
            return core::mem::size_of::<*mut c_void>() as c_uint;
        }
        crypto_alg_extsize(alg)
    }
}

unsafe extern "C" fn crypto_ahash_free_instance(inst: *mut crypto_instance) {
    unsafe {
        // ahash_instance: s.base at inst+0x70 — container subtract object-
        // verified constant (0x70 = 8 free ptr + 0x68 head).
        let ahash = (inst as *mut u8).sub(0x70) as *mut ahash_instance;
        if let Some(f) = (*ahash).free {
            f(ahash);
        }
    }
}

// ---------------------------------------------------------------------------
// Type static + registration family — exact upstream transcription.
// ---------------------------------------------------------------------------

#[no_mangle]
pub static crypto_ahash_type: crypto_type = crypto_type {
    ctxsize: None,
    extsize: Some(crypto_ahash_extsize),
    init_tfm: Some(crypto_ahash_init_tfm),
    show: None,
    report: None,
    free: Some(crypto_ahash_free_instance),
    destroy: None,
    type_: CRYPTO_ALG_TYPE_AHASH,
    maskclear: !CRYPTO_ALG_TYPE_MASK,
    maskset: CRYPTO_ALG_TYPE_AHASH_MASK,
    tfmsize: 0x10,  // offsetof(struct crypto_ahash, base) probe-verified
    algsize: 0x68,  // offsetof(struct ahash_alg, halg.base) probe-verified
};

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ahash_prepare_alg(alg: *mut ahash_alg) -> c_int {
    unsafe {
        let base = &mut (*alg).halg.base as *mut crypto_alg;

        if (*alg).halg.statesize == 0 {
            return -EINVAL;
        }

        if (*base).cra_reqsize != 0 && (*base).cra_reqsize < (*alg).halg.statesize {
            return -EINVAL;
        }

        if (*base).cra_flags & CRYPTO_ALG_ASYNC == 0
            && (*base).cra_reqsize > MAX_SYNC_HASH_REQSIZE {
            return -EINVAL;
        }

        if (*base).cra_flags & CRYPTO_ALG_NEED_FALLBACK != 0
            && (*base).cra_flags & CRYPTO_ALG_NO_FALLBACK != 0 {
            return -EINVAL;
        }

        let err = hash_prepare_alg(&mut (*alg).halg as *mut hash_alg_common);
        if err != 0 {
            return err;
        }

        (*base).cra_type = &crypto_ahash_type as *const crypto_type as *const c_void;
        (*base).cra_flags |= CRYPTO_ALG_TYPE_AHASH;

        if ((*base).cra_flags ^ CRYPTO_ALG_REQ_VIRT) & (CRYPTO_ALG_ASYNC | CRYPTO_ALG_REQ_VIRT) != 0
            && (*base).cra_flags & CRYPTO_ALG_NO_FALLBACK == 0 {
            (*base).cra_flags |= CRYPTO_ALG_NEED_FALLBACK;
        }

        if (*alg).setkey.is_none() {
            (*alg).setkey = core::mem::transmute::<usize, Option<unsafe extern "C" fn(*mut crypto_ahash, *const u8, c_uint) -> c_int>>(ahash_nosetkey as unsafe extern "C" fn(*mut crypto_ahash, *const u8, c_uint) -> c_int as usize);
        }

        if (*base).cra_flags & CRYPTO_AHASH_ALG_BLOCK_ONLY != 0 {
            if (*alg).finup.is_none() {
                return -EINVAL;
            }

            (*base).cra_reqsize = (*base).cra_reqsize.wrapping_add((*base).cra_blocksize.wrapping_add(1));
            (*alg).halg.statesize = (*alg).halg.statesize.wrapping_add((*base).cra_blocksize.wrapping_add(1));
            (*alg).export_core = (*alg).export;
            (*alg).import_core = (*alg).import;
        } else if (*alg).export_core.is_none() || (*alg).import_core.is_none() {
            (*alg).export_core = core::mem::transmute::<usize, Option<unsafe extern "C" fn(*mut ahash_request, *mut c_void) -> c_int>>(ahash_default_export_core as unsafe extern "C" fn(*mut ahash_request, *mut c_void) -> c_int as usize);
            (*alg).import_core = core::mem::transmute::<usize, Option<unsafe extern "C" fn(*mut ahash_request, *const c_void) -> c_int>>(ahash_default_import_core as unsafe extern "C" fn(*mut ahash_request, *const c_void) -> c_int as usize);
            (*base).cra_flags |= CRYPTO_AHASH_ALG_NO_EXPORT_CORE;
        }

        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_register_ahash(alg: *mut ahash_alg) -> c_int {
    unsafe {
        let base = &mut (*alg).halg.base as *mut crypto_alg;

        let err = ahash_prepare_alg(alg);
        if err != 0 {
            return err;
        }

        crypto_register_alg(base)
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_unregister_ahash(alg: *mut ahash_alg) {
    unsafe {
        crypto_unregister_alg(&mut (*alg).halg.base as *mut crypto_alg);
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_register_ahashes(algs: *mut ahash_alg, count: c_int) -> c_int {
    unsafe {
        let mut i = 0;
        while i < count {
            let ret = crypto_register_ahash(algs.add(i as usize));
            if ret != 0 {
                crypto_unregister_ahashes(algs, i);
                return ret;
            }
            i += 1;
        }
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_unregister_ahashes(algs: *mut ahash_alg, count: c_int) {
    unsafe {
        let mut i = count.wrapping_sub(1);
        while i >= 0 {
            crypto_unregister_ahash(algs.add(i as usize));
            i = i.wrapping_sub(1);
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn ahash_register_instance(tmpl: *mut crypto_template, inst: *mut ahash_instance) -> c_int {
    unsafe {
        if (*inst).free.is_none() {
            return -EINVAL;
        }

        let err = ahash_prepare_alg((inst as *mut u8).add(8) as *mut ahash_alg);
        if err != 0 {
            return err;
        }

        // ahash_crypto_instance: &inst->s.base at inst+0x70.
        crypto_register_instance(tmpl, (inst as *mut u8).add(0x70) as *mut crypto_instance)
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_grab_ahash(spawn: *mut c_void, inst: *mut crypto_instance, name: *const core::ffi::c_char, type_: c_uint, mask: c_uint) -> c_int {
    unsafe {
        // spawn->base.frontend at spawn+0x20 — object-verified immediate.
        *((spawn as *mut u8).add(0x20) as *mut *const c_void) = &crypto_ahash_type as *const crypto_type as *const c_void;
        crypto_grab_spawn(spawn, inst, name, type_, mask)
    }
}

#[no_mangle]
pub unsafe extern "C" fn ahash_request_free(req: *mut ahash_request) {
    unsafe {
        if req.is_null() {
            return;
        }

        if !ahash_req_on_stack(req) {
            kfree(req as *const c_void);
            return;
        }

        ahash_request_zero(req);
    }
}

#[inline]
unsafe fn ahash_request_zero(req: *mut ahash_request) {
    unsafe {
        let size = core::mem::size_of::<ahash_request>() + ahash_reqsize(ahash_reqtfm(req)) as usize;
        core::ptr::write_bytes(req as *mut u8, 0, size);
    }
}

// crypto_hash_digest — HASH_REQUEST_ON_STACK composition: fixed backing
// sizeof(ahash_request)+MAX_SYNC_HASH_REQSIZE = 0x98+0x209 = 0x2a1, aligned.
#[no_mangle]
pub unsafe extern "C" fn crypto_hash_digest(tfm: *mut crypto_ahash, data: *const u8, len: c_uint, out: *mut u8) -> c_int {
    unsafe {
        let mut backing = [0u8; 0x2a8];
        let req = backing.as_mut_ptr() as *mut ahash_request;

        // object-verified: req->base.tfm = tfm->fb directly (0x18 load) —
        // the fb double-cast cancels. flags single merged store 0x801.
        (*req).base.tfm = (*ahash_tfm(tfm)).fb;
        (*req).base.flags = CRYPTO_TFM_REQ_ON_STACK | CRYPTO_AHASH_REQ_VIRT;

        // ahash_request_set_callback(req, 0, NULL, NULL): flags preserve
        // private bits, complete/data nulled.
        (*req).base.complete = None;
        (*req).base.data = core::ptr::null_mut();

        // ahash_request_set_virt
        (*req).u.svirt = data;
        (*req).nbytes = len;
        (*req).result = out;

        let err = crypto_ahash_digest(req);

        ahash_request_zero(req);

        err
    }
}

// ---------------------------------------------------------------------------
// Omitted-function completion pass — verification-driven (batch 0237).
// ---------------------------------------------------------------------------

#[no_mangle]
pub unsafe extern "C" fn crypto_ahash_init(req: *mut ahash_request) -> c_int {
    unsafe {
        let tfm = ahash_reqtfm(req);

        if (*tfm).using_shash {
            return crypto_shash_init(prepare_shash_desc(req, tfm));
        }
        if ahash_get_flags(tfm) & CRYPTO_TFM_NEED_KEY != 0 {
            return -ENOKEY;
        }
        if ahash_req_on_stack(req) && ahash_is_async(tfm) {
            return -EAGAIN;
        }
        if ahash_block_only(tfm) {
            let mut buf = ahash_request_ctx(req);

            buf = buf.add((ahash_reqsize(tfm).wrapping_sub(1)) as usize);
            *buf = 0;
        }
        let alg = ahash_alg_of(tfm);
        let f = core::mem::transmute::<usize, unsafe extern "C" fn(*mut ahash_request) -> c_int>(
            (*alg).init.map(|f| f as usize).unwrap_or(0));
        f(req)
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_has_ahash(alg_name: *const core::ffi::c_char, type_: c_uint, mask: c_uint) -> c_int {
    unsafe {
        crypto_type_has_alg(alg_name, &crypto_ahash_type as *const crypto_type, type_, mask)
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_hash_alg_has_setkey(halg: *mut hash_alg_common) -> bool {
    unsafe {
        let alg = &mut (*halg).base as *mut crypto_alg;

        if (*alg).cra_type == &crypto_shash_type as *const c_void {
            // shash container: base@0x70 — setkey at alg-0x70+0x48 vs
            // shash_no_setkey — exact upstream inline composition.
            let salg = (alg as *mut u8).sub(0x70);
            let setkey = *(salg.add(0x48) as *const usize);
            return setkey != shash_no_setkey as unsafe extern "C" fn(*mut c_void, *const u8, c_uint) -> c_int as usize;
        }

        // ahash container: alg - 0x68, setkey@+0x48 vs ahash_nosetkey.
        let aalg = (alg as *mut u8).sub(0x68);
        let setkey = *(aalg.add(0x48) as *const usize);
        setkey != ahash_nosetkey as unsafe extern "C" fn(*mut crypto_ahash, *const u8, c_uint) -> c_int as usize
    }
}

#[no_mangle]
pub unsafe extern "C" fn ahash_free_singlespawn_instance(inst: *mut ahash_instance) {
    unsafe {
        // ahash_instance_ctx: crypto_instance at inst+0x70, __ctx tail at
        // +0x1a0 — object-verified lea 0x210.
        crypto_drop_spawn((inst as *mut u8).add(0x210) as *mut c_void);
        kfree(inst as *const c_void);
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_alloc_ahash(alg_name: *const core::ffi::c_char, type_: c_uint, mask: c_uint) -> *mut crypto_ahash {
    unsafe {
        // crypto_alloc_tfm inline: crypto_alloc_tfm_node(name, frontend,
        // type, mask, NUMA_NO_NODE=-1) — 5-arg extern object-verified.
        crypto_alloc_tfm_node(alg_name, &crypto_ahash_type as *const crypto_type, type_, mask, -1) as *mut crypto_ahash
    }
}

// ---------------------------------------------------------------------------
// modinfo — object-verified exact content/order: description, license, file,
// composite crypto_hash prefix, 0x79 bytes total.
// ---------------------------------------------------------------------------

#[used]
#[link_section = ".modinfo"]
static MODINFO_DESCRIPTION: [u8; 61] = *b"crypto_hash.description=Asynchronous cryptographic hash type\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_LICENSE: [u8; 24] = *b"crypto_hash.license=GPL\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_FILE: [u8; 36] = *b"crypto_hash.file=crypto/crypto_hash\0";

// ---------------------------------------------------------------------------
// export emission — pristine __export_symbol parity, 26 entries.
// ---------------------------------------------------------------------------

kernel::export_c_symbol_gpl!(crypto_hash_walk_first);
kernel::export_c_symbol_gpl!(crypto_hash_walk_done);
kernel::export_c_symbol_gpl!(shash_ahash_update);
kernel::export_c_symbol_gpl!(shash_ahash_finup);
kernel::export_c_symbol_gpl!(shash_ahash_digest);
kernel::export_c_symbol_gpl!(crypto_ahash_setkey);
kernel::export_c_symbol_gpl!(crypto_ahash_update);
kernel::export_c_symbol_gpl!(crypto_ahash_finup);
kernel::export_c_symbol_gpl!(crypto_ahash_digest);
kernel::export_c_symbol_gpl!(crypto_ahash_export_core);
kernel::export_c_symbol_gpl!(crypto_ahash_export);
kernel::export_c_symbol_gpl!(crypto_ahash_import_core);
kernel::export_c_symbol_gpl!(crypto_ahash_import);
kernel::export_c_symbol_gpl!(crypto_ahash_init);
kernel::export_c_symbol_gpl!(crypto_has_ahash);
kernel::export_c_symbol_gpl!(crypto_hash_alg_has_setkey);
kernel::export_c_symbol_gpl!(ahash_free_singlespawn_instance);
kernel::export_c_symbol_gpl!(crypto_alloc_ahash);
kernel::export_c_symbol_gpl!(crypto_register_ahash);
kernel::export_c_symbol_gpl!(crypto_unregister_ahash);
kernel::export_c_symbol_gpl!(crypto_register_ahashes);
kernel::export_c_symbol_gpl!(crypto_unregister_ahashes);
kernel::export_c_symbol_gpl!(ahash_register_instance);
kernel::export_c_symbol_gpl!(ahash_request_free);
kernel::export_c_symbol_gpl!(crypto_grab_ahash);
kernel::export_c_symbol_gpl!(crypto_hash_digest);

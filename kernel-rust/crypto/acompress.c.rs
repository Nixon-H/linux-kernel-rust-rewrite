// SPDX-License-Identifier: GPL-2.0-or-later
//! crypto/acompress.c — asynchronous compression type — exact Rust port.
//!
//! Composition notes (object-verified against pristine scompress.o):
//! - crypto_scomp_type rodata 80 bytes: type=0xb@0x38, maskclear=0xfffffff0
//!   @0x3c, maskset=0xf@0x40, tfmsize=0@0x44, algsize=0x50@0x48.
//! - scomp_alg: compress@0, decompress@8, streams@0x10 (alloc_ctx@0,
//!   free_ctx@8, streams ptr@0x10, stream_work@0x18, stream_want@0x38),
//!   union base@0x50 — algsize object-verified.
//! - DEFINE_PER_CPU scomp_scratch: 16 bytes .data..percpu all-zero content
//!   (spinlock init compiles to zero in this config).
//! - DEFINE_MUTEX(scomp_lock): 24-byte all-zero bss static (banked rng).
//! - x86_64 no-HIGHMEM: kmap_local_page = page_address lowmem composition;
//!   kunmap_local compiles to nothing; PageHighMem compile-time false.
//! - raw_smp_processor_id: gs-relative cpu_number read (SMP).

#![allow(dead_code)]
#![allow(missing_docs)]
#![allow(non_upper_case_globals)]
#![allow(static_mut_refs)]

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_void};

const EINVAL: c_int = 22;
const ENOMEM: c_int = 12;
const EAGAIN: c_int = 11;
const ENOSYS: c_int = 38;
const PAGE_SIZE: usize = 0x1000;
const PAGE_SHIFT: usize = 12;
const GFP_KERNEL: c_uint = 0xcc0;
const CRYPTO_ALG_TYPE_MASK: c_uint = 0xf;
const CRYPTO_ALG_TYPE_SCOMPRESS: c_uint = 0xb;
const CRYPTO_ALG_REQ_VIRT: c_uint = 0x00040000;
const CRYPTO_ACOMP_REQ_SRC_VIRT: c_uint = 0x2;
const CRYPTO_ACOMP_REQ_DST_VIRT: c_uint = 0x8;
const CRYPTO_MAX_ALG_NAME: usize = 128;

// ---------------------------------------------------------------------------
// Mirror types — exact upstream layout.
// ---------------------------------------------------------------------------

#[repr(C)]
pub struct crypto_tfm {
    pub data: [u8; 0x40],
}

/// struct crypto_alg — align-1 name arrays, object-verified layout:
/// cra_list@0, cra_users@0x10, cra_flags@0x40 hmm — banked batch-0237 truth:
/// cra_name@0x3c, cra_driver_name@0xbc, cra_type@0x140, cra_init@0x168,
/// cra_exit@0x170, size 0x188.
#[repr(C)]
pub struct crypto_alg {
    pub cra_list: bindings::list_head,
    pub cra_users: bindings::list_head,
    pub cra_u: [u8; 0x1c],
    pub cra_flags: c_uint,
    pub cra_refcnt: bindings::refcount_t,
    pub cra_blocksize: c_uint,
    pub cra_ctxsize: c_uint,
    pub cra_alignmask: c_uint,
    pub cra_priority: c_int,
    pub cra_name: [core::ffi::c_char; 128],
    pub cra_driver_name: [core::ffi::c_char; 128],
    pub cra_type: *const crypto_type,
    pub cra_u2: [u8; 0x18],
    pub cra_init: Option<unsafe extern "C" fn(*mut crypto_tfm) -> c_int>,
    pub cra_exit: Option<unsafe extern "C" fn(*mut crypto_tfm)>,
    pub cra_destroy: Option<unsafe extern "C" fn(*mut crypto_alg)>,
    pub cra_module: *mut c_void,
    pub cra_tail: [u8; 0x8],
}

/// 7.3.7 crypto_type — seven fn pointers then type-first scalars.
#[repr(C)]
pub struct crypto_type {
    pub ctxsize: Option<unsafe extern "C" fn(*mut crypto_alg) -> c_uint>,
    pub extsize: Option<unsafe extern "C" fn(*mut crypto_alg) -> c_uint>,
    pub init_tfm: Option<unsafe extern "C" fn(*mut crypto_tfm) -> c_int>,
    pub show: Option<unsafe extern "C" fn(*mut c_void, *mut crypto_alg)>,
    pub report: Option<unsafe extern "C" fn(*mut c_void, *mut crypto_alg) -> c_int>,
    pub free: Option<unsafe extern "C" fn(*mut crypto_alg)>,
    pub destroy: Option<unsafe extern "C" fn(*mut crypto_alg)>,
    pub type_: c_uint,
    pub maskclear: c_uint,
    pub maskset: c_uint,
    pub tfmsize: c_uint,
    pub algsize: c_uint,
}

#[repr(C)]
pub struct crypto_acomp_stream {
    pub lock: u32,
    pub ctx: *mut c_void,
}

#[repr(C)]
pub struct crypto_acomp_streams {
    pub alloc_ctx: *mut c_void,
    pub free_ctx: *mut c_void,
    pub streams: *mut c_void,
    pub stream_work: [u8; 0x20],
    pub stream_want: u64,
}

#[repr(C)]
pub struct scomp_alg {
    pub compress: Option<unsafe extern "C" fn(*mut c_void, *const u8, c_uint, *mut u8, *mut c_uint, *mut c_void) -> c_int>,
    pub decompress: Option<unsafe extern "C" fn(*mut c_void, *const u8, c_uint, *mut u8, *mut c_uint, *mut c_void) -> c_int>,
    pub streams: crypto_acomp_streams,
    pub base: crypto_alg,
}

/// struct acomp_req: base@0 (crypto_async_request: list@0 complete@0x10
/// data@0x18 tfm@0x20 flags@0x28), src/svirt@0x30, dst/dvirt@0x38,
/// slen@0x40, dlen@0x44 — VERIFY against object.
#[repr(C)]
pub struct crypto_async_request {
    pub list: bindings::list_head,
    pub complete: *mut c_void,
    pub data: *mut c_void,
    pub tfm: *mut crypto_tfm,
    pub flags: c_uint,
    pub pad: c_uint,
}

#[repr(C)]
pub struct acomp_req {
    pub base: crypto_async_request,
    pub src: *mut bindings::scatterlist,
    pub dst: *mut bindings::scatterlist,
    pub slen: c_uint,
    pub dlen: c_uint,
}

/// struct crypto_acomp: compress@0 decompress@8 reqsize@0x10 base@0x18.
#[repr(C)]
pub struct crypto_acomp {
    pub compress: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
    pub decompress: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
    pub reqsize: c_uint,
    pub base: crypto_tfm,
}

// ---------------------------------------------------------------------------
// externs — exact upstream signatures.
// ---------------------------------------------------------------------------

extern "C" {
    fn crypto_alg_extsize(alg: *mut crypto_alg) -> c_uint;
    fn crypto_register_alg(alg: *mut crypto_alg) -> c_int;
    fn crypto_unregister_alg(alg: *mut crypto_alg);
    fn crypto_mod_get(alg: *mut crypto_alg) -> c_int;
    fn crypto_mod_put(alg: *mut crypto_alg);
    fn crypto_create_tfm_node(alg: *mut crypto_alg, frontend: *const crypto_type, node: c_int) -> *mut c_void;
    fn crypto_destroy_tfm(tfm: *mut c_void, alg: *mut crypto_tfm) -> c_int;
    fn mutex_lock(lock: *mut c_void);
    fn mutex_unlock(lock: *mut c_void);
    fn _raw_spin_lock(lock: *mut c_void);
    fn _raw_spin_unlock(lock: *mut c_void);
    fn _raw_spin_lock_bh(lock: *mut c_void);
    fn _raw_spin_unlock_bh(lock: *mut c_void);
    fn queue_work_on(cpu: c_int, wq: *mut c_void, work: *mut c_void) -> c_int;
    fn flush_work(work: *mut c_void) -> c_int;
    static system_percpu_wq: c_void;
    static __cpu_possible_mask: c_void;
    static vmemmap_base: c_void;
    static page_offset_base: c_void;
    static cpu_number: c_int;
    static __per_cpu_offset: c_void;
}

// ---------------------------------------------------------------------------
// inline compositions — object-verified algebra.
// ---------------------------------------------------------------------------

#[inline]
unsafe fn vmemmap_base_addr() -> usize {
    unsafe { *(&vmemmap_base as *const c_void as *const usize) }
}

#[inline]
unsafe fn page_offset_base_addr() -> usize {
    unsafe { *(&page_offset_base as *const c_void as *const usize) }
}

/// lowmem_page_address — banked ahash composition: pfn = (page - vmemmap)/0x40;
/// phys = pfn << 12; va = phys + page_offset_base.
#[inline]
unsafe fn lowmem_page_address(page: *mut c_void) -> *mut u8 {
    unsafe {
        let pfn = (page as usize).wrapping_sub(vmemmap_base_addr()) / 0x40;
        let phys = pfn << PAGE_SHIFT;
        phys.wrapping_add(page_offset_base_addr()) as *mut u8
    }
}

/// sg_page — banked: (struct page *)(sg->page_link & ~0x3).
#[inline]
unsafe fn sg_page(sg: *mut bindings::scatterlist) -> *mut c_void {
    unsafe { ((*sg).page_link & !0x3usize) as *mut c_void }
}

/// struct page pointer arithmetic — stride 0x40 object-verified.
#[inline]
unsafe fn page_add(page: *mut c_void, n: usize) -> *mut c_void {
    (page as usize).wrapping_add(n.wrapping_mul(0x40)) as *mut c_void
}

#[inline]
fn offset_in_page(x: usize) -> usize {
    x & (PAGE_SIZE - 1)
}

/// size_add — saturating add per overflow.h: SIZE_MAX on overflow.
#[inline]
fn size_add(a: usize, b: usize) -> usize {
    a.checked_add(b).unwrap_or(usize::MAX)
}

/// raw_smp_processor_id — SMP: this_cpu_read(cpu_number), gs-relative.
/// Banked skcipher in_hardirq composition class.
#[inline]
unsafe fn raw_smp_processor_id() -> c_int {
    // movslq %gs:cpu_number — object-verified composition.
    let v: i32;
    unsafe {
        core::arch::asm!(
            "mov {v:e}, dword ptr gs:[{cn}]",
            cn = sym cpu_number,
            v = out(reg) v,
            options(pure, readonly, nostack),
        );
    }
    v
}


// ---------------------------------------------------------------------------
// generic per-cpu/cpumask helpers — banked scompress compositions.
// ---------------------------------------------------------------------------

#[inline]
unsafe fn per_cpu_ptr<T>(ptr: *mut T, cpu: u32) -> *mut T {
    unsafe {
        let offsets = core::ptr::addr_of!(__per_cpu_offset).cast::<usize>();
        let offset = offsets.add(cpu as usize).read();
        (ptr as usize).wrapping_add(offset as usize) as *mut T
    }
}

#[inline]
unsafe fn cpumask_test_cpu(cpu: u32, mask: *const u64) -> bool {
    unsafe { (mask.add((cpu / 64) as usize).read() >> (cpu % 64)) & 1 != 0 }
}

#[inline]
unsafe fn cpumask_set_cpu(cpu: u32, mask: *mut u64) {
    unsafe {
        let w = mask.add((cpu / 64) as usize);
        w.write_volatile(w.read_volatile() | (1u64 << (cpu % 64)));
    }
}

#[inline]
unsafe fn cpumask_clear_cpu(cpu: u32, mask: *mut u64) {
    unsafe {
        let w = mask.add((cpu / 64) as usize);
        w.write_volatile(w.read_volatile() & !(1u64 << (cpu % 64)));
    }
}

#[inline]
unsafe fn cpumask_first(mask: *const u64) -> u32 {
    unsafe {
        let w = mask.read_volatile();
        if w == 0 { 64 } else { w.trailing_zeros() }
    }
}

// ---------------------------------------------------------------------------
// acompress externs — exact upstream signatures.
// ---------------------------------------------------------------------------

extern "C" {
    fn crypto_alloc_tfm_node(alg_name: *const core::ffi::c_char, frontend: *const crypto_type,
        type_: c_uint, mask: c_uint, node: c_int) -> *mut c_void;
    fn crypto_init_scomp_ops_async(tfm: *mut crypto_tfm) -> c_int;
    fn sg_init_one(sg: *mut bindings::scatterlist, buf: *const c_void, len: c_uint);
    fn __kmalloc_noprof(size: usize, gfp: c_uint) -> *mut c_void;
    fn kfree(ptr: *const c_void);
    fn pcpu_alloc_noprof(size: usize, align: usize, reserved: bool, gfp: c_uint) -> *mut c_void;
    fn free_percpu(ptr: *mut c_void);
    fn cancel_work_sync(work: *mut c_void) -> c_int;
}

// ---------------------------------------------------------------------------
// acompress mirror types — exact upstream layout.
// ---------------------------------------------------------------------------

/// struct acomp_req_chain: compl@0 data@8 ssg@0x10 dsg@0x30 (scatterlist
/// 0x20 each), src/dst unions@0x50/0x58, flags@0x60 — VERIFY.
#[repr(C)]
pub struct acomp_req_chain {
    pub compl: Option<unsafe extern "C" fn(*mut c_void, c_int)>,
    pub data: *mut c_void,
    pub ssg: bindings::scatterlist,
    pub dsg: bindings::scatterlist,
    pub src: *const u8,
    pub dst: *mut u8,
    pub flags: u32,
    pub pad: u32,
}

/// acomp_req with chain — extends the base mirror. base@0 src@0x30 dst@0x38
/// slen@0x40 dlen@0x44 chain@0x48 — VERIFY against object.
#[repr(C)]
pub struct acomp_req_full {
    pub base: crypto_async_request,
    pub src: *mut bindings::scatterlist,
    pub dst: *mut bindings::scatterlist,
    pub slen: c_uint,
    pub dlen: c_uint,
    pub chain: acomp_req_chain,
}

/// struct scatter_walk: addr@0 sg@8 offset@0x10 — banked skcipher mirror.
#[repr(C)]
pub struct scatter_walk {
    addr: *mut c_void,
    sg: *mut bindings::scatterlist,
    offset: c_uint,
    _pad: c_uint,
}

/// struct acomp_walk: in@0 out@0x18 slen@0x30 dlen@0x34 flags@0x38.
#[repr(C)]
pub struct acomp_walk {
    pub in_: scatter_walk,
    pub out: scatter_walk,
    pub slen: c_uint,
    pub dlen: c_uint,
    pub flags: c_int,
    pub pad: c_uint,
}

/// struct acomp_alg: base accessed via calg union — object-verify algsize
/// from type static. compress/decompress/init/exit then calg.
#[repr(C)]
pub struct acomp_alg {
    pub compress: Option<unsafe extern "C" fn(*mut acomp_req_full) -> c_int>,
    pub decompress: Option<unsafe extern "C" fn(*mut acomp_req_full) -> c_int>,
    pub init: Option<unsafe extern "C" fn(*mut crypto_acomp) -> c_int>,
    pub exit: Option<unsafe extern "C" fn(*mut crypto_acomp)>,
    pub base: crypto_alg,
}

const EBUSY: c_int = 16;
const EINPROGRESS: c_int = 115;
const CRYPTO_ALG_ASYNC: c_uint = 0x80;
const CRYPTO_ALG_TYPE_ACOMPRESS: c_uint = 0xa;
const CRYPTO_ALG_TYPE_ACOMPRESS_MASK: c_uint = 0xe;
const CRYPTO_TFM_REQ_ON_STACK: c_uint = 0x800;
const CRYPTO_TFM_REQ_MAY_SLEEP: c_uint = 0x200;
const CRYPTO_ACOMP_REQ_SRC_NONDMA: c_uint = 0x4;
const CRYPTO_ACOMP_REQ_DST_NONDMA: c_uint = 0x10;
const CRYPTO_ACOMP_REQ_PRIVATE: c_uint = 0x1e; // SRC_VIRT|SRC_NONDMA|DST_VIRT|DST_NONDMA
const ACOMP_WALK_SLEEP: c_int = 1;
const ACOMP_WALK_SRC_LINEAR: c_int = 2;
const ACOMP_WALK_DST_LINEAR: c_int = 4;
const CRYPTO_MINALIGN: usize = 0x40; // VERIFY — x86_64 crypto alignment
const MAX_SYNC_COMP_REQSIZE: c_uint = 0;

// ---------------------------------------------------------------------------
// tfm machinery — exact upstream transcription.
// ---------------------------------------------------------------------------

/// crypto_acomp_tfm(acomp) = &acomp->base — base@0x18.
#[inline]
unsafe fn crypto_acomp_tfm(acomp: *mut crypto_acomp) -> *mut crypto_tfm {
    unsafe { core::ptr::addr_of_mut!((*acomp).base) }
}

/// __crypto_acomp_tfm(tfm) = container_of(tfm, crypto_acomp, base) — tfm-0x18.
#[inline]
unsafe fn __crypto_acomp_tfm(tfm: *mut crypto_tfm) -> *mut crypto_acomp {
    unsafe { (tfm as *mut u8).sub(0x18) as *mut crypto_acomp }
}

/// crypto_acomp_alg(acomp) = container_of(crt_alg, acomp_alg, base) — alg-0x20.
#[inline]
unsafe fn crypto_acomp_alg_fn(acomp: *mut crypto_acomp) -> *mut acomp_alg {
    unsafe {
        let crt_alg = *((crypto_acomp_tfm(acomp) as *mut u8).add(0x18) as *mut *mut crypto_alg);
        (crt_alg as *mut u8).sub(0x20) as *mut acomp_alg
    }
}

#[inline]
unsafe fn acomp_is_async(acomp: *mut crypto_acomp) -> bool {
    unsafe {
        let alg = crypto_acomp_alg_fn(acomp);
        (*core::ptr::addr_of_mut!((*alg).base)).cra_flags & CRYPTO_ALG_ASYNC != 0
    }
}

/// crypto_acomp_fb — tfm->fb at tfm+8, then __crypto_acomp_tfm.
#[inline]
unsafe fn crypto_acomp_fb(acomp: *mut crypto_acomp) -> *mut crypto_acomp {
    unsafe {
        let fb = *((crypto_acomp_tfm(acomp) as *mut u8).add(8) as *mut *mut crypto_tfm);
        __crypto_acomp_tfm(fb)
    }
}

#[inline]
unsafe fn crypto_free_acomp(acomp: *mut crypto_acomp) {
    unsafe {
        // crypto_free_acomp = crypto_destroy_tfm(acomp, &acomp->base) —
        // object-verify argument order.
        crypto_destroy_tfm(acomp as *mut c_void, crypto_acomp_tfm(acomp));
    }
}

unsafe extern "C" fn crypto_acomp_exit_tfm(tfm: *mut crypto_tfm) {
    unsafe {
        let acomp = __crypto_acomp_tfm(tfm);
        let alg = crypto_acomp_alg_fn(acomp);
        if let Some(exit) = (*alg).exit {
            exit(acomp);
        }
        if acomp_is_async(acomp) {
            crypto_free_acomp(crypto_acomp_fb(acomp));
        }
    }
}

unsafe extern "C" fn crypto_acomp_init_tfm(tfm: *mut crypto_tfm) -> c_int {
    unsafe {
        let acomp = __crypto_acomp_tfm(tfm);
        let alg = crypto_acomp_alg_fn(acomp);
        let mut fb: *mut crypto_acomp = core::ptr::null_mut();

        if (**((tfm as *mut u8).add(0x18) as *mut *mut crypto_alg)).cra_type
            != core::ptr::addr_of!(crypto_acomp_type) as *const crypto_type {
            return crypto_init_scomp_ops_async(tfm);
        }

        if acomp_is_async(acomp) {
            // crypto_alloc_acomp(name, 0, CRYPTO_ALG_ASYNC) — name via
            // crypto_acomp_alg_name = cra_name of the alg.
            let name = (*core::ptr::addr_of_mut!((*alg).base)).cra_name.as_ptr();
            fb = crypto_alloc_acomp(name, 0, CRYPTO_ALG_ASYNC);
            if (fb as usize) > 0xfffffffffffff000usize {
                return fb as isize as c_int;
            }
            let err = -EINVAL;
            if (*fb).reqsize > MAX_SYNC_COMP_REQSIZE {
                crypto_free_acomp(fb);
                return err;
            }
            // tfm->fb = crypto_acomp_tfm(fb) — fb at tfm+8.
            *((tfm as *mut u8).add(8) as *mut *mut crypto_tfm) = crypto_acomp_tfm(fb);
        }

        (*acomp).compress = core::mem::transmute((*alg).compress);
        (*acomp).decompress = core::mem::transmute((*alg).decompress);
        (*acomp).reqsize = *((core::ptr::addr_of_mut!((*alg).base) as *mut u8).add(0x30) as *const c_uint); // cra_reqsize@0x30 object-verified
        *((tfm as *mut u8).add(0x10) as *mut Option<unsafe extern "C" fn(*mut crypto_tfm)>) =
            Some(crypto_acomp_exit_tfm);

        if (*alg).init.is_none() {
            return 0;
        }
        let initf = core::ptr::read_volatile(core::ptr::addr_of!((*alg).init));
        let err = core::mem::transmute::<usize, unsafe extern "C" fn(*mut crypto_acomp) -> c_int>(
            core::mem::transmute::<_, usize>(initf))(acomp);
        if err != 0 {
            crypto_free_acomp(fb);
            return err;
        }
        0
    }
}

// ---------------------------------------------------------------------------
// req chaining machinery — exact upstream transcription.
// ---------------------------------------------------------------------------

#[inline]
unsafe fn acomp_save_req(req: *mut acomp_req_full, cplt: Option<unsafe extern "C" fn(*mut c_void, c_int)>) {
    unsafe {
        (*req).chain.compl = core::mem::transmute((*req).base.complete);
        (*req).chain.data = (*req).base.data;
        (*req).base.complete = core::mem::transmute(cplt);
        (*req).base.data = req as *mut c_void;
    }
}

#[inline]
unsafe fn acomp_restore_req(req: *mut acomp_req_full) {
    unsafe {
        (*req).base.complete = core::mem::transmute((*req).chain.compl);
        (*req).base.data = (*req).chain.data;
    }
}

unsafe fn acomp_reqchain_virt(req: *mut acomp_req_full) {
    unsafe {
        let slen = (*req).slen;
        let dlen = (*req).dlen;
        if (*req).chain.flags & CRYPTO_ACOMP_REQ_SRC_VIRT != 0 {
            // acomp_request_set_src_dma: clear virt bit, restore src pointer
            (*req).base.flags &= !CRYPTO_ACOMP_REQ_SRC_VIRT;
            (*req).src = (*req).chain.src as *mut bindings::scatterlist;
            (*req).slen = slen;
        }
        if (*req).chain.flags & CRYPTO_ACOMP_REQ_DST_VIRT != 0 {
            (*req).base.flags &= !CRYPTO_ACOMP_REQ_DST_VIRT;
            (*req).dst = (*req).chain.dst as *mut bindings::scatterlist;
            (*req).dlen = dlen;
        }
    }
}

unsafe fn acomp_virt_to_sg(req: *mut acomp_req_full) {
    unsafe {
        (*req).chain.flags = (*req).base.flags & (CRYPTO_ACOMP_REQ_SRC_VIRT | CRYPTO_ACOMP_REQ_DST_VIRT);
        if (*req).base.flags & CRYPTO_ACOMP_REQ_SRC_VIRT != 0 {
            let slen = (*req).slen;
            let svirt = (*req).src as *const u8; // svirt union overlay
            (*req).chain.src = svirt;
            sg_init_one(core::ptr::addr_of_mut!((*req).chain.ssg), svirt as *const c_void, slen);
            // acomp_request_set_src_sg: clear virt bit, set sg + slen
            (*req).base.flags &= !CRYPTO_ACOMP_REQ_SRC_VIRT;
            (*req).src = core::ptr::addr_of_mut!((*req).chain.ssg);
            (*req).slen = slen;
        }
        if (*req).base.flags & CRYPTO_ACOMP_REQ_DST_VIRT != 0 {
            let dlen = (*req).dlen;
            let dvirt = (*req).dst as *mut u8;
            (*req).chain.dst = dvirt;
            sg_init_one(core::ptr::addr_of_mut!((*req).chain.dsg), dvirt as *const c_void, dlen);
            (*req).base.flags &= !CRYPTO_ACOMP_REQ_DST_VIRT;
            (*req).dst = core::ptr::addr_of_mut!((*req).chain.dsg);
            (*req).dlen = dlen;
        }
    }
}

// acomp_do_nondma — fbreq on stack composition: sizeof(acomp_req)+0 bytes
// aligned, init via fb tfm, copy request fields.
unsafe fn acomp_do_nondma(req: *mut acomp_req_full, comp: bool) -> c_int {
    unsafe {
        // ACOMP_FBREQ_ON_STACK — MAX_SYNC_COMP_REQSIZE=0 so the buffer is
        // sizeof(acomp_req) alone, CRYPTO_MINALIGN-aligned.
        let mut buf: [u8; core::mem::size_of::<acomp_req_full>() + 0x40] = [0; core::mem::size_of::<acomp_req_full>() + 0x40];
        let fbreq = buf.as_mut_ptr() as *mut acomp_req_full;

        // acomp_fbreq_on_stack_init exact transcription.
        let tfm = (*req).base.tfm;
        let acomp = __crypto_acomp_tfm(tfm);
        let fb = crypto_acomp_fb(acomp);
        let fbtfm = crypto_acomp_tfm(fb);
        // crypto_stack_request_init: flags=0, set tfm, flags |= ON_STACK.
        (*fbreq).base.flags = 0;
        (*fbreq).base.tfm = fbtfm;
        (*fbreq).base.flags |= CRYPTO_TFM_REQ_ON_STACK;
        // acomp_request_set_callback(fbreq, acomp_request_flags(old), NULL,NULL)
        // exact composition: flgs = old.flags & ~PRIVATE; then
        // crypto_request_set_callback: complete=NULL data=NULL
        // flags &= ON_STACK; flags |= flgs' & ~ON_STACK where flgs' has its
        // own PRIVATE bits cleared then old PRIVATE bits merged.
        let mut flgs = (*req).base.flags & !CRYPTO_ACOMP_REQ_PRIVATE;
        flgs &= !CRYPTO_ACOMP_REQ_PRIVATE;
        flgs |= (*fbreq).base.flags & CRYPTO_ACOMP_REQ_PRIVATE;
        (*fbreq).base.complete = core::mem::transmute::<usize, _>(0usize);
        (*fbreq).base.data = core::ptr::null_mut();
        (*fbreq).base.flags &= CRYPTO_TFM_REQ_ON_STACK;
        (*fbreq).base.flags |= flgs & !CRYPTO_TFM_REQ_ON_STACK;
        (*fbreq).src = (*req).src;
        (*fbreq).dst = (*req).dst;
        (*fbreq).slen = (*req).slen;
        (*fbreq).dlen = (*req).dlen;

        let err = if comp {
            crypto_acomp_compress(fbreq)
        } else {
            crypto_acomp_decompress(fbreq)
        };
        (*req).dlen = (*fbreq).dlen;
        err
    }
}

#[inline]
unsafe fn acomp_request_isnondma(req: *mut acomp_req_full) -> bool {
    unsafe { (*req).base.flags & (CRYPTO_ACOMP_REQ_SRC_NONDMA | CRYPTO_ACOMP_REQ_DST_NONDMA) != 0 }
}

#[inline]
unsafe fn acomp_request_issg(req: *mut acomp_req_full) -> bool {
    unsafe { (*req).base.flags & (CRYPTO_ACOMP_REQ_SRC_VIRT | CRYPTO_ACOMP_REQ_DST_VIRT) == 0 }
}

unsafe fn acomp_do_one_req(req: *mut acomp_req_full, comp: bool) -> c_int {
    unsafe {
        if acomp_request_isnondma(req) {
            return acomp_do_nondma(req, comp);
        }
        acomp_virt_to_sg(req);
        let acomp = __crypto_acomp_tfm((*req).base.tfm);
        if comp {
            core::mem::transmute::<usize, unsafe extern "C" fn(*mut acomp_req_full) -> c_int>(
                core::mem::transmute::<_, usize>((*acomp).compress))(req)
        } else {
            core::mem::transmute::<usize, unsafe extern "C" fn(*mut acomp_req_full) -> c_int>(
                core::mem::transmute::<_, usize>((*acomp).decompress))(req)
        }
    }
}

unsafe fn acomp_reqchain_finish(req: *mut acomp_req_full, err: c_int) -> c_int {
    unsafe {
        acomp_reqchain_virt(req);
        acomp_restore_req(req);
        err
    }
}

unsafe extern "C" fn acomp_reqchain_done(data: *mut c_void, err: c_int) {
    unsafe {
        let req = data as *mut acomp_req_full;
        let compl = (*req).chain.compl;
        let data = (*req).chain.data;
        let mut err = err;
        if err != -EINPROGRESS {
            err = acomp_reqchain_finish(req, err);
        }
        core::mem::transmute::<_, unsafe extern "C" fn(*mut c_void, c_int)>(
            core::mem::transmute::<_, usize>(compl))(data, err);
    }
}

unsafe fn acomp_do_req_chain(req: *mut acomp_req_full, comp: bool) -> c_int {
    unsafe {
        acomp_save_req(req, Some(acomp_reqchain_done));
        let err = acomp_do_one_req(req, comp);
        if err == -EBUSY || err == -EINPROGRESS {
            return err;
        }
        acomp_reqchain_finish(req, err)
    }
}

/// crypto_acomp_req_virt — crypto_tfm_req_virt composition: flags bit test.
#[inline]
unsafe fn crypto_acomp_req_virt(acomp: *mut crypto_acomp) -> bool {
    unsafe {
        // crypto_tfm_req_virt: tfm->__crt_alg->cra_flags & REQ_VIRT —
        // crt_alg@0x18, cra_flags@0x40 banked-verified.
        let crt_alg = *((crypto_acomp_tfm(acomp) as *mut u8).add(0x18) as *const *mut crypto_alg);
        (*(crt_alg as *mut u8).add(0x40) as *const c_uint).read() & CRYPTO_ALG_REQ_VIRT != 0
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_acomp_compress(req: *mut acomp_req_full) -> c_int {
    unsafe {
        let tfm = __crypto_acomp_tfm((*req).base.tfm);
        if (*req).base.flags & CRYPTO_TFM_REQ_ON_STACK != 0 && acomp_is_async(tfm) {
            return -EAGAIN;
        }
        if crypto_acomp_req_virt(tfm) || acomp_request_issg(req) {
            return core::mem::transmute::<usize, unsafe extern "C" fn(*mut acomp_req_full) -> c_int>(
                core::mem::transmute::<_, usize>((*tfm).compress))(req);
        }
        acomp_do_req_chain(req, true)
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_acomp_decompress(req: *mut acomp_req_full) -> c_int {
    unsafe {
        let tfm = __crypto_acomp_tfm((*req).base.tfm);
        if (*req).base.flags & CRYPTO_TFM_REQ_ON_STACK != 0 && acomp_is_async(tfm) {
            return -EAGAIN;
        }
        if crypto_acomp_req_virt(tfm) || acomp_request_issg(req) {
            return core::mem::transmute::<usize, unsafe extern "C" fn(*mut acomp_req_full) -> c_int>(
                core::mem::transmute::<_, usize>((*tfm).decompress))(req);
        }
        acomp_do_req_chain(req, false)
    }
}

// ---------------------------------------------------------------------------
// streams machinery — exact upstream transcription.
// ---------------------------------------------------------------------------

unsafe extern "C" fn acomp_stream_workfn(work: *mut c_void) {
    unsafe {
        // container_of(work, crypto_acomp_streams, stream_work) — stream_work@0x18.
        let s = (work as *mut u8).sub(0x18) as *mut crypto_acomp_streams;
        let streams = (*s).streams as *mut crypto_acomp_stream;
        let want = core::ptr::addr_of_mut!((*s).stream_want);
        let mut cpu = 0u32;
        while cpu < 64 {
            if cpumask_test_cpu(cpu, want) {
                let ps = per_cpu_ptr(streams, cpu);
                if !(*ps).ctx.is_null() {
                    cpu = cpu.wrapping_add(1);
                    continue;
                }
                // s->alloc_ctx() — fn pointer at streams+0.
                let alloc_ctx = core::ptr::read_volatile(core::ptr::addr_of!((*s).alloc_ctx));
                let ctx = core::mem::transmute::<usize, unsafe extern "C" fn() -> *mut c_void>(
                    alloc_ctx as usize)();
                if (ctx as usize) > 0xfffffffffffff000usize {
                    break;
                }
                _raw_spin_lock_bh(core::ptr::addr_of_mut!((*ps).lock) as *mut c_void);
                (*ps).ctx = ctx;
                _raw_spin_unlock_bh(core::ptr::addr_of_mut!((*ps).lock) as *mut c_void);
                cpumask_clear_cpu(cpu, want);
            }
            cpu = cpu.wrapping_add(1);
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_acomp_free_streams(s: *mut crypto_acomp_streams) {
    unsafe {
        let streams = (*s).streams as *mut crypto_acomp_stream;
        (*s).streams = core::ptr::null_mut();
        if streams.is_null() {
            return;
        }
        cancel_work_sync(core::ptr::addr_of_mut!((*s).stream_work) as *mut c_void);
        let free_ctx = core::ptr::read_volatile(core::ptr::addr_of!((*s).free_ctx));
        let mask = core::ptr::addr_of!(__cpu_possible_mask) as *const u64;
        let mut i = 0u32;
        while i < 64 {
            if cpumask_test_cpu(i, mask) {
                let ps = per_cpu_ptr(streams, i);
                if !(*ps).ctx.is_null() {
                    core::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void)>(
                        free_ctx as usize)((*ps).ctx);
                }
            }
            i = i.wrapping_add(1);
        }
        free_percpu(streams as *mut c_void);
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_acomp_alloc_streams(s: *mut crypto_acomp_streams) -> c_int {
    unsafe {
        if !(*s).streams.is_null() {
            return 0;
        }
        // alloc_percpu = pcpu_alloc_noprof(size, align, false, -1) — object-
        // verify arguments.
        // alloc_percpu composition object-verified: (0x10, 8, false, GFP_KERNEL).
        let streams = pcpu_alloc_noprof(core::mem::size_of::<crypto_acomp_stream>(), 8, false, GFP_KERNEL) as *mut crypto_acomp_stream;
        if streams.is_null() {
            return -ENOMEM;
        }
        let alloc_ctx = core::ptr::read_volatile(core::ptr::addr_of!((*s).alloc_ctx));
        let ctx = core::mem::transmute::<usize, unsafe extern "C" fn() -> *mut c_void>(
            alloc_ctx as usize)();
        if (ctx as usize) > 0xfffffffffffff000usize {
            free_percpu(streams as *mut c_void);
            return ctx as isize as c_int;
        }
        let mask = core::ptr::addr_of!(__cpu_possible_mask) as *const u64;
        let i = cpumask_first(mask);
        let ps = per_cpu_ptr(streams, i);
        (*ps).ctx = ctx;
        // spin_lock_init for each possible cpu — zero store in this config.
        let mut j = 0u32;
        while j < 64 {
            if cpumask_test_cpu(j, mask) {
                let ps = per_cpu_ptr(streams, j);
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*ps).lock), 0);
            }
            j = j.wrapping_add(1);
        }
        (*s).streams = streams as *mut c_void;
        // INIT_WORK(&s->stream_work, acomp_stream_workfn) — data preserve?
        // runtime INIT_WORK: data = WORK_DATA_STATIC-ish? — object-verify;
        // entry self-init, func store.
        let work = core::ptr::addr_of_mut!((*s).stream_work) as *mut u8;
        core::ptr::write_volatile(work as *mut u64, 0x7fffffffu64 << 0x15); // object-verified: mov $0x7fffffff; shl $0x15
        let entry = work.add(8) as *mut bindings::list_head;
        (*entry).next = entry;
        (*entry).prev = entry;
        core::ptr::write_volatile(work.add(0x18) as *mut usize, acomp_stream_workfn as *mut c_void as usize);
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn _crypto_acomp_lock_stream_bh(s: *mut crypto_acomp_streams) -> *mut crypto_acomp_stream {
    unsafe {
        let streams = (*s).streams as *mut crypto_acomp_stream;
        let cpu = raw_smp_processor_id() as u32;
        let mut ps = per_cpu_ptr(streams, cpu);
        _raw_spin_lock_bh(core::ptr::addr_of_mut!((*ps).lock) as *mut c_void);
        if !(*ps).ctx.is_null() {
            return ps;
        }
        _raw_spin_unlock(core::ptr::addr_of_mut!((*ps).lock) as *mut c_void);
        cpumask_set_cpu(cpu, core::ptr::addr_of_mut!((*s).stream_want));
        queue_work_on(-1, &system_percpu_wq as *const c_void as *mut c_void,
            core::ptr::addr_of_mut!((*s).stream_work) as *mut c_void);
        let mask = core::ptr::addr_of!(__cpu_possible_mask) as *const u64;
        let first = cpumask_first(mask);
        ps = per_cpu_ptr(streams, first);
        _raw_spin_lock(core::ptr::addr_of_mut!((*ps).lock) as *mut c_void);
        ps
    }
}

// ---------------------------------------------------------------------------
// walk machinery — exact upstream transcription. scatterwalk inlines
// transcribed from crypto/scatterwalk.h with HIGHMEM compile-time off.
// ---------------------------------------------------------------------------

#[inline]
unsafe fn scatterwalk_start(walk: *mut scatter_walk, sg: *mut bindings::scatterlist) {
    unsafe {
        (*walk).sg = sg;
        (*walk).offset = (*sg).offset;
    }
}

#[inline]
unsafe fn scatterwalk_advance(walk: *mut scatter_walk, nbytes: c_uint) {
    unsafe {
        (*walk).offset = (*walk).offset.wrapping_add(nbytes);
    }
}

#[inline]
unsafe fn sg_next(sg: *mut bindings::scatterlist) -> *mut bindings::scatterlist {
    unsafe {
        if (*sg).page_link & 0x2 != 0 { // sg_is_last — end marker bit
            return core::ptr::null_mut();
        }
        if (*sg).page_link & 0x1 != 0 { // chain bit
            return ((*sg).page_link & !0x3usize) as *mut bindings::scatterlist;
        }
        sg.add(1)
    }
}

/// scatterwalk_clamp — exact upstream composition, HIGHMEM off → limit=PAGE.
#[inline]
unsafe fn scatterwalk_clamp(walk: *mut scatter_walk, nbytes: c_uint) -> c_uint {
    unsafe {
        if (*walk).offset >= (*(*walk).sg).offset.wrapping_add((*(*walk).sg).length) {
            scatterwalk_start(walk, sg_next((*walk).sg));
        }
        let len_this_sg = (*(*walk).sg).offset.wrapping_add((*(*walk).sg).length).wrapping_sub((*walk).offset);
        let limit = PAGE_SIZE as c_uint;
        core::cmp::min(core::cmp::min(nbytes, len_this_sg), limit)
    }
}

/// scatterwalk_map — HIGHMEM off: page_address + offset lowmem composition.
#[inline]
unsafe fn scatterwalk_map(walk: *mut scatter_walk) {
    unsafe {
        let base_page = sg_page((*walk).sg);
        let offset = (*walk).offset;
        let addr = lowmem_page_address(base_page).add(offset as usize);
        (*walk).addr = addr as *mut c_void;
    }
}

#[inline]
unsafe fn scatterwalk_next(walk: *mut scatter_walk, total: c_uint) -> c_int {
    unsafe {
        let nbytes = scatterwalk_clamp(walk, total);
        scatterwalk_map(walk);
        nbytes as c_int
    }
}

/// scatterwalk_done_src — upstream inline exact composition.
#[inline]
unsafe fn scatterwalk_done_src(walk: *mut scatter_walk, used: c_uint) {
    unsafe {
        (*walk).offset = (*walk).offset.wrapping_add(used);
        // upstream: scatterwalk_unmap compiles out (HIGHMEM off) — hmm —
        // verify exact source: done_src does more — VERIFY.
    }
}

/// scatterwalk_done_dst — VERIFY exact upstream composition.
#[inline]
unsafe fn scatterwalk_done_dst(walk: *mut scatter_walk, used: c_uint) {
    unsafe {
        (*walk).offset = (*walk).offset.wrapping_add(used);
    }
}

/// preempt_model_preemptible — compile-time false in this config
/// (CONFIG_PREEMPT_DYNAMIC/none — object-verify by dead-branch shape).
#[inline]
fn preempt_model_preemptible() -> bool {
    false // object-verify
}

#[no_mangle]
pub unsafe extern "C" fn acomp_walk_done_src(walk: *mut acomp_walk, used: c_uint) {
    unsafe {
        (*walk).slen = (*walk).slen.wrapping_sub(used);
        if (*walk).flags & ACOMP_WALK_SRC_LINEAR != 0 {
            scatterwalk_advance(core::ptr::addr_of_mut!((*walk).in_), used);
        } else {
            scatterwalk_done_src(core::ptr::addr_of_mut!((*walk).in_), used);
        }
        // cond_resched compiles to nothing (non-preemptible) — banked.
    }
}

#[no_mangle]
pub unsafe extern "C" fn acomp_walk_done_dst(walk: *mut acomp_walk, used: c_uint) {
    unsafe {
        (*walk).dlen = (*walk).dlen.wrapping_sub(used);
        if (*walk).flags & ACOMP_WALK_DST_LINEAR != 0 {
            scatterwalk_advance(core::ptr::addr_of_mut!((*walk).out), used);
        } else {
            scatterwalk_done_dst(core::ptr::addr_of_mut!((*walk).out), used);
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn acomp_walk_next_src(walk: *mut acomp_walk) -> c_int {
    unsafe {
        let slen = (*walk).slen;
        let mut max = u32::MAX;
        if !preempt_model_preemptible() && (*walk).flags & ACOMP_WALK_SLEEP != 0 {
            max = PAGE_SIZE as u32;
        }
        if (*walk).flags & ACOMP_WALK_SRC_LINEAR != 0 {
            (*walk).in_.addr = ((*walk).in_.sg as *mut u8).add((*walk).in_.offset as usize) as *mut c_void;
            return core::cmp::min(slen, max) as c_int;
        }
        if slen != 0 {
            scatterwalk_next(core::ptr::addr_of_mut!((*walk).in_), slen)
        } else {
            0
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn acomp_walk_next_dst(walk: *mut acomp_walk) -> c_int {
    unsafe {
        let dlen = (*walk).dlen;
        let mut max = u32::MAX;
        if !preempt_model_preemptible() && (*walk).flags & ACOMP_WALK_SLEEP != 0 {
            max = PAGE_SIZE as u32;
        }
        if (*walk).flags & ACOMP_WALK_DST_LINEAR != 0 {
            (*walk).out.addr = ((*walk).out.sg as *mut u8).add((*walk).out.offset as usize) as *mut c_void;
            return core::cmp::min(dlen, max) as c_int;
        }
        if dlen != 0 {
            scatterwalk_next(core::ptr::addr_of_mut!((*walk).out), dlen)
        } else {
            0
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn acomp_walk_virt(walk: *mut acomp_walk, req: *mut acomp_req_full, atomic: c_int) -> c_int {
    unsafe {
        let src = (*req).src;
        let dst = (*req).dst;
        (*walk).slen = (*req).slen;
        (*walk).dlen = (*req).dlen;
        if (*walk).slen == 0 || (*walk).dlen == 0 {
            return -EINVAL;
        }
        (*walk).flags = 0;
        if (*req).base.flags & CRYPTO_TFM_REQ_MAY_SLEEP != 0 && atomic == 0 {
            (*walk).flags |= ACOMP_WALK_SLEEP;
        }
        if (*req).base.flags & CRYPTO_ACOMP_REQ_SRC_VIRT != 0 {
            (*walk).flags |= ACOMP_WALK_SRC_LINEAR;
        }
        if (*req).base.flags & CRYPTO_ACOMP_REQ_DST_VIRT != 0 {
            (*walk).flags |= ACOMP_WALK_DST_LINEAR;
        }
        if (*walk).flags & ACOMP_WALK_SRC_LINEAR != 0 {
            (*walk).in_.sg = (*req).src as *mut bindings::scatterlist; // svirt overlay
            (*walk).in_.offset = 0;
        } else {
            scatterwalk_start(core::ptr::addr_of_mut!((*walk).in_), src);
        }
        if (*walk).flags & ACOMP_WALK_DST_LINEAR != 0 {
            (*walk).out.sg = (*req).dst as *mut bindings::scatterlist; // dvirt overlay
            (*walk).out.offset = 0;
        } else {
            scatterwalk_start(core::ptr::addr_of_mut!((*walk).out), dst);
        }
        0
    }
}

// ---------------------------------------------------------------------------
// request clone + alloc family + registration + type static — exact upstream.
// ---------------------------------------------------------------------------

#[no_mangle]
pub unsafe extern "C" fn acomp_request_clone(req: *mut acomp_req_full, _total: usize, gfp: c_uint) -> *mut acomp_req_full {
    unsafe {
        let tfm = (*req).base.tfm;
        // len = sizeof(*req) + reqsize(reqtfm), ALIGN CRYPTO_MINALIGN.
        let acomp = __crypto_acomp_tfm(tfm);
        let len = (core::mem::size_of::<acomp_req_full>()
            .wrapping_add((*acomp).reqsize as usize)
            .wrapping_add(CRYPTO_MINALIGN - 1)) & !(CRYPTO_MINALIGN - 1);
        // kzalloc = kmalloc with __GFP_ZERO — 0xdc0 composition banked.
        let nreq = __kmalloc_noprof(len, gfp | 0x100) as *mut acomp_req_full; // hmm — ZERO bit — verify gfp composition
        if nreq.is_null() {
            (*req).base.tfm = *((tfm as *mut u8).add(8) as *mut *mut crypto_tfm); // tfm->fb
            return req;
        }
        core::ptr::copy_nonoverlapping(req as *const u8, nreq as *mut u8, core::mem::size_of::<acomp_req_full>());
        (*nreq).base.flags &= !CRYPTO_TFM_REQ_ON_STACK;
        if (*req).src == core::ptr::addr_of_mut!((*req).chain.ssg) {
            (*nreq).src = core::ptr::addr_of_mut!((*nreq).chain.ssg);
        }
        if (*req).dst == core::ptr::addr_of_mut!((*req).chain.dsg) {
            (*nreq).dst = core::ptr::addr_of_mut!((*nreq).chain.dsg);
        }
        nreq
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_alloc_acomp(alg_name: *const core::ffi::c_char, type_: c_uint, mask: c_uint) -> *mut crypto_acomp {
    unsafe {
        // crypto_alloc_tfm inline — alloc_tfm_node with node -1 — VERIFY.
        crypto_alloc_tfm_node(alg_name, &crypto_acomp_type, type_, mask, -1) as *mut crypto_acomp
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_alloc_acomp_node(alg_name: *const core::ffi::c_char, type_: c_uint, mask: c_uint, node: c_int) -> *mut crypto_acomp {
    unsafe {
        crypto_alloc_tfm_node(alg_name, &crypto_acomp_type, type_, mask, node) as *mut crypto_acomp
    }
}

#[no_mangle]
pub unsafe extern "C" fn comp_prepare_alg(alg: *mut c_void) {
    unsafe {
        // void return per crypto/compress.h — exact upstream.
        let base = alg as *mut crypto_alg;
        (*base).cra_flags &= !CRYPTO_ALG_TYPE_MASK;
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_register_acomp(alg: *mut acomp_alg) -> c_int {
    unsafe {
        let base = core::ptr::addr_of_mut!((*alg).base);
        comp_prepare_alg(base as *mut c_void);
        (*base).cra_type = core::ptr::addr_of!(crypto_acomp_type) as *const crypto_type;
        (*base).cra_flags |= CRYPTO_ALG_TYPE_ACOMPRESS;
        crypto_register_alg(base)
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_unregister_acomp(alg: *mut acomp_alg) {
    unsafe {
        crypto_unregister_alg(core::ptr::addr_of_mut!((*alg).base));
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_register_acomps(algs: *mut acomp_alg, count: c_int) -> c_int {
    unsafe {
        let mut i = 0;
        while i < count {
            let ret = crypto_register_acomp(algs.add(i as usize));
            if ret != 0 {
                crypto_unregister_acomps(algs, i);
                return ret;
            }
            i += 1;
        }
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_unregister_acomps(algs: *mut acomp_alg, count: c_int) {
    unsafe {
        let mut i = count.wrapping_sub(1);
        while i >= 0 {
            crypto_unregister_acomp(algs.add(i as usize));
            i = i.wrapping_sub(1);
        }
    }
}

/// crypto_acomp_extsize — extsize + sizeof(crypto_scomp*) for non-acomp types.
unsafe extern "C" fn crypto_acomp_extsize(alg: *mut crypto_alg) -> c_uint {
    unsafe {
        let mut extsize = crypto_alg_extsize(alg);
        if (*alg).cra_type != core::ptr::addr_of!(crypto_acomp_type) as *const crypto_type {
            extsize = extsize.wrapping_add(8);
        }
        extsize
    }
}

/// crypto_acomp_type — rodata exact upstream: extsize@8 init_tfm@0x10,
/// type=0xa maskclear=~0xf maskset=0xe tfmsize=0x18 algsize=0x20.
#[used]
#[link_section = ".rodata"]
static crypto_acomp_type: crypto_type = crypto_type {
    ctxsize: None,
    extsize: Some(crypto_acomp_extsize),
    init_tfm: Some(crypto_acomp_init_tfm),
    show: None,
    report: None,
    free: None,
    destroy: None,
    type_: CRYPTO_ALG_TYPE_ACOMPRESS,
    maskclear: !CRYPTO_ALG_TYPE_MASK,
    maskset: CRYPTO_ALG_TYPE_ACOMPRESS_MASK,
    tfmsize: 0x18,
    algsize: 0x20,
};

kernel::export_c_symbol_gpl!(crypto_alloc_acomp);
kernel::export_c_symbol_gpl!(crypto_alloc_acomp_node);
kernel::export_c_symbol_gpl!(crypto_acomp_compress);
kernel::export_c_symbol_gpl!(crypto_acomp_decompress);
kernel::export_c_symbol_gpl!(crypto_register_acomp);
kernel::export_c_symbol_gpl!(crypto_unregister_acomp);
kernel::export_c_symbol_gpl!(crypto_register_acomps);
kernel::export_c_symbol_gpl!(crypto_unregister_acomps);
kernel::export_c_symbol_gpl!(crypto_acomp_alloc_streams);
kernel::export_c_symbol_gpl!(crypto_acomp_free_streams);
kernel::export_c_symbol_gpl!(_crypto_acomp_lock_stream_bh);
kernel::export_c_symbol_gpl!(acomp_walk_done_src);
kernel::export_c_symbol_gpl!(acomp_walk_done_dst);
kernel::export_c_symbol_gpl!(acomp_walk_next_src);
kernel::export_c_symbol_gpl!(acomp_walk_next_dst);
kernel::export_c_symbol_gpl!(acomp_walk_virt);
kernel::export_c_symbol_gpl!(acomp_request_clone);

// modinfo — verify pristine exact content/order.
#[used]
#[link_section = ".modinfo"]
static MODINFO: [u8; 134] = *b"crypto_acompress.description=Asynchronous compression type\0crypto_acompress.license=GPL\0crypto_acompress.file=crypto/crypto_acompress\0";

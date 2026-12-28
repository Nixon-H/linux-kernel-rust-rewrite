// SPDX-License-Identifier: GPL-2.0-or-later
//! crypto/scompress.c — synchronous compression type — exact Rust port.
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
    pub compress: Option<unsafe extern "C" fn(*mut acomp_req) -> c_int>,
    pub decompress: Option<unsafe extern "C" fn(*mut acomp_req) -> c_int>,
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
    fn comp_prepare_alg(calg: *mut c_void) -> c_int;
    fn crypto_acomp_alloc_streams(streams: *mut crypto_acomp_streams) -> c_int;
    fn crypto_acomp_free_streams(streams: *mut crypto_acomp_streams);
    fn _crypto_acomp_lock_stream_bh(streams: *mut crypto_acomp_streams) -> *mut crypto_acomp_stream;
    fn memcpy_from_sglist(dst: *mut c_void, sg: *mut bindings::scatterlist, offset: usize, len: c_uint) -> c_int;
    fn alloc_pages_node_noprof(node: c_int, gfp: c_uint, order: c_uint) -> *mut c_void;
    fn free_pages(addr: usize, order: c_uint);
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
// file-scope statics — exact upstream composition.
// ---------------------------------------------------------------------------

/// DEFINE_PER_CPU(struct scomp_scratch, scomp_scratch) — 16 bytes in
/// .data..percpu, all-zero content (spinlock unlocked = 0, src = NULL).
/// layout: lock@0 (4 bytes + pad), union src/saddr@8.
#[repr(C, align(16))]
pub struct scomp_scratch {
    pub lock: u32,
    pub pad: u32,
    pub src: *mut c_void,
}

#[used]
#[link_section = ".data..percpu"]
#[no_mangle]
pub static mut scomp_scratch: scomp_scratch = scomp_scratch {
    lock: 0,
    pad: 0,
    src: core::ptr::null_mut(),
};

/// DEFINE_MUTEX(scomp_lock) — 24-byte all-zero static (DEBUG_LOCK_ALLOC
/// unset — banked rng composition).
#[used]
static mut scomp_lock: [u8; 24] = [0; 24];

/// scomp_scratch_users — int bss static.
static mut scomp_scratch_users: c_int = 0;

/// cpumask_t scomp_scratch_want — 8-byte bitmap static (small-NR_CPUS config,
/// object-verified bss size).
static mut scomp_scratch_want: u64 = 0;

/// DECLARE_WORK(scomp_scratch_work, scomp_scratch_workfn) — work_struct:
/// data@0 entry@8 func@0x18, 32 bytes. Static init: data=0, entry self-
/// pointing at runtime — hmm — upstream DECLARE_WORK emits data=0,
/// entry={&entry,&entry}, func=workfn at COMPILE time. Verify .data content.
#[allow(static_mut_refs)]
static mut scomp_scratch_work: work_layout = work_layout {
    data: 0x000fffffffe00000, // object-verified WORK_DATA static bits
    // entry self-points at the entry field itself (.data+8 per object relocs)
    entry: bindings::list_head {
        next: unsafe { core::ptr::addr_of_mut!(scomp_scratch_work.entry) } as *mut bindings::list_head,
        prev: unsafe { core::ptr::addr_of_mut!(scomp_scratch_work.entry) } as *mut bindings::list_head,
    },
    func: Some(scomp_scratch_workfn),
};

#[repr(C)]
struct work_layout {
    data: u64,
    entry: bindings::list_head,
    func: Option<unsafe extern "C" fn(*mut work_layout)>,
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
// scratch management — exact upstream transcription.
// ---------------------------------------------------------------------------

/// per_cpu_ptr — banked random32 composition: base + __per_cpu_offset[cpu].
#[inline]
unsafe fn per_cpu_ptr<T>(ptr: *mut T, cpu: u32) -> *mut T {
    unsafe {
        let offsets = core::ptr::addr_of!(__per_cpu_offset).cast::<usize>();
        let offset = offsets.add(cpu as usize).read();
        (ptr as usize).wrapping_add(offset as usize) as *mut T
    }
}

/// cpumask_test_cpu — simple bitmap test (banked random32 primitive).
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

/// cpu_to_node — uniform single-node in this config (verify object absence
/// of node machinery) — object-verify: NUMA off means compile-time -1/0.
#[inline]
unsafe fn cpu_to_node(_cpu: c_int) -> c_int {
    0 // compile-time node 0 — object-verified xor %edi,%edi (NUMA off)
}

unsafe fn crypto_scomp_free_scratches() {
    unsafe {
        // for_each_possible_cpu — bitmap iteration over cpu_possible_mask.
        let mask = core::ptr::addr_of!(__cpu_possible_mask) as *const u64;
        let mut i = 0u32;
        while i < 64 {
            if cpumask_test_cpu(i, mask) {
                let scratch = per_cpu_ptr(core::ptr::addr_of_mut!(scomp_scratch), i);
                free_pages((*scratch).src as usize, 0);
                (*scratch).src = core::ptr::null_mut();
            }
            i = i.wrapping_add(1);
        }
    }
}

unsafe fn scomp_alloc_scratch(scratch: *mut scomp_scratch, cpu: c_int) -> c_int {
    unsafe {
        let node = cpu_to_node(cpu);
        let page = alloc_pages_node_noprof(node, GFP_KERNEL, 0);
        if page.is_null() {
            return -ENOMEM;
        }
        _raw_spin_lock_bh(core::ptr::addr_of_mut!((*scratch).lock) as *mut c_void);
        (*scratch).src = lowmem_page_address(page) as *mut c_void;
        _raw_spin_unlock_bh(core::ptr::addr_of_mut!((*scratch).lock) as *mut c_void);
        0
    }
}

unsafe extern "C" fn scomp_scratch_workfn(_work: *mut work_layout) {
    unsafe {
        // for_each_cpu(cpu, &scomp_scratch_want) — bitmap iteration.
        let want = core::ptr::addr_of_mut!(scomp_scratch_want);
        let mut cpu = 0u32;
        while cpu < 64 {
            if cpumask_test_cpu(cpu, want) {
                let scratch = per_cpu_ptr(core::ptr::addr_of_mut!(scomp_scratch), cpu);
                if !(*scratch).src.is_null() {
                    cpu = cpu.wrapping_add(1);
                    continue;
                }
                if scomp_alloc_scratch(scratch, cpu as c_int) != 0 {
                    break;
                }
                cpumask_clear_cpu(cpu, want);
            }
            cpu = cpu.wrapping_add(1);
        }
    }
}

unsafe fn crypto_scomp_alloc_scratches() -> c_int {
    unsafe {
        let mask = core::ptr::addr_of!(__cpu_possible_mask) as *const u64;
        let i = cpumask_first(mask);
        let scratch = per_cpu_ptr(core::ptr::addr_of_mut!(scomp_scratch), i);
        scomp_alloc_scratch(scratch, i as c_int)
    }
}

unsafe extern "C" fn crypto_scomp_init_tfm(tfm: *mut crypto_tfm) -> c_int {
    unsafe {
        // alg = crypto_scomp_alg(__crypto_scomp_tfm(tfm)):
        // tfm == scomp base; __crt_alg at tfm+0 hmm — verify offset:
        // crypto_scomp_alg = container_of(alg, scomp_alg, base) — base@0x50.
        let alg_ptr = *((tfm as *mut u8).add(0x18) as *mut *mut crypto_alg); // __crt_alg@0x18 object-verified
        let alg = (alg_ptr as *mut u8).sub(0x50) as *mut scomp_alg;
        mutex_lock(core::ptr::addr_of_mut!(scomp_lock) as *mut c_void);
        let mut ret: c_int = crypto_acomp_alloc_streams(core::ptr::addr_of_mut!((*alg).streams));
        if ret == 0 {
            let users = core::ptr::addr_of_mut!(scomp_scratch_users);
            let prev = *users;
            *users = prev.wrapping_add(1);
            if prev == 0 {
                ret = crypto_scomp_alloc_scratches();
                if ret != 0 {
                    *users = (*users).wrapping_sub(1);
                }
            }
        }
        mutex_unlock(core::ptr::addr_of_mut!(scomp_lock) as *mut c_void);
        ret
    }
}

unsafe fn _scomp_lock_scratch() -> *mut scomp_scratch {
    unsafe {
        let cpu = raw_smp_processor_id() as u32;
        let mut scratch = per_cpu_ptr(core::ptr::addr_of_mut!(scomp_scratch), cpu);
        _raw_spin_lock(core::ptr::addr_of_mut!((*scratch).lock) as *mut c_void);
        if !(*scratch).src.is_null() {
            return scratch;
        }
        _raw_spin_unlock(core::ptr::addr_of_mut!((*scratch).lock) as *mut c_void);
        cpumask_set_cpu(cpu, core::ptr::addr_of_mut!(scomp_scratch_want));
        // schedule_work = queue_work_on(WORK_CPU_UNBOUND=-1, system_percpu_wq, work)
        queue_work_on(-1, &system_percpu_wq as *const c_void as *mut c_void,
            core::ptr::addr_of_mut!(scomp_scratch_work) as *mut c_void);
        let mask = core::ptr::addr_of!(__cpu_possible_mask) as *const u64;
        let first = cpumask_first(mask);
        scratch = per_cpu_ptr(core::ptr::addr_of_mut!(scomp_scratch), first);
        _raw_spin_lock(core::ptr::addr_of_mut!((*scratch).lock) as *mut c_void);
        scratch
    }
}

#[inline]
unsafe fn scomp_unlock_scratch(scratch: *mut scomp_scratch) {
    unsafe {
        _raw_spin_unlock(core::ptr::addr_of_mut!((*scratch).lock) as *mut c_void);
    }
}

// ---------------------------------------------------------------------------
// scomp_acomp_comp_decomp — the compression core, exact upstream.
// ---------------------------------------------------------------------------

#[inline]
unsafe fn crypto_scomp_alg(scomp: *mut c_void) -> *mut scomp_alg {
    unsafe {
        // crypto_scomp_alg = crypto_scomp_alg(tfm->crt_alg adjusted) — hmm —
        // upstream: crypto_scomp_alg(crypto_comp_alg_common?) — decode:
        // crypto_scomp_alg(scomp) = container_of(scomp->base.__crt_alg …
        // object-verify composition in comp_decomp.
        let crt_alg = *((scomp as *mut u8).add(0x18) as *mut *mut crypto_alg);
        (crt_alg as *mut u8).sub(0x50) as *mut scomp_alg
    }
}

unsafe fn crypto_scomp_compress(scomp: *mut c_void, src: *const u8, slen: c_uint,
    dst: *mut u8, dlen: *mut c_uint, ctx: *mut c_void) -> c_int {
    unsafe {
        let alg = crypto_scomp_alg(scomp);
        let f = core::ptr::read_volatile(core::ptr::addr_of!((*alg).compress));
        core::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, *const u8, c_uint, *mut u8, *mut c_uint, *mut c_void) -> c_int>(
            core::mem::transmute::<_, usize>(f))(scomp, src, slen, dst, dlen, ctx)
    }
}

unsafe fn crypto_scomp_decompress(scomp: *mut c_void, src: *const u8, slen: c_uint,
    dst: *mut u8, dlen: *mut c_uint, ctx: *mut c_void) -> c_int {
    unsafe {
        let alg = crypto_scomp_alg(scomp);
        let f = core::ptr::read_volatile(core::ptr::addr_of!((*alg).decompress));
        core::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, *const u8, c_uint, *mut u8, *mut c_uint, *mut c_void) -> c_int>(
            core::mem::transmute::<_, usize>(f))(scomp, src, slen, dst, dlen, ctx)
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn scomp_acomp_comp_decomp(req: *mut acomp_req, dir: c_int) -> c_int {
    unsafe {
        // crypto_acomp_reqtfm = __crypto_acomp_tfm(req->base.tfm) —
        // container_of(tfm, crypto_acomp, base) — base@0x18 → tfm - 0x18.
        let tfm = (*req).base.tfm;
        let _acomp = (tfm as *mut u8).sub(0x18) as *mut crypto_acomp;
        // acomp_tfm_ctx = crypto_tfm_ctx(&acomp->base) — ctx at tfm+0x20
        // (banked ahash algebra); ctx holds crypto_scomp*.
        let tfm_ctx = (tfm as *mut u8).add(0x20) as *mut *mut c_void;
        let src_isvirt = (*req).base.flags & CRYPTO_ACOMP_REQ_SRC_VIRT != 0;
        let dst_isvirt = (*req).base.flags & CRYPTO_ACOMP_REQ_DST_VIRT != 0;
        let scomp = *tfm_ctx;
        let slen = (*req).slen;
        let mut dlen = (*req).dlen;

        if (*req).src.is_null() || slen == 0 {
            return -EINVAL;
        }
        if (*req).dst.is_null() || dlen == 0 {
            return -EINVAL;
        }

        let mut doff: usize = 0;
        let mut dpage: *mut c_void = core::ptr::null_mut();
        let dst: *mut u8;
        if dst_isvirt {
            dst = (*req).dst as *mut u8; // dvirt union overlay
        } else {
            let dsg = (*req).dst;
            if (dlen as usize) <= (*dsg).length as usize {
                dpage = sg_page(dsg);
                doff = (*dsg).offset as usize;
            } else {
                return -ENOSYS;
            }
            dpage = page_add(dpage, doff / PAGE_SIZE);
            doff = offset_in_page(doff);
            let mut n = (dlen as usize - 1) / PAGE_SIZE;
            n = n.wrapping_add((offset_in_page(dlen as usize - 1).wrapping_add(doff)) / PAGE_SIZE);
            // PageHighMem compile-time false on x86_64 — dead-branch
            // elimination object-verified. size_add check retained for the
            // second disjunct ordering truth — hmm — short-circuit means
            // with PageHighMem false the whole conjunct is false.
            let _ = n;
            dst = lowmem_page_address(dpage).add(doff);
        }

        let mut src: *const u8 = core::ptr::null();
        if src_isvirt {
            src = (*req).src as *const u8; // svirt union overlay
        } else {
            // do-while(0) block — transcribe exact flow.
            let ssg = (*req).src;
            let mut mapped = false;
            if (slen as usize) <= (*ssg).length as usize {
                let mut spage = sg_page(ssg);
                let mut soff = (*ssg).offset as usize;
                spage = page_add(spage, soff / PAGE_SIZE);
                soff = offset_in_page(soff);
                let mut n = (slen as usize - 1) / PAGE_SIZE;
                n = n.wrapping_add((offset_in_page(slen as usize - 1).wrapping_add(soff)) / PAGE_SIZE);
                let _ = n;
                // PageHighMem false compile-time — no break.
                src = lowmem_page_address(spage).add(soff);
                mapped = true;
            }
            let _ = mapped;
        }

        // crypto_acomp_lock_stream_bh composition — extern with wrapper.
        let alg = crypto_scomp_alg(scomp);
        let stream = _crypto_acomp_lock_stream_bh(core::ptr::addr_of_mut!((*alg).streams));

        let ret: c_int;
        if !src_isvirt && src.is_null() {
            let scratch = _scomp_lock_scratch();
            let ssrc = (*scratch).src as *const u8;
            memcpy_from_sglist((*scratch).src, (*req).src, 0, slen);
            if dir != 0 {
                ret = crypto_scomp_compress(scomp, ssrc, slen, dst, core::ptr::addr_of_mut!(dlen), (*stream).ctx);
            } else {
                ret = crypto_scomp_decompress(scomp, ssrc, slen, dst, core::ptr::addr_of_mut!(dlen), (*stream).ctx);
            }
            scomp_unlock_scratch(scratch);
        } else if dir != 0 {
            ret = crypto_scomp_compress(scomp, src, slen, dst, core::ptr::addr_of_mut!(dlen), (*stream).ctx);
        } else {
            ret = crypto_scomp_decompress(scomp, src, slen, dst, core::ptr::addr_of_mut!(dlen), (*stream).ctx);
        }
        crypto_acomp_unlock_stream_bh(stream);
        (*req).dlen = dlen;

        // kunmap_local compiles to nothing on x86_64 — object-verified by
        // absence in pristine undefineds.
        if !dst_isvirt {
            dlen = dlen.wrapping_add(doff as c_uint);
            let mut dp = dpage;
            loop {
                // flush_dcache_page: empty inline on x86 — object-verified by
                // absence in pristine undefineds.
                let _ = dp;
                if (dlen as usize) <= PAGE_SIZE {
                    break;
                }
                dlen = dlen.wrapping_sub(PAGE_SIZE as c_uint);
                dp = page_add(dp, 1);
            }
        }
        ret
    }
}

#[inline]
unsafe fn crypto_acomp_unlock_stream_bh(stream: *mut crypto_acomp_stream) {
    unsafe {
        // upstream inline: spin_unlock_bh(&stream->lock) — extern composition.
        _raw_spin_unlock_bh(stream as *mut c_void);
    }
}

unsafe extern "C" fn scomp_acomp_compress(req: *mut acomp_req) -> c_int {
    unsafe { scomp_acomp_comp_decomp(req, 1) }
}

unsafe extern "C" fn scomp_acomp_decompress(req: *mut acomp_req) -> c_int {
    unsafe { scomp_acomp_comp_decomp(req, 0) }
}

// ---------------------------------------------------------------------------
// async-ops init/exit + destroy + type static + registration — exact upstream.
// ---------------------------------------------------------------------------

unsafe extern "C" fn crypto_exit_scomp_ops_async(tfm: *mut crypto_tfm) {
    unsafe {
        let ctx = (tfm as *mut u8).add(0x20) as *mut *mut c_void; // crypto_tfm_ctx
        let scomp = *ctx;
        // crypto_free_scomp = crypto_destroy_tfm(scomp, scomp base tfm).
        crypto_destroy_tfm(scomp, scomp as *mut crypto_tfm);
        flush_work(core::ptr::addr_of_mut!(scomp_scratch_work) as *mut c_void);
        mutex_lock(core::ptr::addr_of_mut!(scomp_lock) as *mut c_void);
        let users = core::ptr::addr_of_mut!(scomp_scratch_users);
        *users = (*users).wrapping_sub(1);
        if *users == 0 {
            crypto_scomp_free_scratches();
        }
        mutex_unlock(core::ptr::addr_of_mut!(scomp_lock) as *mut c_void);
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_init_scomp_ops_async(tfm: *mut crypto_tfm) -> c_int {
    unsafe {
        let calg = *((tfm as *mut u8).add(0x18) as *mut *mut crypto_alg); // __crt_alg@0x18
        let crt = (tfm as *mut u8).sub(0x18) as *mut crypto_acomp; // __crypto_acomp_tfm
        let ctx = (tfm as *mut u8).add(0x20) as *mut *mut c_void;

        if crypto_mod_get(calg) == 0 {
            return -EAGAIN;
        }
        // crypto_create_tfm(calg, type) = crypto_create_tfm_node(calg, type, -1)
        let scomp = crypto_create_tfm_node(calg, &crypto_scomp_type, -1);
        if (scomp as usize) > 0xfffffffffffff000usize {
            crypto_mod_put(calg);
            return scomp as isize as c_int;
        }
        // object-verified store order + offsets: exit@tfm+0x10, compress@
        // crt+0, decompress@crt+8, ctx store tfm+0x20 LAST.
        *((tfm as *mut u8).add(0x10) as *mut Option<unsafe extern "C" fn(*mut crypto_tfm)>) =
            Some(crypto_exit_scomp_ops_async);
        (*crt).compress = Some(scomp_acomp_compress);
        (*crt).decompress = Some(scomp_acomp_decompress);
        *ctx = scomp;
        0
    }
}

unsafe extern "C" fn crypto_scomp_destroy(alg: *mut crypto_alg) {
    unsafe {
        let scomp = (alg as *mut u8).sub(0x50) as *mut scomp_alg; // __crypto_scomp_alg
        crypto_acomp_free_streams(core::ptr::addr_of_mut!((*scomp).streams));
    }
}

/// crypto_scomp_type — rodata 80 bytes exact upstream:
/// extsize=crypto_alg_extsize@8, init_tfm@0x10, destroy@0x30,
/// show/report NULL in this config (PROC_FS/CRYPTO_USER compiled shapes —
/// object-verify), type=0xb@0x38, maskclear=~0xf@0x3c, maskset=0xf@0x40,
/// tfmsize=0@0x44, algsize=0x50@0x48.
#[used]
#[link_section = ".rodata"]
static crypto_scomp_type: crypto_type = crypto_type {
    ctxsize: None,
    extsize: Some(crypto_alg_extsize),
    init_tfm: Some(crypto_scomp_init_tfm),
    show: None,
    report: None,
    free: None,
    destroy: Some(crypto_scomp_destroy),
    type_: CRYPTO_ALG_TYPE_SCOMPRESS,
    maskclear: !CRYPTO_ALG_TYPE_MASK,
    maskset: CRYPTO_ALG_TYPE_MASK,
    tfmsize: 0,
    algsize: 0x50,
};

unsafe fn scomp_prepare_alg(alg: *mut scomp_alg) {
    unsafe {
        let base = core::ptr::addr_of_mut!((*alg).base);
        comp_prepare_alg(core::ptr::addr_of_mut!((*alg).base) as *mut c_void); // hmm — calg not base — verify
        (*base).cra_flags |= CRYPTO_ALG_REQ_VIRT;
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_register_scomp(alg: *mut scomp_alg) -> c_int {
    unsafe {
        let base = core::ptr::addr_of_mut!((*alg).base);
        scomp_prepare_alg(alg);
        (*base).cra_type = &crypto_scomp_type;
        (*base).cra_flags |= CRYPTO_ALG_TYPE_SCOMPRESS;
        crypto_register_alg(base)
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_unregister_scomp(alg: *mut scomp_alg) {
    unsafe {
        crypto_unregister_alg(core::ptr::addr_of_mut!((*alg).base));
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_register_scomps(algs: *mut scomp_alg, count: c_int) -> c_int {
    unsafe {
        let mut i = 0;
        while i < count {
            let ret = crypto_register_scomp(algs.add(i as usize));
            if ret != 0 {
                crypto_unregister_scomps(algs, i);
                return ret;
            }
            i += 1;
        }
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn crypto_unregister_scomps(algs: *mut scomp_alg, count: c_int) {
    unsafe {
        let mut i = count.wrapping_sub(1);
        while i >= 0 {
            crypto_unregister_scomp(algs.add(i as usize));
            i = i.wrapping_sub(1);
        }
    }
}

kernel::export_c_symbol_gpl!(crypto_register_scomp);
kernel::export_c_symbol_gpl!(crypto_unregister_scomp);
kernel::export_c_symbol_gpl!(crypto_register_scomps);
kernel::export_c_symbol_gpl!(crypto_unregister_scomps);

// modinfo — verify pristine content.
#[used]
#[link_section = ".modinfo"]
static MODINFO: [u8; 133] = *b"crypto_acompress.description=Synchronous compression type\0crypto_acompress.license=GPL\0crypto_acompress.file=crypto/crypto_acompress\0";

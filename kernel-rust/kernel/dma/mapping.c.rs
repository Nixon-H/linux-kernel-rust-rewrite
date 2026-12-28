// SPDX-License-Identifier: GPL-2.0
#![allow(improper_ctypes)]
//! kernel/dma/mapping.c — exact Rust transcription.
//!
//! arch-independent dma-mapping routines.
//! Copyright (c) 2006 SUSE Linux Products GmbH
//! Copyright (c) 2006 Tejun Heo <teheo@suse.de> (upstream attribution preserved)
//!
//! Config-verified compositions in this build (decoded against pristine
//! mapping.o, GCC 14.2.0, -Os):
//! - CONFIG_ARCH_HAS_DMA_OPS unset: get_dma_ops() is the NULL constant.
//!   dma_go_direct()/dma_alloc_direct()/dma_map_direct() fold to the constant
//!   true (use_dma_iommu() is false, ops is NULL, so `likely(!ops)` wins) —
//!   every dispatch reaches the dma_direct_* implementation, and every
//!   ops->method branch is dead.
//! - CONFIG_IOMMU_DMA unset (no CONFIG_IOMMU_SUPPORT): use_dma_iommu() is the
//!   constant false — every iommu_dma_* branch compiles out whole.
//! - CONFIG_DMA_OPS_BYPASS irrelevant: ops is NULL so the bypass clause is
//!   unreachable anyway.
//! - CONFIG_TRACEPOINTS/CONFIG_TRACING off: CREATE_TRACE_POINTS produces no
//!   tracepoint machinery at all; every trace_dma_*() call compiles out whole.
//! - CONFIG_DMA_API_DEBUG unset: every debug_dma_*() call compiles out whole.
//! - CONFIG_KMSAN unset: kmsan_handle_dma*() compile out whole.
//! - CONFIG_ARCH_HAS_SYNC_DMA_FOR_* unset on x86: dev_is_dma_coherent() is
//!   the constant true; the dma_default_coherent variable is not emitted.
//! - CONFIG_DMA_DECLARE_COHERENT unset: dma_alloc_from_dev_coherent() and
//!   dma_release_from_dev_coherent() are the constant 0 macros.
//! - CONFIG_DMA_GLOBAL_POOL unset: dma_mmap_from_global_coherent() is 0.
//! - CONFIG_ARCH_HAS_DMA_SET_MASK unset: arch_dma_set_mask() is empty.
//! - CONFIG_ARCH_HAS_DMA_MAP_DIRECT unset: arch_dma_*_direct() are false.
//! - CONFIG_BUG unset: BUG_ON(dir-validity) is the trap composition on the
//!   impossible path; WARN_ON/WARN_ON_ONCE evaluate the condition and emit
//!   nothing — standalone uses evaporate entirely, conditional uses keep a
//!   plain branch.
//! - CONFIG_ARCH_HAS_FORCE_DMA_UNENCRYPTED unset: force_dma_unencrypted() is
//!   the constant false; CONFIG_AMD_MEM_ENCRYPT unset: pgprot_decrypted()/
//!   pgprot_encrypted() are identities — dma_pgprot() is the identity.
//! - CONFIG_DMA_NEED_SYNC=y: the __dma_sync_*/__dma_need_sync/dma_need_unmap
//!   family is active; dma_skip_sync is bit 3 of the flags word at dev+0x1c8.
//!
//! Object-verified layouts (decoded from pristine mapping.o):
//! - struct device: dma_mask@0x120, coherent_dma_mask@0x128,
//!   bus_dma_limit@0x130, dma_range_map@0x138, dma_io_tlb_mem@0x158,
//!   flags bitmap@0x1c8 (DEV_FLAG_DMA_SKIP_SYNC = bit 3).
//! - struct dma_devres: size@0, vaddr@8, dma_handle@0x10, attrs@0x18, size 0x20.
//! - struct sg_table: sgl@0, nents@8, orig_nents@0xc, size 0x10.
//! - struct scatterlist: page_link@0, offset@8, length@0xc, dma_address@0x10,
//!   dma_length@0x18, sizeof 0x20.
//! - struct vm_area_struct: vm_start@0, vm_end@8, vm_page_prot@0x18,
//!   vm_pgoff@0x50.
//! - struct io_tlb_mem: defpool.start@0, defpool.end@8.
//! - struct page is 64 bytes: page_to_phys = (page - vmemmap_base) >> 6 << 12.
//! - kmalloc composition for kmalloc_obj(*sgt, gfp): cache row stride 0x70
//!   (14 kmem_buckets pointers per type), type = (gfp >> 4) & 1, index 4
//!   (+0x20) for size 16, __kmalloc_cache_noprof(cache, gfp, 0x10).

use kernel::ffi::{c_int, c_uint, c_void};

#[allow(unused_imports)]
use kernel::bindings;

unsafe extern "C" {
    fn dma_direct_alloc(
        dev: *mut c_void,
        size: usize,
        dma_handle: *mut u64,
        gfp: u32,
        attrs: u64,
    ) -> *mut c_void;
    fn dma_direct_free(
        dev: *mut c_void,
        size: usize,
        cpu_addr: *mut c_void,
        dma_addr: u64,
        attrs: u64,
    );
    fn dma_direct_alloc_pages(
        dev: *mut c_void,
        size: usize,
        dma_handle: *mut u64,
        dir: c_int,
        gfp: u32,
    ) -> *mut c_void;
    fn dma_direct_free_pages(
        dev: *mut c_void,
        size: usize,
        page: *mut c_void,
        dma_addr: u64,
        dir: c_int,
    );
    fn dma_direct_get_sgtable(
        dev: *mut c_void,
        sgt: *mut c_void,
        cpu_addr: *mut c_void,
        dma_addr: u64,
        size: usize,
        attrs: u64,
    ) -> c_int;
    fn dma_direct_can_mmap(dev: *mut c_void) -> bool;
    fn dma_direct_mmap(
        dev: *mut c_void,
        vma: *mut c_void,
        cpu_addr: *mut c_void,
        dma_addr: u64,
        size: usize,
        attrs: u64,
    ) -> c_int;
    fn dma_direct_map_phys(
        dev: *mut c_void,
        phys: u64,
        size: usize,
        dir: c_int,
        attrs: u64,
        flush: bool,
    ) -> u64;
    fn dma_direct_need_sync(dev: *mut c_void, dma_addr: u64) -> bool;
    fn dma_direct_map_sg(
        dev: *mut c_void,
        sgl: *mut u8,
        nents: c_int,
        dir: c_int,
        attrs: u64,
    ) -> c_int;
    fn dma_direct_all_ram_mapped(dev: *mut c_void) -> bool;
    fn dma_direct_max_mapping_size(dev: *mut c_void) -> usize;
    fn dma_direct_sync_sg_for_device(dev: *mut c_void, sgl: *mut u8, nents: c_int, dir: c_int);
    fn dma_direct_sync_sg_for_cpu(dev: *mut c_void, sgl: *mut u8, nents: c_int, dir: c_int);
    fn dma_direct_unmap_sg(dev: *mut c_void, sgl: *mut u8, nents: c_int, dir: c_int, attrs: u64);
    fn dma_direct_supported(dev: *mut c_void, mask: u64) -> c_int;
    fn dma_direct_get_required_mask(dev: *mut c_void) -> u64;

    fn __swiotlb_sync_single_for_cpu(
        dev: *mut c_void,
        phys: u64,
        size: usize,
        dir: c_int,
        pool: *mut c_void,
    );
    fn __swiotlb_sync_single_for_device(
        dev: *mut c_void,
        phys: u64,
        size: usize,
        dir: c_int,
        pool: *mut c_void,
    );
    fn __swiotlb_tbl_unmap_single(
        dev: *mut c_void,
        phys: u64,
        size: usize,
        dir: c_int,
        attrs: u64,
        pool: *mut c_void,
    );

    fn remap_pfn_range(
        vma: *mut c_void,
        addr: u64,
        pfn: u64,
        size: u64,
        prot: u64,
    ) -> c_int;
    fn sg_alloc_table(sgt: *mut c_void, nents: c_uint, gfp: u32) -> c_int;
    fn sg_free_table(sgt: *mut c_void);
    fn kfree(ptr: *const c_void);
    fn __kmalloc_cache_noprof(cache: *mut c_void, flags: u32, size: usize) -> *mut c_void;
    fn __devres_alloc_node(
        release: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
        size: usize,
        gfp: u32,
        nid: c_int,
        name: *const u8,
    ) -> *mut c_void;
    fn devres_free(res: *mut c_void);
    fn devres_add(dev: *mut c_void, res: *mut c_void);
    fn devres_destroy(
        dev: *mut c_void,
        release: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
        match_: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> c_int>,
        match_data: *mut c_void,
    ) -> c_int;

    static vmemmap_base: u64;
    static page_offset_base: u64;
    static kmalloc_caches: u8;

    // Same-TU asm-materialized data label (see the emission at the bottom).
    #[link_name = "fmt_dmam_release"]
    static fmt_dmam_release: u8;
}

// ---- constants --------------------------------------------------------------

const PAGE_SHIFT: u64 = 12;

const DEV_DMA_MASK: usize = 0x120;
const DEV_COHERENT_DMA_MASK: usize = 0x128;
const DEV_BUS_DMA_LIMIT: usize = 0x130;
const DEV_DMA_RANGE_MAP: usize = 0x138;
const DEV_DMA_IO_TLB_MEM: usize = 0x158;
const DEV_FLAGS: usize = 0x1c8;
const DEV_FLAG_DMA_SKIP_SYNC: u64 = 0x8;

const SG_TABLE_SGL: usize = 0x0;
const SG_TABLE_NENTS: usize = 0x8;
const SG_TABLE_ORIG_NENTS: usize = 0xc;

const SG_PAGE_LINK: usize = 0x0;
const SG_OFFSET: usize = 0x8;
const SG_LENGTH: usize = 0xc;
const SG_DMA_ADDRESS: usize = 0x10;
const SG_DMA_LENGTH: usize = 0x18;

const VMA_START: usize = 0x0;
const VMA_END: usize = 0x8;
const VMA_PAGE_PROT: usize = 0x18;
const VMA_PGOFF: usize = 0x50;

const DMARES_SIZE: usize = 0x0;
const DMARES_VADDR: usize = 0x8;
const DMARES_DMA_HANDLE: usize = 0x10;
const DMARES_ATTRS: usize = 0x18;

const DMA_MAPPING_ERROR: u64 = !0u64;

const DMA_ATTR_SKIP_CPU_SYNC: u64 = 0x20;
const DMA_ATTR_ALLOC_SINGLE_PAGES: u64 = 0x80;
const DMA_ATTR_MMIO: u64 = 0x400;
const DMA_ATTR_REQUIRE_COHERENT: u64 = 0x1000;
const DMA_ATTR_CC_SHARED: u64 = 0x2000;
const DMA_ATTR_ALLOC_CC_SHARED: u64 = 0x4000;

const GFP_COMP: u32 = 0x40000;
const GFP_ZONE_BITS: u32 = 0x7; // __GFP_DMA|__GFP_HIGHMEM|__GFP_DMA32
const GFP_HIGHMEM_BIT: u32 = 0x2;

const EIO: c_int = 5;
const ENXIO: c_int = 6;
const ENOMEM: c_int = 12;
const EINVAL: c_int = 22;
const EREMOTEIO: c_int = 121;

// ---- primitive compositions -------------------------------------------------

/// Read a u64 at byte offset `off` of `p`.
#[inline(always)]
unsafe fn rd64(p: *mut c_void, off: usize) -> u64 {
    // SAFETY: callers guarantee the pointed object spans the offset; all uses
    // are object-verified struct member accesses.
    unsafe { core::ptr::read((p as *const u8).add(off) as *const u64) }
}

/// Write a u64 at byte offset `off` of `p`.
#[inline(always)]
unsafe fn wr64(p: *mut c_void, off: usize, v: u64) {
    // SAFETY: see rd64.
    unsafe { core::ptr::write((p as *mut u8).add(off) as *mut u64, v) }
}

/// page_to_phys — (page - vmemmap_base) >> 6 << PAGE_SHIFT (64-byte struct page).
#[inline(always)]
unsafe fn page_to_phys(page: *mut c_void) -> u64 {
    // SAFETY: vmemmap_base is a live kernel global.
    let base = unsafe { core::ptr::read(&vmemmap_base) };
    let diff = (page as u64).wrapping_sub(base) as i64;
    ((diff >> 6) as u64).wrapping_shl(PAGE_SHIFT as u32)
}

/// phys_to_virt — phys + page_offset_base.
#[inline(always)]
unsafe fn phys_to_virt(phys: u64) -> *mut c_void {
    // SAFETY: page_offset_base is a live kernel global.
    let base = unsafe { core::ptr::read(&page_offset_base) };
    phys.wrapping_add(base) as *mut c_void
}

/// page_address — the linear-map address of a lowmem page.
#[inline(always)]
unsafe fn page_address(page: *mut c_void) -> *mut c_void {
    unsafe { phys_to_virt(page_to_phys(page)) }
}

/// page_to_pfn — (page - vmemmap_base) >> 6.
#[inline(always)]
unsafe fn page_to_pfn(page: *mut c_void) -> u64 {
    // SAFETY: vmemmap_base is a live kernel global.
    let base = unsafe { core::ptr::read(&vmemmap_base) };
    let diff = (page as u64).wrapping_sub(base) as i64;
    (diff >> 6) as u64
}

/// sg_page — page_link masked of the chain/end low bits.
#[inline(always)]
unsafe fn sg_page(sg: *mut u8) -> *mut c_void {
    // SAFETY: valid scatterlist entry.
    (unsafe { core::ptr::read(sg.add(SG_PAGE_LINK) as *const u64) } & !0x3) as *mut c_void
}

/// translate_dma_to_phys over an explicit map pointer (NULL map -> identity).
/// Returns (phys_addr_t)-1 when no range covers the address.
#[inline(always)]
unsafe fn translate_dma_to_phys(mut m: *const u8, dma_addr: u64) -> u64 {
    const BDR_CPU_START: usize = 0x0;
    const BDR_DMA_START: usize = 0x8;
    const BDR_SIZE: usize = 0x10;
    const BDR_SIZEOF: usize = 0x18;
    if m.is_null() {
        return dma_addr;
    }
    loop {
        // SAFETY: the map is a valid array of struct bus_dma_region.
        let size = unsafe { core::ptr::read(m.add(BDR_SIZE) as *const u64) };
        if size == 0 {
            return u64::MAX;
        }
        // SAFETY: same array.
        let dma_start = unsafe { core::ptr::read(m.add(BDR_DMA_START) as *const u64) };
        let offset = dma_addr.wrapping_sub(dma_start);
        if dma_addr >= dma_start && offset < size {
            // SAFETY: same array.
            let cpu_start = unsafe { core::ptr::read(m.add(BDR_CPU_START) as *const u64) };
            return cpu_start.wrapping_add(offset);
        }
        // SAFETY: same array — walking one entry.
        m = unsafe { m.add(BDR_SIZEOF) };
    }
}

/// dma_to_phys — canonical() is identity in this configuration.
#[inline(always)]
unsafe fn dma_to_phys(dev: *mut c_void, dma_addr: u64) -> u64 {
    let map = unsafe { rd64(dev, DEV_DMA_RANGE_MAP) } as *const u8;
    unsafe { translate_dma_to_phys(map, dma_addr) }
}

/// swiotlb_find_pool — CONFIG_SWIOTLB_DYNAMIC-unset composition: embedded
/// defpool range check on dev->dma_io_tlb_mem.  `mem` is the raw member value.
#[inline(always)]
unsafe fn swiotlb_find_pool(mem: *mut c_void, paddr: u64) -> *mut c_void {
    if mem.is_null() {
        return core::ptr::null_mut();
    }
    // SAFETY: io_tlb_mem with embedded defpool: start@0, end@8.
    let start = unsafe { core::ptr::read(mem as *const u64) };
    if paddr < start {
        return core::ptr::null_mut();
    }
    // SAFETY: same object.
    let end = unsafe { core::ptr::read((mem as *const u8).add(8) as *const u64) };
    if paddr < end {
        return mem;
    }
    core::ptr::null_mut()
}

/// PAGE_ALIGN.
#[inline(always)]
fn page_align(x: u64) -> u64 {
    x.wrapping_add(0xfff) & !0xfffu64
}

/// BUG_ON(!valid_dma_direction(dir)) — CONFIG_BUG-off trap composition on
/// the impossible path (object-verified ud2 guard).
#[inline(always)]
unsafe fn bug_on_invalid_direction(dir: c_int) {
    // valid_dma_direction: DMA_BIDIRECTIONAL=0, DMA_TO_DEVICE=1,
    // DMA_FROM_DEVICE=2 — unsigned comparison exactly as upstream.
    if (dir as u32) > 2 {
        // The trap is materialized exactly as the object-verified ud2 guard:
        // execution must not continue past it.
        // SAFETY: unreachable for valid callers; the ud2 traps exactly like
        // the upstream BUG() lowering.
        unsafe { core::arch::asm!("ud2", options(noreturn, nostack)) };
    }
}

/// swiotlb_sync_single_for_cpu — inline pool-check composition.
#[inline(always)]
unsafe fn swiotlb_sync_single_for_cpu(dev: *mut c_void, phys: u64, size: usize, dir: c_int) {
    let mem = unsafe { rd64(dev, DEV_DMA_IO_TLB_MEM) } as *mut c_void;
    let pool = unsafe { swiotlb_find_pool(mem, phys) };
    if !pool.is_null() {
        unsafe { __swiotlb_sync_single_for_cpu(dev, phys, size, dir, pool) };
    }
}

/// swiotlb_sync_single_for_device — inline pool-check composition.
#[inline(always)]
unsafe fn swiotlb_sync_single_for_device(dev: *mut c_void, phys: u64, size: usize, dir: c_int) {
    let mem = unsafe { rd64(dev, DEV_DMA_IO_TLB_MEM) } as *mut c_void;
    let pool = unsafe { swiotlb_find_pool(mem, phys) };
    if !pool.is_null() {
        unsafe { __swiotlb_sync_single_for_device(dev, phys, size, dir, pool) };
    }
}

/// swiotlb_tbl_unmap_single — inline pool-check composition.
#[inline(always)]
unsafe fn swiotlb_tbl_unmap_single(
    dev: *mut c_void,
    phys: u64,
    size: usize,
    dir: c_int,
    attrs: u64,
) {
    let mem = unsafe { rd64(dev, DEV_DMA_IO_TLB_MEM) } as *mut c_void;
    let pool = unsafe { swiotlb_find_pool(mem, phys) };
    if !pool.is_null() {
        unsafe { __swiotlb_tbl_unmap_single(dev, phys, size, dir, attrs, pool) };
    }
}

// ---- managed DMA API ---------------------------------------------------------

/// dmam_match — devres match callback (static upstream).
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn dmam_match(
    _dev: *mut c_void,
    res: *mut c_void,
    match_data: *mut c_void,
) -> c_int {
    // this->vaddr == match->vaddr; the WARN_ON on size/handle mismatch
    // evaporates with CONFIG_BUG unset.
    // SAFETY: both are valid struct dma_devres.
    let this_vaddr = unsafe { rd64(res, DMARES_VADDR) };
    // SAFETY: same.
    let match_vaddr = unsafe { rd64(match_data, DMARES_VADDR) };
    (this_vaddr == match_vaddr) as c_int
}

/// dmam_release — devres release callback (static upstream).
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn dmam_release(dev: *mut c_void, res: *mut c_void) {
    // SAFETY: valid struct dma_devres.
    let size = unsafe { rd64(res, DMARES_SIZE) } as usize;
    // SAFETY: same.
    let vaddr = unsafe { rd64(res, DMARES_VADDR) } as *mut c_void;
    // SAFETY: same.
    let dma_handle = unsafe { rd64(res, DMARES_DMA_HANDLE) };
    // SAFETY: same.
    let attrs = unsafe { rd64(res, DMARES_ATTRS) };
    unsafe { dma_free_attrs(dev, size, vaddr, dma_handle, attrs) };
}

/// dmam_free_coherent - Managed dma_free_coherent().
#[no_mangle]
pub unsafe extern "C" fn dmam_free_coherent(
    dev: *mut c_void,
    size: usize,
    vaddr: *mut c_void,
    dma_handle: u64,
) {
    // struct dma_devres match_data = { size, vaddr, dma_handle }; attrs 0.
    let mut match_data = [0u64; 4];
    match_data[DMARES_SIZE / 8] = size as u64;
    match_data[DMARES_VADDR / 8] = vaddr as u64;
    match_data[DMARES_DMA_HANDLE / 8] = dma_handle;
    // attrs at DMARES_ATTRS/8 stays 0.

    // WARN_ON(devres_destroy(...)) — warning emission is dead, result discarded.
    unsafe {
        devres_destroy(
            dev,
            Some(dmam_release),
            Some(dmam_match),
            match_data.as_mut_ptr() as *mut c_void,
        )
    };
    unsafe { dma_free_attrs(dev, size, vaddr, dma_handle, 0) };
}

/// dmam_alloc_attrs - Managed dma_alloc_attrs().
#[no_mangle]
pub unsafe extern "C" fn dmam_alloc_attrs(
    dev: *mut c_void,
    size: usize,
    dma_handle: *mut u64,
    gfp: u32,
    attrs: u64,
) -> *mut c_void {
    // devres_alloc(dmam_release, sizeof(*dr), gfp) — NUMA_NO_NODE = -1, name
    // string "dmam_release".
    let dr = unsafe {
        __devres_alloc_node(
            Some(dmam_release),
            0x20,
            gfp,
            -1,
            &fmt_dmam_release as *const u8,
        )
    };
    if dr.is_null() {
        return core::ptr::null_mut();
    }

    let vaddr = unsafe { dma_alloc_attrs(dev, size, dma_handle, gfp, attrs) };
    if vaddr.is_null() {
        unsafe { devres_free(dr) };
        return core::ptr::null_mut();
    }

    // SAFETY: dr is a valid 0x20-byte devres allocation.
    unsafe { wr64(dr, DMARES_VADDR, vaddr as u64) };
    // SAFETY: dma_handle is a valid caller out-pointer, initialized by
    // dma_alloc_attrs on success.
    let handle = unsafe { core::ptr::read(dma_handle) };
    // SAFETY: see above.
    unsafe { wr64(dr, DMARES_DMA_HANDLE, handle) };
    // SAFETY: see above.
    unsafe { wr64(dr, DMARES_SIZE, size as u64) };
    // SAFETY: see above.
    unsafe { wr64(dr, DMARES_ATTRS, attrs) };

    unsafe { devres_add(dev, dr) };

    vaddr
}

// ---- streaming DMA primitives ------------------------------------------------

/// dma_map_phys — exact collapsed dispatch: dma_map_direct() is the constant
/// true so the direct implementation is unconditional.
#[no_mangle]
pub unsafe extern "C" fn dma_map_phys(
    dev: *mut c_void,
    phys: u64,
    size: usize,
    dir: c_int,
    attrs: u64,
) -> u64 {
    unsafe { bug_on_invalid_direction(dir) };

    // WARN_ON_ONCE(!dev->dma_mask) — conditional use: plain branch survives.
    // SAFETY: object-verified member.
    if unsafe { rd64(dev, DEV_DMA_MASK) } == 0 {
        return DMA_MAPPING_ERROR;
    }

    // dev_is_dma_coherent() constant true — the REQUIRE_COHERENT rejection is
    // dead; dma_map_direct() constant true — direct map unconditional;
    // kmsan/trace/debug compile out.
    unsafe { dma_direct_map_phys(dev, phys, size, dir, attrs, true) }
}

/// dma_map_page_attrs — exact transcription; the DMA_API_DEBUG clause is dead.
#[no_mangle]
pub unsafe extern "C" fn dma_map_page_attrs(
    dev: *mut c_void,
    page: *mut c_void,
    offset: usize,
    size: usize,
    dir: c_int,
    attrs: u64,
) -> u64 {
    let phys = unsafe { page_to_phys(page) }.wrapping_add(offset as u64);

    if (attrs & DMA_ATTR_MMIO) != 0 {
        return DMA_MAPPING_ERROR;
    }

    unsafe { dma_map_phys(dev, phys, size, dir, attrs) }
}

/// dma_unmap_phys — exact transcription with the dma_direct_unmap_phys
/// inline composition from direct.h.
#[no_mangle]
pub unsafe extern "C" fn dma_unmap_phys(
    dev: *mut c_void,
    addr: u64,
    size: usize,
    dir: c_int,
    attrs: u64,
) {
    unsafe { bug_on_invalid_direction(dir) };

    // dma_map_direct() constant true — direct unmap unconditional;
    // trace/debug compile out.  dma_direct_unmap_phys inlined:
    if (attrs & (DMA_ATTR_MMIO | DMA_ATTR_REQUIRE_COHERENT)) != 0 {
        // nothing to do: uncached and no swiotlb
        return;
    }
    let phys = unsafe { dma_to_phys(dev, addr) };
    if (attrs & DMA_ATTR_SKIP_CPU_SYNC) == 0 {
        // dma_direct_sync_single_for_cpu with the arch clauses compiled out.
        unsafe { swiotlb_sync_single_for_cpu(dev, phys, size, dir) };
    }
    unsafe { swiotlb_tbl_unmap_single(dev, phys, size, dir, attrs | DMA_ATTR_SKIP_CPU_SYNC) };
}

/// dma_unmap_page_attrs — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn dma_unmap_page_attrs(
    dev: *mut c_void,
    addr: u64,
    size: usize,
    dir: c_int,
    attrs: u64,
) {
    if (attrs & DMA_ATTR_MMIO) != 0 {
        return;
    }
    unsafe { dma_unmap_phys(dev, addr, size, dir, attrs) };
}

/// __dma_map_sg_attrs — the static workhorse, exact collapsed dispatch.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn __dma_map_sg_attrs(
    dev: *mut c_void,
    sg: *mut u8,
    nents: c_int,
    dir: c_int,
    attrs: u64,
) -> c_int {
    unsafe { bug_on_invalid_direction(dir) };

    // coherent-clause dead.  WARN_ON_ONCE conditional use: plain branch.
    // SAFETY: object-verified member.
    if unsafe { rd64(dev, DEV_DMA_MASK) } == 0 {
        return 0;
    }

    let ents = unsafe { dma_direct_map_sg(dev, sg, nents, dir, attrs) };

    if ents > 0 {
        // kmsan/trace/debug compile out.
    } else if ents != -EINVAL && ents != -ENOMEM && ents != -EIO && ents != -EREMOTEIO {
        // WARN_ON_ONCE — trace dead, error conversion survives.
        return -EIO;
    }

    ents
}

/// dma_map_sg_attrs - Map the given buffer for DMA.
#[no_mangle]
pub unsafe extern "C" fn dma_map_sg_attrs(
    dev: *mut c_void,
    sg: *mut u8,
    nents: c_int,
    dir: c_int,
    attrs: u64,
) -> c_uint {
    let ret = unsafe { __dma_map_sg_attrs(dev, sg, nents, dir, attrs) };
    if ret < 0 {
        return 0;
    }
    ret as c_uint
}

/// dma_map_sgtable - Map the given buffer for DMA.
#[no_mangle]
pub unsafe extern "C" fn dma_map_sgtable(
    dev: *mut c_void,
    sgt: *mut c_void,
    dir: c_int,
    attrs: u64,
) -> c_int {
    // SAFETY: valid struct sg_table.
    let sgl = unsafe { core::ptr::read((sgt as *const u8).add(SG_TABLE_SGL) as *const *mut u8) };
    // SAFETY: same.
    let orig_nents = unsafe { core::ptr::read((sgt as *const u8).add(SG_TABLE_ORIG_NENTS) as *const c_int) };
    let nents = unsafe { __dma_map_sg_attrs(dev, sgl, orig_nents, dir, attrs) };
    if nents < 0 {
        return nents;
    }
    // SAFETY: same.
    unsafe { core::ptr::write((sgt as *mut u8).add(SG_TABLE_NENTS) as *mut c_int, nents) };
    0
}

/// dma_unmap_sg_attrs — exact collapsed dispatch.
#[no_mangle]
pub unsafe extern "C" fn dma_unmap_sg_attrs(
    dev: *mut c_void,
    sg: *mut u8,
    nents: c_int,
    dir: c_int,
    attrs: u64,
) {
    unsafe { bug_on_invalid_direction(dir) };
    // trace/debug compile out; dma_map_direct constant true.
    unsafe { dma_direct_unmap_sg(dev, sg, nents, dir, attrs) };
}

/// dma_map_resource — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn dma_map_resource(
    dev: *mut c_void,
    phys_addr: u64,
    size: usize,
    dir: c_int,
    attrs: u64,
) -> u64 {
    unsafe { dma_map_phys(dev, phys_addr, size, dir, attrs | DMA_ATTR_MMIO) }
}

/// dma_unmap_resource — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn dma_unmap_resource(
    dev: *mut c_void,
    addr: u64,
    size: usize,
    dir: c_int,
    attrs: u64,
) {
    unsafe { dma_unmap_phys(dev, addr, size, dir, attrs | DMA_ATTR_MMIO) };
}

/// __dma_sync_single_for_cpu — exact collapsed dispatch with the
/// dma_direct_sync_single_for_cpu inline composition.
#[no_mangle]
pub unsafe extern "C" fn __dma_sync_single_for_cpu(
    dev: *mut c_void,
    addr: u64,
    size: usize,
    dir: c_int,
) {
    unsafe { bug_on_invalid_direction(dir) };
    let paddr = unsafe { dma_to_phys(dev, addr) };
    // dma_direct_sync_single_for_cpu: arch clauses compile out.
    unsafe { swiotlb_sync_single_for_cpu(dev, paddr, size, dir) };
    // trace/debug compile out.
}

/// __dma_sync_single_for_device — exact collapsed dispatch.
#[no_mangle]
pub unsafe extern "C" fn __dma_sync_single_for_device(
    dev: *mut c_void,
    addr: u64,
    size: usize,
    dir: c_int,
) {
    unsafe { bug_on_invalid_direction(dir) };
    let paddr = unsafe { dma_to_phys(dev, addr) };
    unsafe { swiotlb_sync_single_for_device(dev, paddr, size, dir) };
}

/// __dma_sync_sg_for_cpu — exact collapsed dispatch.
#[no_mangle]
pub unsafe extern "C" fn __dma_sync_sg_for_cpu(
    dev: *mut c_void,
    sg: *mut u8,
    nelems: c_int,
    dir: c_int,
) {
    unsafe { bug_on_invalid_direction(dir) };
    unsafe { dma_direct_sync_sg_for_cpu(dev, sg, nelems, dir) };
}

/// __dma_sync_sg_for_device — exact collapsed dispatch.
#[no_mangle]
pub unsafe extern "C" fn __dma_sync_sg_for_device(
    dev: *mut c_void,
    sg: *mut u8,
    nelems: c_int,
    dir: c_int,
) {
    unsafe { bug_on_invalid_direction(dir) };
    unsafe { dma_direct_sync_sg_for_device(dev, sg, nelems, dir) };
}

/// __dma_need_sync — dma_map_direct constant true: direct check unconditional.
#[no_mangle]
pub unsafe extern "C" fn __dma_need_sync(dev: *mut c_void, dma_addr: u64) -> bool {
    unsafe { dma_direct_need_sync(dev, dma_addr) }
}

/// dma_need_unmap — reduces to !dev_dma_skip_sync(dev) in this configuration.
#[no_mangle]
pub unsafe extern "C" fn dma_need_unmap(dev: *mut c_void) -> bool {
    // SAFETY: object-verified flags bitmap member; bit 3 = DMA_SKIP_SYNC.
    let flags = unsafe { rd64(dev, DEV_FLAGS) };
    (flags & DEV_FLAG_DMA_SKIP_SYNC) == 0
}

/// dma_setup_need_sync — reduces to dev_assign_dma_skip_sync(dev, true)
/// because dma_map_direct() and dev_is_dma_coherent() are constant true.
#[inline(always)]
unsafe fn dma_setup_need_sync(dev: *mut c_void) {
    // assign_bit(3, flags, true) — atomic set, object-verified lock orb $0x8.
    // SAFETY: object-verified flags bitmap member; the atomic RMW matches the
    // upstream set_bit composition.  No memory-ordering dependency beyond the
    // RMW itself, exactly as upstream.
    unsafe {
        core::arch::asm!(
            "lock orb $0x8, (%rdi)",
            inout("rdi") (dev as *mut u8).add(DEV_FLAGS) => _,
            options(att_syntax, nostack),
        );
    }
}

/// dma_get_sgtable_attrs — exact collapsed dispatch.
#[no_mangle]
pub unsafe extern "C" fn dma_get_sgtable_attrs(
    dev: *mut c_void,
    sgt: *mut c_void,
    cpu_addr: *mut c_void,
    dma_addr: u64,
    size: usize,
    attrs: u64,
) -> c_int {
    unsafe { dma_direct_get_sgtable(dev, sgt, cpu_addr, dma_addr, size, attrs) }
}

/// dma_pgprot — the identity in this configuration (coherent constant true,
/// pgprot_decrypted/encrypted are identities).
#[no_mangle]
pub unsafe extern "C" fn dma_pgprot(_dev: *mut c_void, prot: u64, _attrs: u64) -> u64 {
    prot
}

/// dma_can_mmap — exact collapsed dispatch.
#[no_mangle]
pub unsafe extern "C" fn dma_can_mmap(dev: *mut c_void) -> bool {
    unsafe { dma_direct_can_mmap(dev) }
}

/// dma_mmap_attrs - map a coherent DMA allocation into user space.
#[no_mangle]
pub unsafe extern "C" fn dma_mmap_attrs(
    dev: *mut c_void,
    vma: *mut c_void,
    cpu_addr: *mut c_void,
    dma_addr: u64,
    size: usize,
    attrs: u64,
) -> c_int {
    unsafe { dma_direct_mmap(dev, vma, cpu_addr, dma_addr, size, attrs) }
}

/// dma_get_required_mask — exact collapsed dispatch.
#[no_mangle]
pub unsafe extern "C" fn dma_get_required_mask(dev: *mut c_void) -> u64 {
    unsafe { dma_direct_get_required_mask(dev) }
}

/// dma_alloc_attrs — exact transcription; standalone WARN_ON_ONCE evaporates,
/// conditional WARN_ON_ONCEs keep plain branches, the coherent-alloc helper
/// macros are 0, dma_alloc_direct constant true.
#[no_mangle]
pub unsafe extern "C" fn dma_alloc_attrs(
    dev: *mut c_void,
    size: usize,
    dma_handle: *mut u64,
    mut flag: u32,
    attrs: u64,
) -> *mut c_void {
    // WARN_ON_ONCE(!dev->coherent_dma_mask) — standalone: evaporates whole.

    // if (WARN_ON_ONCE(flag & __GFP_COMP)) return NULL;
    if (flag & GFP_COMP) != 0 {
        return core::ptr::null_mut();
    }

    if (attrs & (DMA_ATTR_CC_SHARED | DMA_ATTR_ALLOC_CC_SHARED)) != 0 {
        // trace dead; plain NULL return.
        return core::ptr::null_mut();
    }

    // force_dma_unencrypted dead; dma_alloc_from_dev_coherent is the 0 macro.

    // let the implementation decide on the zone to allocate from:
    flag &= !GFP_ZONE_BITS;

    unsafe { dma_direct_alloc(dev, size, dma_handle, flag, attrs) }
}

/// dma_free_attrs — exact transcription.  The WARN_ON(irqs_disabled()) reads
/// the flags register through non-eliminable volatile asm even though the
/// warning itself is dead; object-verified pushf/pop composition.
#[no_mangle]
pub unsafe extern "C" fn dma_free_attrs(
    dev: *mut c_void,
    size: usize,
    cpu_addr: *mut c_void,
    dma_handle: u64,
    attrs: u64,
) {
    // dma_release_from_dev_coherent is the 0 macro.
    // WARN_ON(irqs_disabled()): the flags read is volatile asm and cannot be
    // eliminated even though the WARN evaporates (object-verified).
    // SAFETY: pushf/pop is a leaf flag read with no memory dependencies.
    unsafe {
        core::arch::asm!(
            "pushf",
            "pop rax",
            out("rax") _,
            options(nostack),
        );
    }

    // trace dead.
    if cpu_addr.is_null() {
        return;
    }

    // debug dead; dma_alloc_direct constant true.
    unsafe { dma_direct_free(dev, size, cpu_addr, dma_handle, attrs) };
}

/// __dma_alloc_pages — the static workhorse, exact collapsed dispatch.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn __dma_alloc_pages(
    dev: *mut c_void,
    size: usize,
    dma_handle: *mut u64,
    dir: c_int,
    gfp: u32,
) -> *mut c_void {
    // SAFETY: object-verified member.
    if unsafe { rd64(dev, DEV_COHERENT_DMA_MASK) } == 0 {
        return core::ptr::null_mut();
    }
    if (gfp & (GFP_ZONE_BITS | GFP_COMP)) != 0 {
        return core::ptr::null_mut();
    }

    let size = page_align(size as u64) as usize;
    unsafe { dma_direct_alloc_pages(dev, size, dma_handle, dir, gfp) }
}

/// dma_alloc_pages — exact transcription; trace/debug compile out.
#[no_mangle]
pub unsafe extern "C" fn dma_alloc_pages(
    dev: *mut c_void,
    size: usize,
    dma_handle: *mut u64,
    dir: c_int,
    gfp: u32,
) -> *mut c_void {
    unsafe { __dma_alloc_pages(dev, size, dma_handle, dir, gfp) }
}

/// __dma_free_pages — the static workhorse, exact collapsed dispatch.
unsafe fn dma_free_pages_internal(
    dev: *mut c_void,
    size: usize,
    page: *mut c_void,
    dma_handle: u64,
    dir: c_int,
) {
    let size = page_align(size as u64) as usize;
    unsafe { dma_direct_free_pages(dev, size, page, dma_handle, dir) };
}

/// dma_free_pages — exact transcription; trace/debug compile out.
#[no_mangle]
pub unsafe extern "C" fn dma_free_pages(
    dev: *mut c_void,
    size: usize,
    page: *mut c_void,
    dma_handle: u64,
    dir: c_int,
) {
    unsafe { dma_free_pages_internal(dev, size, page, dma_handle, dir) };
}

/// dma_mmap_pages — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn dma_mmap_pages(
    dev: *mut c_void,
    vma: *mut c_void,
    size: usize,
    page: *mut c_void,
) -> c_int {
    let _ = dev;
    // SAFETY: object-verified vm_area_struct members.
    let pgoff_start = unsafe { rd64(vma, VMA_PGOFF) };
    // SAFETY: same.
    let vm_start = unsafe { rd64(vma, VMA_START) };
    // SAFETY: same.
    let vm_end = unsafe { rd64(vma, VMA_END) };
    let user_count = vm_end.wrapping_sub(vm_start) >> PAGE_SHIFT;
    let pgoff_end = pgoff_start.wrapping_add(user_count);
    let count = page_align(size as u64) >> PAGE_SHIFT;

    if pgoff_start >= count || pgoff_end > count {
        return -ENXIO;
    }
    let pfn = unsafe { page_to_pfn(page) };
    // SAFETY: same.
    let prot = unsafe { rd64(vma, VMA_PAGE_PROT) };
    unsafe {
        remap_pfn_range(
            vma,
            vm_start,
            pfn.wrapping_add(pgoff_start),
            user_count << PAGE_SHIFT,
            prot,
        )
    }
}

/// alloc_single_sgt — the static helper, exact transcription including the
/// kmalloc_type() composition ((gfp >> 4) & 1 row select, object-verified).
unsafe fn alloc_single_sgt(
    dev: *mut c_void,
    size: usize,
    dir: c_int,
    gfp: u32,
) -> *mut c_void {
    // kmalloc_obj(*sgt, gfp): sizeof(struct sg_table) = 0x10 -> index 4 (+0x20);
    // type = (gfp >> 4) & 1 with row stride 0x70.
    // SAFETY: kmalloc_caches is a live kernel global array.
    let row = ((gfp >> 4) & 1) as usize;
    let cache = unsafe {
        core::ptr::read(
            (&kmalloc_caches as *const u8).add(row.wrapping_mul(0x70).wrapping_add(0x20))
                as *const *mut c_void,
        )
    };
    let sgt = unsafe { __kmalloc_cache_noprof(cache, gfp, 0x10) };
    if sgt.is_null() {
        return core::ptr::null_mut();
    }
    if unsafe { sg_alloc_table(sgt, 1, gfp) } != 0 {
        // out_free_sgt
        unsafe { kfree(sgt) };
        return core::ptr::null_mut();
    }
    // SAFETY: sgt->sgl@0 valid after successful sg_alloc_table.
    let sgl = unsafe { core::ptr::read((sgt as *const u8).add(SG_TABLE_SGL) as *const *mut u8) };
    let dma_addr_ptr = unsafe { sgl.add(SG_DMA_ADDRESS) } as *mut u64;
    let page = unsafe { __dma_alloc_pages(dev, size, dma_addr_ptr, dir, gfp) };
    if page.is_null() {
        // out_free_table / out_free_sgt
        unsafe { sg_free_table(sgt) };
        unsafe { kfree(sgt) };
        return core::ptr::null_mut();
    }
    // sg_set_page(sgt->sgl, page, PAGE_ALIGN(size), 0) inlined:
    // SAFETY: valid scatterlist entry.
    let link = unsafe { core::ptr::read(sgl.add(SG_PAGE_LINK) as *const u64) } & 0x3;
    if (page as u64) & 0x3 != 0 {
        // BUG_ON((unsigned long)page & SG_PAGE_LINK_MASK) — the trap is
        // materialized exactly as the object-verified ud2 guard.
        // SAFETY: unreachable for valid aligned struct pages; the ud2 traps
        // exactly like the upstream BUG() lowering.
        unsafe { core::arch::asm!("ud2", options(noreturn, nostack)) };
    }
    // SAFETY: valid scatterlist entry.
    unsafe { core::ptr::write(sgl.add(SG_PAGE_LINK) as *mut u64, link | page as u64) };
    let len = page_align(size as u64) as u32;
    // SAFETY: valid scatterlist entry.
    unsafe { core::ptr::write(sgl.add(SG_LENGTH) as *mut u32, len) };
    // SAFETY: valid scatterlist entry.
    unsafe { core::ptr::write(sgl.add(SG_OFFSET) as *mut u32, 0) };
    // sg_dma_len(sgt->sgl) = sgt->sgl->length:
    // SAFETY: valid scatterlist entry.
    let length = unsafe { core::ptr::read(sgl.add(SG_LENGTH) as *const u32) };
    // SAFETY: valid scatterlist entry.
    unsafe { core::ptr::write(sgl.add(SG_DMA_LENGTH) as *mut u32, length) };
    sgt
}

/// dma_alloc_noncontiguous — exact transcription; conditional WARN_ON_ONCEs
/// keep plain branches, use_dma_iommu dead.
#[no_mangle]
pub unsafe extern "C" fn dma_alloc_noncontiguous(
    dev: *mut c_void,
    size: usize,
    dir: c_int,
    gfp: u32,
    attrs: u64,
) -> *mut c_void {
    if (attrs & !DMA_ATTR_ALLOC_SINGLE_PAGES) != 0 {
        return core::ptr::null_mut();
    }
    if (gfp & GFP_COMP) != 0 {
        return core::ptr::null_mut();
    }

    let sgt = unsafe { alloc_single_sgt(dev, size, dir, gfp) };

    if !sgt.is_null() {
        // sgt->nents = 1; trace/debug compile out.
        // SAFETY: valid struct sg_table.
        unsafe { core::ptr::write((sgt as *mut u8).add(SG_TABLE_NENTS) as *mut c_int, 1) };
    }
    sgt
}

/// free_single_sgt — the static helper, exact transcription.
unsafe fn free_single_sgt(dev: *mut c_void, size: usize, sgt: *mut c_void, dir: c_int) {
    // SAFETY: valid struct sg_table with allocated sgl.
    let sgl = unsafe { core::ptr::read((sgt as *const u8).add(SG_TABLE_SGL) as *const *mut u8) };
    let page = unsafe { sg_page(sgl) };
    // SAFETY: valid scatterlist entry.
    let dma_address = unsafe { core::ptr::read(sgl.add(SG_DMA_ADDRESS) as *const u64) };
    unsafe { dma_free_pages_internal(dev, size, page, dma_address, dir) };
    unsafe { sg_free_table(sgt) };
    unsafe { kfree(sgt) };
}

/// dma_free_noncontiguous — exact transcription; trace/debug compile out.
#[no_mangle]
pub unsafe extern "C" fn dma_free_noncontiguous(
    dev: *mut c_void,
    size: usize,
    sgt: *mut c_void,
    dir: c_int,
) {
    unsafe { free_single_sgt(dev, size, sgt, dir) };
}

/// dma_vmap_noncontiguous — use_dma_iommu dead: plain page_address.
#[no_mangle]
pub unsafe extern "C" fn dma_vmap_noncontiguous(
    _dev: *mut c_void,
    _size: usize,
    sgt: *mut c_void,
) -> *mut c_void {
    // SAFETY: valid struct sg_table with allocated sgl.
    let sgl = unsafe { core::ptr::read((sgt as *const u8).add(SG_TABLE_SGL) as *const *mut u8) };
    let page = unsafe { sg_page(sgl) };
    unsafe { page_address(page) }
}

/// dma_vunmap_noncontiguous — empty in this configuration.
#[no_mangle]
pub unsafe extern "C" fn dma_vunmap_noncontiguous(_dev: *mut c_void, _vaddr: *mut c_void) {}

/// dma_mmap_noncontiguous — use_dma_iommu dead: plain dma_mmap_pages.
#[no_mangle]
pub unsafe extern "C" fn dma_mmap_noncontiguous(
    dev: *mut c_void,
    vma: *mut c_void,
    size: usize,
    sgt: *mut c_void,
) -> c_int {
    // SAFETY: valid struct sg_table with allocated sgl.
    let sgl = unsafe { core::ptr::read((sgt as *const u8).add(SG_TABLE_SGL) as *const *mut u8) };
    let page = unsafe { sg_page(sgl) };
    unsafe { dma_mmap_pages(dev, vma, size, page) }
}

/// dma_supported — the static helper, exact collapsed dispatch: use_dma_iommu
/// dead, ops NULL constant, so dma_direct_supported is unconditional.
#[inline(always)]
unsafe fn dma_supported(dev: *mut c_void, mask: u64) -> c_int {
    unsafe { dma_direct_supported(dev, mask) }
}

/// dma_pci_p2pdma_supported — constant true in this configuration.
#[no_mangle]
pub unsafe extern "C" fn dma_pci_p2pdma_supported(_dev: *mut c_void) -> bool {
    true
}

/// dma_set_mask — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn dma_set_mask(dev: *mut c_void, mask: u64) -> c_int {
    // SAFETY: object-verified member.
    if unsafe { rd64(dev, DEV_DMA_MASK) } == 0 || unsafe { dma_supported(dev, mask) } == 0 {
        return -EIO;
    }

    // arch_dma_set_mask compiles out.
    // SAFETY: dma_mask is a valid object-verified member pointer.
    let mask_ptr = unsafe { rd64(dev, DEV_DMA_MASK) } as *mut u64;
    // SAFETY: see above — non-NULL per the check.
    unsafe { core::ptr::write(mask_ptr, mask) };
    unsafe { dma_setup_need_sync(dev) };

    0
}

/// dma_set_coherent_mask — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn dma_set_coherent_mask(dev: *mut c_void, mask: u64) -> c_int {
    if unsafe { dma_supported(dev, mask) } == 0 {
        return -EIO;
    }

    // SAFETY: object-verified member.
    unsafe { wr64(dev, DEV_COHERENT_DMA_MASK, mask) };
    0
}

/// __dma_addressing_limited — exact collapsed composition.
#[inline(always)]
unsafe fn dma_addressing_limited_internal(dev: *mut c_void) -> bool {
    // dma_get_mask: (dev->dma_mask && *dev->dma_mask) ? *dev->dma_mask : 0xffffffff
    // SAFETY: object-verified member.
    let mask_ptr = unsafe { rd64(dev, DEV_DMA_MASK) } as *const u64;
    let mut mask: u64 = 0xffff_ffff;
    if !mask_ptr.is_null() {
        // SAFETY: non-NULL per the check.
        let v = unsafe { core::ptr::read(mask_ptr) };
        if v != 0 {
            mask = v;
        }
    }
    // SAFETY: object-verified member.
    let bus = unsafe { rd64(dev, DEV_BUS_DMA_LIMIT) };
    let mut x = mask;
    if bus != 0 && x > bus {
        x = bus;
    }

    if x < unsafe { dma_direct_get_required_mask(dev) } {
        return true;
    }

    // ops NULL constant and use_dma_iommu dead — straight to the ram check.
    !unsafe { dma_direct_all_ram_mapped(dev) }
}

/// dma_addressing_limited - return if the device is addressing limited.
/// dev_dbg() compiles out — pure passthrough in this configuration.
#[no_mangle]
pub unsafe extern "C" fn dma_addressing_limited(dev: *mut c_void) -> bool {
    unsafe { dma_addressing_limited_internal(dev) }
}

/// dma_max_mapping_size — exact collapsed dispatch.
#[no_mangle]
pub unsafe extern "C" fn dma_max_mapping_size(dev: *mut c_void) -> usize {
    // SAFETY: object-verified member.
    if unsafe { rd64(dev, DEV_DMA_MASK) } == 0 {
        return 0;
    }

    unsafe { dma_direct_max_mapping_size(dev) }
}

/// dma_opt_mapping_size — reduces to dma_max_mapping_size(dev) exactly.
#[no_mangle]
pub unsafe extern "C" fn dma_opt_mapping_size(dev: *mut c_void) -> usize {
    unsafe { dma_max_mapping_size(dev) }
}

/// dma_get_merge_boundary — constant 0 in this configuration.
#[no_mangle]
pub unsafe extern "C" fn dma_get_merge_boundary(_dev: *mut c_void) -> u64 {
    0
}

// Silence unused-constant lints for composition documentation constants.
#[allow(dead_code)]
#[inline(always)]
fn _unused_typecheck() {
    let _ = GFP_HIGHMEM_BIT;
}

// ---------------------------------------------------------------------------
// Data emission — exact pristine byte order for every contractual section.
// ---------------------------------------------------------------------------

core::arch::global_asm!(
    r#"
// ---- .rodata.str1.1: exact pristine string order ----------------------------
    .pushsection .rodata.str1.1, "aMS", @progbits, 1
fmt_dmam_release:
    .asciz "dmam_release"
    .popsection

// ---- empty .data / .bss (pristine presence) ----------------------------------
    .section .data, "aw"
    .previous
    .section .bss, "aw", @nobits
    .previous
"#
);

// Export records in exact source order.  GPL records (exact upstream set):
// dma_map_phys, dma_unmap_phys, dma_map_sgtable, __dma_need_sync,
// dma_need_unmap, dma_can_mmap, dma_get_required_mask, dma_alloc_pages,
// dma_free_pages, dma_mmap_pages, dma_alloc_noncontiguous,
// dma_free_noncontiguous, dma_vmap_noncontiguous, dma_vunmap_noncontiguous,
// dma_mmap_noncontiguous, dma_pci_p2pdma_supported, dma_addressing_limited,
// dma_max_mapping_size, dma_opt_mapping_size, dma_get_merge_boundary.
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_dmam_free_coherent:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dmam_free_coherent",
    "__export_symbol_dmam_alloc_attrs:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dmam_alloc_attrs",
    "__export_symbol_dma_map_phys:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_map_phys",
    "__export_symbol_dma_map_page_attrs:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_map_page_attrs",
    "__export_symbol_dma_unmap_phys:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_unmap_phys",
    "__export_symbol_dma_unmap_page_attrs:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_unmap_page_attrs",
    "__export_symbol_dma_map_sg_attrs:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_map_sg_attrs",
    "__export_symbol_dma_map_sgtable:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_map_sgtable",
    "__export_symbol_dma_unmap_sg_attrs:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_unmap_sg_attrs",
    "__export_symbol_dma_map_resource:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_map_resource",
    "__export_symbol_dma_unmap_resource:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_unmap_resource",
    "__export_symbol___dma_sync_single_for_cpu:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __dma_sync_single_for_cpu",
    "__export_symbol___dma_sync_single_for_device:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __dma_sync_single_for_device",
    "__export_symbol___dma_sync_sg_for_cpu:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __dma_sync_sg_for_cpu",
    "__export_symbol___dma_sync_sg_for_device:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __dma_sync_sg_for_device",
    "__export_symbol___dma_need_sync:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __dma_need_sync",
    "__export_symbol_dma_need_unmap:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_need_unmap",
    "__export_symbol_dma_get_sgtable_attrs:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_get_sgtable_attrs",
    "__export_symbol_dma_can_mmap:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_can_mmap",
    "__export_symbol_dma_mmap_attrs:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_mmap_attrs",
    "__export_symbol_dma_get_required_mask:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_get_required_mask",
    "__export_symbol_dma_alloc_attrs:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_alloc_attrs",
    "__export_symbol_dma_free_attrs:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_free_attrs",
    "__export_symbol_dma_alloc_pages:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_alloc_pages",
    "__export_symbol_dma_free_pages:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_free_pages",
    "__export_symbol_dma_mmap_pages:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_mmap_pages",
    "__export_symbol_dma_alloc_noncontiguous:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_alloc_noncontiguous",
    "__export_symbol_dma_free_noncontiguous:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_free_noncontiguous",
    "__export_symbol_dma_vmap_noncontiguous:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_vmap_noncontiguous",
    "__export_symbol_dma_vunmap_noncontiguous:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_vunmap_noncontiguous",
    "__export_symbol_dma_mmap_noncontiguous:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_mmap_noncontiguous",
    "__export_symbol_dma_pci_p2pdma_supported:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_pci_p2pdma_supported",
    "__export_symbol_dma_set_mask:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_set_mask",
    "__export_symbol_dma_set_coherent_mask:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_set_coherent_mask",
    "__export_symbol_dma_addressing_limited:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_addressing_limited",
    "__export_symbol_dma_max_mapping_size:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_max_mapping_size",
    "__export_symbol_dma_opt_mapping_size:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_opt_mapping_size",
    "__export_symbol_dma_get_merge_boundary:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dma_get_merge_boundary",
    ".previous",
);

// __ADDRESSABLE entries, object-verified reverse order of the exports with
// pristine __UNIQUE_ID counter values.
core::arch::global_asm!(
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_dma_get_merge_boundary_514:",
    ".quad dma_get_merge_boundary",
    "__UNIQUE_ID_addressable_dma_opt_mapping_size_513:",
    ".quad dma_opt_mapping_size",
    "__UNIQUE_ID_addressable_dma_max_mapping_size_509:",
    ".quad dma_max_mapping_size",
    "__UNIQUE_ID_addressable_dma_addressing_limited_508:",
    ".quad dma_addressing_limited",
    "__UNIQUE_ID_addressable_dma_set_coherent_mask_504:",
    ".quad dma_set_coherent_mask",
    "__UNIQUE_ID_addressable_dma_set_mask_503:",
    ".quad dma_set_mask",
    "__UNIQUE_ID_addressable_dma_pci_p2pdma_supported_502:",
    ".quad dma_pci_p2pdma_supported",
    "__UNIQUE_ID_addressable_dma_mmap_noncontiguous_501:",
    ".quad dma_mmap_noncontiguous",
    "__UNIQUE_ID_addressable_dma_vunmap_noncontiguous_500:",
    ".quad dma_vunmap_noncontiguous",
    "__UNIQUE_ID_addressable_dma_vmap_noncontiguous_499:",
    ".quad dma_vmap_noncontiguous",
    "__UNIQUE_ID_addressable_dma_free_noncontiguous_498:",
    ".quad dma_free_noncontiguous",
    "__UNIQUE_ID_addressable_dma_alloc_noncontiguous_497:",
    ".quad dma_alloc_noncontiguous",
    "__UNIQUE_ID_addressable_dma_mmap_pages_496:",
    ".quad dma_mmap_pages",
    "__UNIQUE_ID_addressable_dma_free_pages_495:",
    ".quad dma_free_pages",
    "__UNIQUE_ID_addressable_dma_alloc_pages_494:",
    ".quad dma_alloc_pages",
    "__UNIQUE_ID_addressable_dma_free_attrs_493:",
    ".quad dma_free_attrs",
    "__UNIQUE_ID_addressable_dma_alloc_attrs_492:",
    ".quad dma_alloc_attrs",
    "__UNIQUE_ID_addressable_dma_get_required_mask_491:",
    ".quad dma_get_required_mask",
    "__UNIQUE_ID_addressable_dma_mmap_attrs_490:",
    ".quad dma_mmap_attrs",
    "__UNIQUE_ID_addressable_dma_can_mmap_489:",
    ".quad dma_can_mmap",
    "__UNIQUE_ID_addressable_dma_get_sgtable_attrs_488:",
    ".quad dma_get_sgtable_attrs",
    "__UNIQUE_ID_addressable_dma_need_unmap_487:",
    ".quad dma_need_unmap",
    "__UNIQUE_ID_addressable___dma_need_sync_486:",
    ".quad __dma_need_sync",
    "__UNIQUE_ID_addressable___dma_sync_sg_for_device_485:",
    ".quad __dma_sync_sg_for_device",
    "__UNIQUE_ID_addressable___dma_sync_sg_for_cpu_484:",
    ".quad __dma_sync_sg_for_cpu",
    "__UNIQUE_ID_addressable___dma_sync_single_for_device_483:",
    ".quad __dma_sync_single_for_device",
    "__UNIQUE_ID_addressable___dma_sync_single_for_cpu_482:",
    ".quad __dma_sync_single_for_cpu",
    "__UNIQUE_ID_addressable_dma_unmap_resource_481:",
    ".quad dma_unmap_resource",
    "__UNIQUE_ID_addressable_dma_map_resource_480:",
    ".quad dma_map_resource",
    "__UNIQUE_ID_addressable_dma_unmap_sg_attrs_479:",
    ".quad dma_unmap_sg_attrs",
    "__UNIQUE_ID_addressable_dma_map_sgtable_478:",
    ".quad dma_map_sgtable",
    "__UNIQUE_ID_addressable_dma_map_sg_attrs_477:",
    ".quad dma_map_sg_attrs",
    "__UNIQUE_ID_addressable_dma_unmap_page_attrs_476:",
    ".quad dma_unmap_page_attrs",
    "__UNIQUE_ID_addressable_dma_unmap_phys_475:",
    ".quad dma_unmap_phys",
    "__UNIQUE_ID_addressable_dma_map_page_attrs_474:",
    ".quad dma_map_page_attrs",
    "__UNIQUE_ID_addressable_dma_map_phys_473:",
    ".quad dma_map_phys",
    "__UNIQUE_ID_addressable_dmam_alloc_attrs_469:",
    ".quad dmam_alloc_attrs",
    "__UNIQUE_ID_addressable_dmam_free_coherent_468:",
    ".quad dmam_free_coherent",
    ".previous",
);

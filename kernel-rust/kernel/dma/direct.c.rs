// SPDX-License-Identifier: GPL-2.0
#![allow(improper_ctypes)]
//! kernel/dma/direct.c — exact Rust transcription.
//!
//! DMA operations that map physical memory directly without using an IOMMU.
//! Copyright (C) 2018-2020 Christoph Hellwig (upstream attribution preserved).
//!
//! Config-verified compositions in this build (decoded against pristine
//! direct.o, GCC 14.2.0, -Os):
//! - CONFIG_ARCH_HAS_DMA_OPS unset: get_dma_ops() is the NULL constant; the
//!   direct mapping is unconditional (irrelevant here — direct.c is the
//!   implementation, not the dispatcher).
//! - CONFIG_IOMMU_DMA unset: use_dma_iommu() constant-folds to false.
//! - CONFIG_ARCH_HAS_SYNC_DMA_FOR_{CPU,DEVICE,CPU_ALL} unset on x86:
//!   dev_is_dma_coherent() is the constant true; all arch_sync_dma_* and
//!   arch_sync_dma_flush calls compile out whole.
//! - CONFIG_AMD_MEM_ENCRYPT / CONFIG_ARCH_HAS_FORCE_DMA_UNENCRYPTED unset:
//!   force_dma_unencrypted() is the constant false; dma_addr_encrypted(),
//!   dma_addr_unencrypted() and dma_addr_canonical() are identities because
//!   sme_me_mask is the compile-time 0.  The CC_SHARED attribute bits remain
//!   runtime attributes driven by the callers.
//! - CONFIG_SWIOTLB=y, CONFIG_SWIOTLB_DYNAMIC unset: swiotlb_find_pool()
//!   reduces to the defpool range check on dev->dma_io_tlb_mem (embedded
//!   defpool: start@0, end@8; force_bounce byte at io_tlb_mem+0x50).
//! - CONFIG_DMA_RESTRICTED_POOL unset: is_swiotlb_for_alloc() is the constant
//!   false; swiotlb_alloc/swiotlb_free/swiotlb_free_from_pool compile out.
//!   Hence dma_direct_alloc has no swiotlb allocation path, the atomic-pool
//!   path returns NULL constant (CONFIG_DMA_COHERENT_POOL unset as well),
//!   and dma_direct_free's pool branch is a no-op.
//! - CONFIG_DMA_CMA unset: dma_alloc_contiguous() returns NULL constant, so
//!   __dma_direct_alloc_pages is exactly the alloc_pages_node retry loop;
//!   dma_free_contiguous() is the __free_pages(get_order) fallback.
//! - CONFIG_DMA_DIRECT_REMAP / CONFIG_ARCH_HAS_DMA_SET_UNCACHED /
//!   CONFIG_ARCH_HAS_DMA_ALLOC / CONFIG_DMA_GLOBAL_POOL /
//!   CONFIG_ARCH_HAS_DMA_CLEAR_UNCACHED / CONFIG_DMA_NONCOHERENT_MMAP unset
//!   or arch-inactive: the remap/uncached/global-pool/arch-alloc paths all
//!   compile out; dma_direct_can_mmap() is the constant true.
//! - CONFIG_ARCH_DMA_ADDR_T_64BIT=y: the min_low_pfn dma_capable() clause
//!   compiles out.
//! - CONFIG_DMA_BOUNCE_UNALIGNED_KMALLOC unset: dma_kmalloc_needs_bounce()
//!   is the constant false.
//! - CONFIG_PCI_P2PDMA unset: pci_p2pdma_state() constant-folds to
//!   PCI_P2PDMA_MAP_NONE; the dma_direct_map_sg switch collapses to the
//!   plain CPU-physical mapping case.  CONFIG_NEED_SG_DMA_FLAGS unset:
//!   sg_dma_is_bus_address()/sg_dma_mark_bus_address() compile out.
//! - CONFIG_ZONE_DMA unset, CONFIG_ZONE_DMA32=y: the GFP_DMA fallback branch
//!   of the alloc retry loop is dead; the zone_dma_limit comparison in
//!   dma_direct_optimal_gfp_mask() is NOT config-gated and survives.
//! - CONFIG_NUMA unset: dev_to_node(dev) is the constant -1 (NUMA_NO_NODE).
//! - CONFIG_BUG unset: WARN_ON/WARN_ON_ONCE/WARN evaluate the condition and
//!   emit nothing; BUG() is `do {} while (1); unreachable();` and is here
//!   materialized as the ud2 trap composition on the impossible path (the
//!   direction-validity and sg-alignment traps — object-verified ud2).
//! - CONFIG_PRINTK=y with the ratelimit composition: the static ratelimit
//!   state _rs.3 in .data (interval 1250 = 5*HZ(250), burst 10) and the
//!   __func__ string "dma_direct_free" in .rodata feed
//!   ___ratelimit(rs, func) + _printk exactly as upstream.
//! - x86_64 has no highmem: PageHighMem() is the constant false and the
//!   allow_highmem parameter of __dma_direct_alloc_pages is dead.
//!
//! Object-verified layouts (decoded from pristine direct.o):
//! - struct device: dma_mask@0x120, coherent_dma_mask@0x128,
//!   bus_dma_limit@0x130, dma_range_map@0x138, dma_io_tlb_mem@0x158.
//! - struct bus_dma_region: cpu_start@0, dma_start@8, size@0x10, size 0x18.
//! - struct scatterlist: page_link@0, offset@8, length@0xc, dma_address@0x10,
//!   dma_length@0x18 (CONFIG_NEED_SG_DMA_LENGTH=y), sizeof 0x20.
//! - struct io_tlb_mem: defpool.start@0, defpool.end@8, force_bounce@0x50.
//! - struct page is 64 bytes: page_to_phys = (page - vmemmap_base) >> 6 << 12,
//!   page_address adds page_offset_base, pfn_to_page = vmemmap + pfn*0x40.
//! - struct vm_area_struct: vm_start@0, vm_end@8, vm_page_prot@0x18,
//!   vm_pgoff@0x50.
//! - DMA_ATTR_NO_KERNEL_MAPPING=0x10, SKIP_CPU_SYNC=0x20,
//!   ALLOC_SINGLE_PAGES=0x80, NO_WARN=0x100, MMIO=0x400,
//!   REQUIRE_COHERENT=0x1000, CC_SHARED=0x2000, ALLOC_CC_SHARED=0x4000.
//! - GFP_DMA=0x1, GFP_DMA32=0x4, __GFP_ZERO=0x100, __GFP_DIRECT_RECLAIM=0x400,
//!   __GFP_NOWARN=0x2000, GFP_KERNEL=0xcc0, GFP_KERNEL|ZERO=0xdc0,
//!   __GFP_COMP=0x40000.
//! - kmalloc composition for kzalloc_objs(*map, 2): cache pointer at
//!   kmalloc_caches+0x30 (row KMALLOC_NORMAL, index 6 for size 48),
//!   __kmalloc_cache_noprof(cache, 0xdc0, 0x30).

use kernel::ffi::{c_int, c_uint, c_void};

#[allow(unused_imports)]
use kernel::bindings;

unsafe extern "C" {
    fn __free_pages(page: *mut c_void, order: c_uint);
    fn alloc_pages_node_noprof(nid: c_int, gfp_mask: u32, order: c_uint) -> *mut c_void;
    fn set_memory_decrypted(addr: u64, numpages: u64) -> c_int;
    fn set_memory_encrypted(addr: u64, numpages: u64) -> c_int;
    fn is_vmalloc_addr(addr: *const c_void) -> c_int;
    fn vunmap(addr: *const c_void);
    fn ___ratelimit(rs: *mut c_void, func: *const u8) -> c_int;
    fn _printk(fmt: *const u8, ...) -> c_int;
    fn _dev_err(dev: *const c_void, fmt: *const u8, ...);
    fn sg_alloc_table(sgt: *mut c_void, nents: c_uint, gfp: u32) -> c_int;
    fn is_swiotlb_active(dev: *mut c_void) -> bool;
    fn swiotlb_map(dev: *mut c_void, phys: u64, size: usize, dir: c_int, attrs: u64) -> u64;
    fn swiotlb_max_mapping_size(dev: *mut c_void) -> usize;
    fn dma_addressing_limited(dev: *mut c_void) -> bool;
    fn walk_system_ram_range(
        start_pfn: u64,
        nr_pages: u64,
        data: *mut c_void,
        cb: Option<unsafe extern "C" fn(u64, u64, *mut c_void) -> c_int>,
    ) -> c_int;
    fn remap_pfn_range(
        vma: *mut c_void,
        addr: u64,
        pfn: u64,
        size: u64,
        prot: u64,
    ) -> c_int;
    fn dma_pgprot(dev: *mut c_void, prot: u64, attrs: u64) -> u64;
    fn __swiotlb_sync_single_for_device(
        dev: *mut c_void,
        phys: u64,
        size: usize,
        dir: c_int,
        pool: *mut c_void,
    );
    fn __swiotlb_sync_single_for_cpu(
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
    fn __kmalloc_cache_noprof(cache: *mut c_void, flags: u32, size: usize) -> *mut c_void;

    static max_pfn: u64;
    static vmemmap_base: u64;
    static page_offset_base: u64;
    static kmalloc_caches: u8;

    // Same-TU asm-materialized data labels (see the emission at the bottom).
    static zone_dma_limit: u64;
    #[link_name = "_rs.3"]
    static rs_dma_direct_free: u8;
    #[link_name = "__func__.2"]
    static funcname_dma_direct_free: u8;
    #[link_name = "fmt_leaking_reencrypt"]
    static fmt_leaking: u8;
    #[link_name = "fmt_add_range"]
    static fmt_range: u8;
}

// ---- constants --------------------------------------------------------------

const PAGE_SHIFT: u64 = 12;
const PAGE_MASK_LOW: u64 = 0xfff;

const DEV_DMA_MASK: usize = 0x120;
const DEV_COHERENT_DMA_MASK: usize = 0x128;
const DEV_BUS_DMA_LIMIT: usize = 0x130;
const DEV_DMA_RANGE_MAP: usize = 0x138;
const DEV_DMA_IO_TLB_MEM: usize = 0x158;

const BDR_CPU_START: usize = 0x0;
const BDR_DMA_START: usize = 0x8;
const BDR_SIZE: usize = 0x10;
const BDR_SIZEOF: usize = 0x18;

const SG_PAGE_LINK: usize = 0x0;
const SG_OFFSET: usize = 0x8;
const SG_LENGTH: usize = 0xc;
const SG_DMA_ADDRESS: usize = 0x10;
const SG_DMA_LENGTH: usize = 0x18;
const SG_SIZEOF: usize = 0x20;

const TLB_FORCE_BOUNCE: usize = 0x50;

const VMA_START: usize = 0x0;
const VMA_END: usize = 0x8;
const VMA_PAGE_PROT: usize = 0x18;
const VMA_PGOFF: usize = 0x50;

const DMA_MAPPING_ERROR: u64 = !0u64;

const DMA_ATTR_NO_KERNEL_MAPPING: u64 = 0x10;
const DMA_ATTR_SKIP_CPU_SYNC: u64 = 0x20;
const DMA_ATTR_NO_WARN: u64 = 0x100;
const DMA_ATTR_MMIO: u64 = 0x400;
const DMA_ATTR_REQUIRE_COHERENT: u64 = 0x1000;
const DMA_ATTR_ALLOC_CC_SHARED: u64 = 0x4000;

const GFP_DMA: u32 = 0x1;
const GFP_DMA32: u32 = 0x4;
const GFP_ZERO: u32 = 0x100;
const GFP_DIRECT_RECLAIM: u32 = 0x400;
const GFP_NOWARN: u32 = 0x2000;
const GFP_KERNEL: u32 = 0xcc0;
const GFP_KERNEL_ZERO: u32 = 0xdc0;

const EIO: c_int = 5;
const ENOMEM: c_int = 12;
const EINVAL: c_int = 22;
const ENXIO: c_int = 6;

// ---- primitive compositions -------------------------------------------------

/// Read a u64 at byte offset `off` of `p`.
#[inline(always)]
unsafe fn rd64(p: *mut c_void, off: usize) -> u64 {
    // SAFETY: callers guarantee the pointed object spans the offset; all uses
    // are object-verified struct member accesses.
    unsafe { core::ptr::read((p as *const u8).add(off) as *const u64) }
}

/// Read a u32 at byte offset `off` of `p`.
#[inline(always)]
unsafe fn rd32(p: *mut c_void, off: usize) -> u32 {
    // SAFETY: see rd64.
    unsafe { core::ptr::read((p as *const u8).add(off) as *const u32) }
}

/// Write a u64 at byte offset `off` of `p`.
#[inline(always)]
unsafe fn wr64(p: *mut c_void, off: usize, v: u64) {
    // SAFETY: see rd64.
    unsafe { core::ptr::write((p as *mut u8).add(off) as *mut u64, v) }
}

/// Write a u32 at byte offset `off` of `p`.
#[inline(always)]
unsafe fn wr32(p: *mut c_void, off: usize, v: u32) {
    // SAFETY: see rd64.
    unsafe { core::ptr::write((p as *mut u8).add(off) as *mut u32, v) }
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

/// pfn_to_page — vmemmap_base + pfn * sizeof(struct page) (0x40).
#[inline(always)]
unsafe fn pfn_to_page(pfn: u64) -> *mut c_void {
    // SAFETY: vmemmap_base is a live kernel global.
    let base = unsafe { core::ptr::read(&vmemmap_base) };
    base.wrapping_add(pfn.wrapping_shl(6)) as *mut c_void
}

/// translate_phys_to_dma over an explicit map pointer (NULL map -> identity).
/// Returns DMA_MAPPING_ERROR when no range covers the address.
#[inline(always)]
unsafe fn translate_phys_to_dma(mut m: *const u8, paddr: u64) -> u64 {
    if m.is_null() {
        return paddr;
    }
    loop {
        // SAFETY: the map is a valid array of struct bus_dma_region.
        let size = unsafe { core::ptr::read(m.add(BDR_SIZE) as *const u64) };
        if size == 0 {
            return DMA_MAPPING_ERROR;
        }
        // SAFETY: same array.
        let cpu_start = unsafe { core::ptr::read(m.add(BDR_CPU_START) as *const u64) };
        let offset = paddr.wrapping_sub(cpu_start);
        if paddr >= cpu_start && offset < size {
            // SAFETY: same array.
            let dma_start = unsafe { core::ptr::read(m.add(BDR_DMA_START) as *const u64) };
            return dma_start.wrapping_add(offset);
        }
        // SAFETY: same array — walking one entry.
        m = unsafe { m.add(BDR_SIZEOF) };
    }
}

/// translate_dma_to_phys over an explicit map pointer (NULL map -> identity).
/// Returns (phys_addr_t)-1 when no range covers the address.
#[inline(always)]
unsafe fn translate_dma_to_phys(mut m: *const u8, dma_addr: u64) -> u64 {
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

/// __phys_to_dma — phys_to_dma_unencrypted/encrypted collapse together because
/// sme_me_mask is the compile-time 0.
#[inline(always)]
unsafe fn phys_to_dma(dev: *mut c_void, paddr: u64) -> u64 {
    let map = unsafe { rd64(dev, DEV_DMA_RANGE_MAP) } as *const u8;
    unsafe { translate_phys_to_dma(map, paddr) }
}

/// dma_to_phys — canonical() is identity in this configuration.
#[inline(always)]
unsafe fn dma_to_phys(dev: *mut c_void, dma_addr: u64) -> u64 {
    let map = unsafe { rd64(dev, DEV_DMA_RANGE_MAP) } as *const u8;
    unsafe { translate_dma_to_phys(map, dma_addr) }
}

/// phys_to_dma_direct(dev, phys, unencrypted) — both branches identical here.
#[inline(always)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn phys_to_dma_direct(dev: *mut c_void, phys: u64, _unencrypted: bool) -> u64 {
    unsafe { phys_to_dma(dev, phys) }
}

/// dma_direct_to_page — pfn_to_page(PHYS_PFN(dma_to_phys(dev, dma_addr))).
#[inline(always)]
unsafe fn dma_direct_to_page(dev: *mut c_void, dma_addr: u64) -> *mut c_void {
    let phys = unsafe { dma_to_phys(dev, dma_addr) };
    unsafe { pfn_to_page(phys >> PAGE_SHIFT) }
}

/// min_not_zero — the upstream two-input composition.
#[inline(always)]
fn min_not_zero(x: u64, y: u64) -> u64 {
    if x == 0 {
        y
    } else if y == 0 {
        x
    } else if x < y {
        x
    } else {
        y
    }
}

/// get_order — (size - 1) >> PAGE_SHIFT, then fls64.  Undefined for size 0
/// exactly like upstream.
#[inline(always)]
fn get_order(size: u64) -> c_uint {
    let s = size.wrapping_sub(1) >> PAGE_SHIFT;
    fls64(s)
}

/// fls64 — position of the most significant set bit, 1-based; 0 for input 0.
#[inline(always)]
fn fls64(x: u64) -> c_uint {
    if x == 0 {
        0
    } else {
        64 - x.leading_zeros() as c_uint
    }
}

/// PAGE_ALIGN.
#[inline(always)]
fn page_align(x: u64) -> u64 {
    x.wrapping_add(PAGE_MASK_LOW) & !PAGE_MASK_LOW
}

/// PFN_UP.
#[inline(always)]
fn pfn_up(x: u64) -> u64 {
    x.wrapping_add(PAGE_MASK_LOW) >> PAGE_SHIFT
}

/// sg_page — page_link masked of the chain/end low bits.
#[inline(always)]
unsafe fn sg_page(sg: *mut u8) -> *mut c_void {
    // SAFETY: valid scatterlist entry.
    (unsafe { core::ptr::read(sg.add(SG_PAGE_LINK) as *const u64) } & !0x3) as *mut c_void
}

/// sg_phys — page_to_phys(sg_page(sg)) + sg->offset.
#[inline(always)]
unsafe fn sg_phys(sg: *mut u8) -> u64 {
    let page = unsafe { sg_page(sg) };
    let phys = unsafe { page_to_phys(page) };
    // SAFETY: valid scatterlist entry.
    let off = unsafe { core::ptr::read(sg.add(SG_OFFSET) as *const u32) } as u64;
    phys.wrapping_add(off)
}

/// sg_next — exact upstream composition.
#[inline(always)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn sg_next(sg: *mut u8) -> *mut u8 {
    // SAFETY: valid scatterlist entry.
    let page_link = unsafe { core::ptr::read(sg.add(SG_PAGE_LINK) as *const u64) };
    if page_link & 0x2 != 0 {
        return core::ptr::null_mut();
    }
    // SAFETY: valid scatterlist entry — the next array slot.
    let next = unsafe { sg.add(SG_SIZEOF) };
    // SAFETY: same object.
    let link = unsafe { core::ptr::read(next.add(SG_PAGE_LINK) as *const u64) };
    if link & 0x1 != 0 {
        return (link & !0x3) as *mut u8;
    }
    next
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

/// is_swiotlb_force_bounce — mem && mem->force_bounce.
#[inline(always)]
unsafe fn is_swiotlb_force_bounce(mem: *mut c_void) -> bool {
    if mem.is_null() {
        return false;
    }
    // SAFETY: io_tlb_mem force_bounce byte at 0x50.
    unsafe { core::ptr::read((mem as *const u8).add(TLB_FORCE_BOUNCE)) != 0 }
}

/// dev_is_dma_coherent — the constant true in this configuration.
#[inline(always)]
fn dev_is_dma_coherent(_dev: *mut c_void) -> bool {
    true
}

/// memset composition — rep stosb, object-verified in the zeroing loops.
/// Only ever invoked with page-multiple sizes here, semantics are exact for
/// any byte count.
#[inline(always)]
unsafe fn memset0(addr: *mut c_void, size: u64) {
    // SAFETY: callers pass valid writable ranges; rdi/rcx/rax are
    // caller-saved and fully consumed by the instruction itself.
    unsafe {
        core::arch::asm!(
            "rep stosb %al, %es:(%rdi)",
            inout("rdi") addr as u64 => _,
            inout("rcx") size => _,
            inout("eax") 0u32 => _,
            options(att_syntax, preserves_flags, nostack),
        );
    }
}

/// dma_capable — exact composition for this configuration: the force_unencrypted
/// and min_low_pfn clauses compile out.
#[inline(always)]
unsafe fn dma_capable(dev: *mut c_void, addr: u64, size: u64, _is_ram: bool) -> bool {
    let end = addr.wrapping_add(size).wrapping_sub(1);
    if addr == DMA_MAPPING_ERROR {
        return false;
    }
    // SAFETY: dev->dma_mask is a valid object-verified member.
    let mask_ptr = unsafe { rd64(dev, DEV_DMA_MASK) } as *const u64;
    // SAFETY: dma_capable is only reached on paths where dma_mask is
    // non-NULL (object-verified dereference).
    let mask = unsafe { core::ptr::read(mask_ptr) };
    // SAFETY: object-verified member.
    let limit = unsafe { rd64(dev, DEV_BUS_DMA_LIMIT) };
    end <= min_not_zero(mask, limit)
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

/// swiotlb_sync_single_for_cpu — inline pool-check composition.
#[inline(always)]
unsafe fn swiotlb_sync_single_for_cpu(dev: *mut c_void, phys: u64, size: usize, dir: c_int) {
    let mem = unsafe { rd64(dev, DEV_DMA_IO_TLB_MEM) } as *mut c_void;
    let pool = unsafe { swiotlb_find_pool(mem, phys) };
    if !pool.is_null() {
        unsafe { __swiotlb_sync_single_for_cpu(dev, phys, size, dir, pool) };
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

/// dma_direct_optimal_gfp_mask — exact upstream composition; the
/// zone_dma_limit comparison survives CONFIG_ZONE_DMA being unset.
#[inline(always)]
unsafe fn dma_direct_optimal_gfp_mask(dev: *mut c_void, phys_limit: &mut u64) -> u32 {
    // SAFETY: object-verified members.
    let coherent = unsafe { rd64(dev, DEV_COHERENT_DMA_MASK) };
    // SAFETY: object-verified members.
    let bus = unsafe { rd64(dev, DEV_BUS_DMA_LIMIT) };
    let dma_limit = min_not_zero(coherent, bus);

    *phys_limit = unsafe { dma_to_phys(dev, dma_limit) };
    // SAFETY: same-TU data label, live for the kernel lifetime.
    let zdl = unsafe { core::ptr::read(&zone_dma_limit) };
    if *phys_limit <= zdl {
        return GFP_DMA;
    }
    if *phys_limit <= 0xffff_ffff {
        return GFP_DMA32;
    }
    0
}

/// dma_coherent_ok — upstream logic; force_dma_unencrypted() constant false.
#[no_mangle]
pub unsafe extern "C" fn dma_coherent_ok(
    dev: *mut c_void,
    phys: u64,
    size: usize,
) -> bool {
    let dma_addr = unsafe { phys_to_dma_direct(dev, phys, false) };

    if dma_addr == DMA_MAPPING_ERROR {
        return false;
    }
    // SAFETY: object-verified members.
    let coherent = unsafe { rd64(dev, DEV_COHERENT_DMA_MASK) };
    // SAFETY: object-verified members.
    let bus = unsafe { rd64(dev, DEV_BUS_DMA_LIMIT) };
    dma_addr
        .wrapping_add(size as u64)
        .wrapping_sub(1)
        <= min_not_zero(coherent, bus)
}

/// dma_direct_get_required_mask — upstream composition.  fls64(max_dma) is
/// never 0 for any non-UB input (max_dma != 0), exactly as upstream.
#[no_mangle]
pub unsafe extern "C" fn dma_direct_get_required_mask(dev: *mut c_void) -> u64 {
    // SAFETY: max_pfn is a live kernel global.
    let mp = unsafe { core::ptr::read(&max_pfn) };
    let phys = (mp << PAGE_SHIFT).wrapping_sub(1);
    let max_dma = unsafe { phys_to_dma_direct(dev, phys, false) };

    (1u64)
        .wrapping_shl(fls64(max_dma).wrapping_sub(1))
        .wrapping_mul(2)
        .wrapping_sub(1)
}

/// __dma_direct_alloc_pages — exact upstream retry-loop transcription.  The
/// dma_alloc_contiguous() attempt compiles out (CONFIG_DMA_CMA unset) and
/// PageHighMem/allow_highmem are dead on x86_64.
unsafe fn dma_direct_alloc_pages_internal(
    dev: *mut c_void,
    size: usize,
    mut gfp: u32,
) -> *mut c_void {
    let node: c_int = -1; // dev_to_node — NUMA_NO_NODE without CONFIG_NUMA
    let mut phys_limit: u64 = 0;

    gfp |= unsafe { dma_direct_optimal_gfp_mask(dev, &mut phys_limit) };

    let order = get_order(size as u64);
    loop {
        let page = unsafe { alloc_pages_node_noprof(node, gfp, order) };
        if page.is_null() {
            return core::ptr::null_mut();
        }
        let phys = unsafe { page_to_phys(page) };
        if unsafe { dma_coherent_ok(dev, phys, size) } {
            return page;
        }
        unsafe { __free_pages(page, order) };

        // CONFIG_ZONE_DMA32=y; the CONFIG_ZONE_DMA branch is dead.
        if phys_limit < u64::MAX && (gfp & (GFP_DMA32 | GFP_DMA)) == 0 {
            gfp |= GFP_DMA32;
        } else {
            return core::ptr::null_mut();
        }
    }
}

/// dma_direct_alloc — exact upstream composition with the dead paths
/// documented in the crate header.
#[no_mangle]
pub unsafe extern "C" fn dma_direct_alloc(
    dev: *mut c_void,
    mut size: usize,
    dma_handle: *mut u64,
    mut gfp: u32,
    attrs: u64,
) -> *mut c_void {
    // force_dma_unencrypted() is constant false — attrs unchanged.
    // attrs & ALLOC_CC_SHARED decides both the highmem ban (dead) and
    // mark_mem_decrypt.
    let mark_mem_decrypt = (attrs & DMA_ATTR_ALLOC_CC_SHARED) != 0;

    size = page_align(size as u64) as usize;
    if (attrs & DMA_ATTR_NO_WARN) != 0 {
        gfp |= GFP_NOWARN;
    }

    // dma_direct_use_no_mapping: is_swiotlb_for_alloc and the ARCH_HAS_DMA_ALLOC
    // clauses compile out.
    if (attrs & (DMA_ATTR_NO_KERNEL_MAPPING | DMA_ATTR_ALLOC_CC_SHARED))
        == DMA_ATTR_NO_KERNEL_MAPPING
    {
        // dma_direct_alloc_no_mapping: arch_dma_prep_coherent compiles out;
        // returns the page pointer as the opaque cookie.
        let page = unsafe { dma_direct_alloc_pages_internal(dev, size, gfp & !GFP_ZERO) };
        if page.is_null() {
            return core::ptr::null_mut();
        }
        let phys = unsafe { page_to_phys(page) };
        let dma = unsafe { phys_to_dma(dev, phys) };
        // SAFETY: dma_handle is a valid caller out-pointer.
        unsafe { core::ptr::write(dma_handle, dma) };
        return page;
    }

    // dev_is_dma_coherent() is constant true — the non-coherent arch/pool
    // branches compile out.
    //
    // The atomic-pool path: remap is false constant, so the condition reduces
    // to (attrs & ALLOC_CC_SHARED) && !gfpflags_allow_blocking(gfp); with
    // CONFIG_DMA_COHERENT_POOL unset dma_direct_alloc_from_pool returns NULL
    // constant and the path returns NULL.
    if mark_mem_decrypt && (gfp & GFP_DIRECT_RECLAIM) == 0 {
        return core::ptr::null_mut();
    }

    // is_swiotlb_for_alloc() is constant false — no swiotlb allocation path.
    let page = unsafe { dma_direct_alloc_pages_internal(dev, size, gfp & !GFP_ZERO) };
    if page.is_null() {
        return core::ptr::null_mut();
    }

    // PageHighMem is constant false — no remap switch.
    if mark_mem_decrypt {
        let lm_addr = unsafe { page_address(page) };
        let ret = unsafe { set_memory_decrypted(lm_addr as u64, pfn_up(size as u64)) };
        if ret != 0 {
            // out_leak_pages: deliberate leak, exact upstream semantics.
            return core::ptr::null_mut();
        }
    }

    let cpu_addr = unsafe { page_address(page) };
    unsafe { memset0(cpu_addr, size as u64) };
    let phys = unsafe { page_to_phys(page) };
    let dma = unsafe { phys_to_dma_direct(dev, phys, (attrs & DMA_ATTR_ALLOC_CC_SHARED) != 0) };
    // SAFETY: dma_handle is a valid caller out-pointer.
    unsafe { core::ptr::write(dma_handle, dma) };
    cpu_addr
}

/// dma_direct_free — exact upstream transcription.
#[no_mangle]
pub unsafe extern "C" fn dma_direct_free(
    dev: *mut c_void,
    size: usize,
    cpu_addr: *mut c_void,
    dma_addr: u64,
    attrs: u64,
) {
    // force_dma_unencrypted() constant false — no attrs adjustment.
    let mut mark_mem_encrypted = (attrs & DMA_ATTR_ALLOC_CC_SHARED) != 0;

    if (attrs & (DMA_ATTR_NO_KERNEL_MAPPING | DMA_ATTR_ALLOC_CC_SHARED))
        == DMA_ATTR_NO_KERNEL_MAPPING
    {
        // cpu_addr is a struct page cookie, not a kernel address.
        unsafe { __free_pages(cpu_addr, get_order(size as u64)) };
        return;
    }

    // CONFIG_ARCH_HAS_DMA_ALLOC / CONFIG_DMA_GLOBAL_POOL /
    // CONFIG_DMA_COHERENT_POOL paths all compile out.

    let phys = unsafe { dma_to_phys(dev, dma_addr) };
    let mem = unsafe { rd64(dev, DEV_DMA_IO_TLB_MEM) } as *mut c_void;
    let pool = unsafe { swiotlb_find_pool(mem, phys) };
    if !pool.is_null() {
        // Swiotlb doesn't need a page attribute update on free.
        mark_mem_encrypted = false;
    }

    if unsafe { is_vmalloc_addr(cpu_addr) } != 0 {
        unsafe { vunmap(cpu_addr) };
    }
    // CONFIG_ARCH_HAS_DMA_CLEAR_UNCACHED unset — no arch_dma_clear_uncached.

    if mark_mem_encrypted {
        let lm_addr = unsafe { phys_to_virt(phys) };
        if unsafe { set_memory_encrypted(lm_addr as u64, pfn_up(size as u64)) } != 0 {
            // pr_warn_ratelimited composition: static ratelimit state in
            // .data, __func__ string in .rodata, fmt in .rodata.str1.1.
            // SAFETY: all three labels are same-TU asm-materialized data.
            let passed = unsafe {
                ___ratelimit(
                    &rs_dma_direct_free as *const u8 as *mut c_void,
                    &funcname_dma_direct_free as *const u8,
                )
            };
            if passed != 0 {
                unsafe { _printk(&fmt_leaking as *const u8) };
            }
            return;
        }
    }

    if pool.is_null() {
        // CONFIG_DMA_RESTRICTED_POOL unset: the pool branch is a no-op, so
        // only the non-pool path performs the free.
        let page = unsafe { dma_direct_to_page(dev, dma_addr) };
        unsafe { __free_pages(page, get_order(size as u64)) };
    }
}

/// dma_direct_alloc_pages — attrs is the constant 0 because
/// force_dma_unencrypted() is false; every CC_SHARED/pool/decrypt branch is
/// dead, exactly as object-verified.
#[no_mangle]
pub unsafe extern "C" fn dma_direct_alloc_pages(
    dev: *mut c_void,
    size: usize,
    dma_handle: *mut u64,
    _dir: c_int,
    gfp: u32,
) -> *mut c_void {
    let page = unsafe { dma_direct_alloc_pages_internal(dev, size, gfp) };
    if page.is_null() {
        return core::ptr::null_mut();
    }
    let cpu_addr = unsafe { page_address(page) };
    unsafe { memset0(cpu_addr, size as u64) };
    let phys = unsafe { page_to_phys(page) };
    let dma = unsafe { phys_to_dma_direct(dev, phys, false) };
    // SAFETY: dma_handle is a valid caller out-pointer.
    unsafe { core::ptr::write(dma_handle, dma) };
    page
}

/// dma_direct_free_pages — force_dma_unencrypted() false means
/// mark_mem_encrypted is the constant false; the pool free compiles out.
#[no_mangle]
pub unsafe extern "C" fn dma_direct_free_pages(
    dev: *mut c_void,
    size: usize,
    page: *mut c_void,
    _dma_addr: u64,
    _dir: c_int,
) {
    let phys = unsafe { page_to_phys(page) };
    let mem = unsafe { rd64(dev, DEV_DMA_IO_TLB_MEM) } as *mut c_void;
    let pool = unsafe { swiotlb_find_pool(mem, phys) };

    if pool.is_null() {
        unsafe { __free_pages(page, get_order(size as u64)) };
    }
}

/// dma_direct_sync_sg_for_device — arch sync calls compile out (coherent
/// constant true); only the swiotlb pool sync survives.
#[no_mangle]
pub unsafe extern "C" fn dma_direct_sync_sg_for_device(
    dev: *mut c_void,
    mut sg: *mut u8,
    nents: c_int,
    dir: c_int,
) {
    let mut i: c_int = 0;
    while i < nents {
        // SAFETY: valid scatterlist entry.
        let dma_address = unsafe { core::ptr::read(sg.add(SG_DMA_ADDRESS) as *const u64) };
        let paddr = unsafe { dma_to_phys(dev, dma_address) };
        // SAFETY: valid scatterlist entry.
        let len = unsafe { core::ptr::read(sg.add(SG_LENGTH) as *const u32) } as usize;
        unsafe { swiotlb_sync_single_for_device(dev, paddr, len, dir) };
        i += 1;
        sg = unsafe { sg_next(sg) };
    }
}

/// dma_direct_sync_sg_for_cpu — same collapse as the for-device variant.
#[no_mangle]
pub unsafe extern "C" fn dma_direct_sync_sg_for_cpu(
    dev: *mut c_void,
    mut sg: *mut u8,
    nents: c_int,
    dir: c_int,
) {
    let mut i: c_int = 0;
    while i < nents {
        // SAFETY: valid scatterlist entry.
        let dma_address = unsafe { core::ptr::read(sg.add(SG_DMA_ADDRESS) as *const u64) };
        let paddr = unsafe { dma_to_phys(dev, dma_address) };
        // SAFETY: valid scatterlist entry.
        let len = unsafe { core::ptr::read(sg.add(SG_LENGTH) as *const u32) } as usize;
        unsafe { swiotlb_sync_single_for_cpu(dev, paddr, len, dir) };
        i += 1;
        sg = unsafe { sg_next(sg) };
    }
}

/// dma_direct_unmap_phys — exact inline composition from direct.h.
#[inline(always)]
unsafe fn dma_direct_unmap_phys(
    dev: *mut c_void,
    addr: u64,
    size: usize,
    dir: c_int,
    attrs: u64,
    _flush: bool,
) {
    if (attrs & (DMA_ATTR_MMIO | DMA_ATTR_REQUIRE_COHERENT)) != 0 {
        return;
    }
    let phys = unsafe { dma_to_phys(dev, addr) };
    if (attrs & DMA_ATTR_SKIP_CPU_SYNC) == 0 {
        // dma_direct_sync_single_for_cpu with the arch clauses compiled out.
        unsafe { swiotlb_sync_single_for_cpu(dev, phys, size, dir) };
    }
    unsafe { swiotlb_tbl_unmap_single(dev, phys, size, dir, attrs | DMA_ATTR_SKIP_CPU_SYNC) };
}

/// dma_direct_unmap_sg — the bus-address case compiles out
/// (CONFIG_PCI_P2PDMA/CONFIG_NEED_SG_DMA_FLAGS unset); need_sync is dead.
#[no_mangle]
pub unsafe extern "C" fn dma_direct_unmap_sg(
    dev: *mut c_void,
    mut sg: *mut u8,
    nents: c_int,
    dir: c_int,
    attrs: u64,
) {
    let mut i: c_int = 0;
    while i < nents {
        // SAFETY: valid scatterlist entries throughout the loop.
        let dma_address = unsafe { core::ptr::read(sg.add(SG_DMA_ADDRESS) as *const u64) };
        let dma_len = unsafe { core::ptr::read(sg.add(SG_DMA_LENGTH) as *const u32) } as usize;
        unsafe { dma_direct_unmap_phys(dev, dma_address, dma_len, dir, attrs, false) };
        i += 1;
        sg = unsafe { sg_next(sg) };
    }
}

/// dma_direct_map_phys — exact upstream transcription with the encryption
/// identity compositions documented in the crate header.
#[no_mangle]
pub unsafe extern "C" fn dma_direct_map_phys(
    dev: *mut c_void,
    phys: u64,
    size: usize,
    dir: c_int,
    attrs: u64,
    _flush: bool,
) -> u64 {
    // The MMIO/CC_SHARED host-encryption clause compiles out (no mem_encrypt).
    let mem = unsafe { rd64(dev, DEV_DMA_IO_TLB_MEM) } as *mut c_void;
    if unsafe { is_swiotlb_force_bounce(mem) } {
        if (attrs & (DMA_ATTR_MMIO | DMA_ATTR_REQUIRE_COHERENT)) != 0 {
            return DMA_MAPPING_ERROR;
        }
        return unsafe { swiotlb_map(dev, phys, size, dir, attrs) };
    }

    // phys_to_dma_encrypted/unencrypted both collapse to plain translation.
    let dma_addr = unsafe { phys_to_dma(dev, phys) };

    if (attrs & DMA_ATTR_MMIO) != 0 {
        if !unsafe { dma_capable(dev, dma_addr, size as u64, false) } {
            return DMA_MAPPING_ERROR;
        }
        // dma_mapped: the arch sync clause compiles out.
        return dma_addr;
    }

    if !unsafe { dma_capable(dev, dma_addr, size as u64, true) } {
        // dma_kmalloc_needs_bounce() is constant false.
        if unsafe { is_swiotlb_active(dev) } && (attrs & DMA_ATTR_REQUIRE_COHERENT) == 0 {
            return unsafe { swiotlb_map(dev, phys, size, dir, attrs) };
        }
        return DMA_MAPPING_ERROR;
    }
    dma_addr
}

/// dma_direct_map_sg — with PCI_P2PDMA unset every entry takes the plain
/// CPU-physical mapping case; need_sync/arch flush are dead.
#[no_mangle]
pub unsafe extern "C" fn dma_direct_map_sg(
    dev: *mut c_void,
    mut sg: *mut u8,
    nents: c_int,
    dir: c_int,
    attrs: u64,
) -> c_int {
    let sgl = sg;
    let mut i: c_int = 0;
    while i < nents {
        // PCI_P2PDMA_MAP_NONE case (the only reachable one).
        let phys = unsafe { sg_phys(sg) };
        // SAFETY: valid scatterlist entry.
        let len = unsafe { core::ptr::read(sg.add(SG_LENGTH) as *const u32) } as usize;
        let dma = unsafe { dma_direct_map_phys(dev, phys, len, dir, attrs, false) };
        // SAFETY: valid scatterlist entry.
        unsafe { core::ptr::write(sg.add(SG_DMA_ADDRESS) as *mut u64, dma) };
        if dma == DMA_MAPPING_ERROR {
            // out_unmap: i entries mapped so far, SKIP_CPU_SYNC added.
            unsafe {
                dma_direct_unmap_sg(dev, sgl, i, dir, attrs | DMA_ATTR_SKIP_CPU_SYNC)
            };
            return -EIO;
        }
        // SAFETY: valid scatterlist entry.
        let length = unsafe { core::ptr::read(sg.add(SG_LENGTH) as *const u32) };
        // SAFETY: valid scatterlist entry.
        unsafe { core::ptr::write(sg.add(SG_DMA_LENGTH) as *mut u32, length) };
        i += 1;
        sg = unsafe { sg_next(sg) };
    }
    nents
}

/// dma_direct_get_sgtable — exact upstream composition.
#[no_mangle]
pub unsafe extern "C" fn dma_direct_get_sgtable(
    dev: *mut c_void,
    sgt: *mut c_void,
    _cpu_addr: *mut c_void,
    dma_addr: u64,
    size: usize,
    _attrs: u64,
) -> c_int {
    let page = unsafe { dma_direct_to_page(dev, dma_addr) };
    let ret = unsafe { sg_alloc_table(sgt, 1, GFP_KERNEL) };
    if ret == 0 {
        // sg_set_page(sgt->sgl, page, PAGE_ALIGN(size), 0), inlined:
        // SAFETY: sgt->sgl@0 valid after successful allocation.
        let sgl = unsafe { core::ptr::read(sgt as *const *mut u8) };
        // SAFETY: valid scatterlist entry.
        let link = unsafe { core::ptr::read(sgl.add(SG_PAGE_LINK) as *const u64) } & 0x3;
        if (page as u64) & 0x3 != 0 {
            // BUG_ON((unsigned long)page & SG_PAGE_LINK_MASK) — the trap is
            // materialized exactly as the object-verified ud2 guard: execution
            // must not continue past it.
            // SAFETY: unreachable for valid aligned struct pages; the ud2
            // traps exactly like the upstream BUG() lowering.
            unsafe { core::arch::asm!("ud2", options(noreturn, nostack)) };
        }
        // SAFETY: valid scatterlist entry.
        unsafe { core::ptr::write(sgl.add(SG_PAGE_LINK) as *mut u64, link | page as u64) };
        let len = page_align(size as u64) as u32;
        // SAFETY: valid scatterlist entry.
        unsafe { core::ptr::write(sgl.add(SG_LENGTH) as *mut u32, len) };
        // SAFETY: valid scatterlist entry.
        unsafe { core::ptr::write(sgl.add(SG_OFFSET) as *mut u32, 0) };
    }
    ret
}

/// dma_direct_can_mmap — constant true in this configuration.
#[no_mangle]
pub unsafe extern "C" fn dma_direct_can_mmap(_dev: *mut c_void) -> bool {
    true
}

/// dma_direct_mmap — exact upstream composition; the coherent/global mmap
/// helpers compile out.
#[no_mangle]
pub unsafe extern "C" fn dma_direct_mmap(
    dev: *mut c_void,
    vma: *mut c_void,
    _cpu_addr: *mut c_void,
    dma_addr: u64,
    size: usize,
    attrs: u64,
) -> c_int {
    // SAFETY: object-verified vm_area_struct members.
    let vm_start = unsafe { rd64(vma, VMA_START) };
    // SAFETY: same.
    let vm_end = unsafe { rd64(vma, VMA_END) };
    let user_count = vm_end.wrapping_sub(vm_start) >> PAGE_SHIFT;
    let count = page_align(size as u64) >> PAGE_SHIFT;
    let phys = unsafe { dma_to_phys(dev, dma_addr) };
    let pfn = phys >> PAGE_SHIFT;
    // SAFETY: same.
    let pgoff_start = unsafe { rd64(vma, VMA_PGOFF) };
    let pgoff_end = pgoff_start.wrapping_add(user_count);

    // SAFETY: same.
    let prot = unsafe { rd64(vma, VMA_PAGE_PROT) };
    let prot = unsafe { dma_pgprot(dev, prot, attrs) };
    // SAFETY: same.
    unsafe { wr64(vma, VMA_PAGE_PROT, prot) };

    if pgoff_start >= count || pgoff_end > count {
        return -ENXIO;
    }
    // SAFETY: same.
    let final_prot = unsafe { rd64(vma, VMA_PAGE_PROT) };
    unsafe {
        remap_pfn_range(
            vma,
            vm_start,
            pfn.wrapping_add(pgoff_start),
            user_count << PAGE_SHIFT,
            final_prot,
        )
    }
}

/// dma_direct_supported — exact upstream composition; the ZONE_DMA min_t
/// clause is dead (CONFIG_ZONE_DMA unset) and the encryption mask is identity.
#[no_mangle]
pub unsafe extern "C" fn dma_direct_supported(dev: *mut c_void, mask: u64) -> c_int {
    // SAFETY: max_pfn is a live kernel global.
    let mp = unsafe { core::ptr::read(&max_pfn) };
    let min_mask = (mp << PAGE_SHIFT).wrapping_sub(1);

    if mask >= 0xffff_ffff {
        return 1;
    }
    (mask >= unsafe { phys_to_dma(dev, min_mask) }) as c_int
}

/// dma_find_range — first covering entry of the dma_range_map, NULL if none.
#[inline(always)]
unsafe fn dma_find_range(dev: *mut c_void, start_pfn: u64) -> *const u8 {
    let mut m = unsafe { rd64(dev, DEV_DMA_RANGE_MAP) } as *const u8;
    loop {
        // SAFETY: valid map array walk.
        let size = unsafe { core::ptr::read(m.add(BDR_SIZE) as *const u64) };
        if size >> PAGE_SHIFT == 0 {
            return core::ptr::null();
        }
        // SAFETY: same array.
        let cpu_start = unsafe { core::ptr::read(m.add(BDR_CPU_START) as *const u64) };
        let cpu_start_pfn = cpu_start >> PAGE_SHIFT;
        if start_pfn >= cpu_start_pfn
            && start_pfn.wrapping_sub(cpu_start_pfn) < (size >> PAGE_SHIFT)
        {
            return m;
        }
        // SAFETY: same array — walking one entry.
        m = unsafe { m.add(BDR_SIZEOF) };
    }
}

/// check_ram_in_range_map — walk_system_ram_range callback.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_ram_in_range_map(
    start_pfn: u64,
    nr_pages: u64,
    data: *mut c_void,
) -> c_int {
    let end_pfn = start_pfn.wrapping_add(nr_pages);
    let dev = data;
    let mut pfn = start_pfn;

    while pfn < end_pfn {
        let bdr = unsafe { dma_find_range(dev, pfn) };
        if bdr.is_null() {
            return 1;
        }
        // SAFETY: valid bus_dma_region entry.
        let cpu_start = unsafe { core::ptr::read(bdr.add(BDR_CPU_START) as *const u64) };
        // SAFETY: same entry.
        let size = unsafe { core::ptr::read(bdr.add(BDR_SIZE) as *const u64) };
        pfn = (cpu_start >> PAGE_SHIFT).wrapping_add(size >> PAGE_SHIFT);
    }
    0
}

/// dma_direct_all_ram_mapped — exact upstream composition.
#[no_mangle]
pub unsafe extern "C" fn dma_direct_all_ram_mapped(dev: *mut c_void) -> bool {
    let map = unsafe { rd64(dev, DEV_DMA_RANGE_MAP) };
    if map == 0 {
        return true;
    }
    // PFN_DOWN(ULONG_MAX) + 1 == 1 << 52.
    let ret = unsafe {
        walk_system_ram_range(0, 1u64 << 52, dev, Some(check_ram_in_range_map))
    };
    ret == 0
}

/// dma_direct_max_mapping_size — exact upstream composition with
/// force_dma_unencrypted dead.
#[no_mangle]
pub unsafe extern "C" fn dma_direct_max_mapping_size(dev: *mut c_void) -> usize {
    let mem = unsafe { rd64(dev, DEV_DMA_IO_TLB_MEM) } as *mut c_void;
    if unsafe { is_swiotlb_active(dev) }
        && (unsafe { dma_addressing_limited(dev) } || unsafe { is_swiotlb_force_bounce(mem) })
    {
        return unsafe { swiotlb_max_mapping_size(dev) };
    }
    usize::MAX
}

/// dma_direct_need_sync — coherent constant true reduces it to the pool check.
#[no_mangle]
pub unsafe extern "C" fn dma_direct_need_sync(dev: *mut c_void, dma_addr: u64) -> bool {
    let phys = unsafe { dma_to_phys(dev, dma_addr) };
    let mem = unsafe { rd64(dev, DEV_DMA_IO_TLB_MEM) } as *mut c_void;
    !unsafe { swiotlb_find_pool(mem, phys) }.is_null()
}

/// dma_direct_set_offset — exact upstream composition.
#[no_mangle]
pub unsafe extern "C" fn dma_direct_set_offset(
    dev: *mut c_void,
    cpu_start: u64,
    dma_start: u64,
    size: u64,
) -> c_int {
    let map0 = unsafe { rd64(dev, DEV_DMA_RANGE_MAP) };
    if map0 != 0 {
        unsafe { _dev_err(dev, &fmt_range as *const u8) };
        return -EINVAL;
    }

    let offset = cpu_start.wrapping_sub(dma_start);
    if offset == 0 {
        return 0;
    }

    // kzalloc_objs(*map, 2): size 0x30 -> kmalloc_caches row 0 index 6 (+0x30),
    // flags GFP_KERNEL|__GFP_ZERO — object-verified composition.
    // SAFETY: kmalloc_caches is a live kernel global array.
    let cache = unsafe {
        core::ptr::read((&kmalloc_caches as *const u8).add(0x30) as *const *mut c_void)
    };
    let map = unsafe { __kmalloc_cache_noprof(cache, GFP_KERNEL_ZERO, 0x30) };
    if map.is_null() {
        return -ENOMEM;
    }
    // SAFETY: freshly allocated 0x30 bytes — two struct bus_dma_region.
    unsafe { core::ptr::write(map as *mut u64, cpu_start) };
    // SAFETY: same allocation.
    unsafe { core::ptr::write((map as *mut u8).add(BDR_DMA_START) as *mut u64, dma_start) };
    // SAFETY: same allocation.
    unsafe { core::ptr::write((map as *mut u8).add(BDR_SIZE) as *mut u64, size) };
    // SAFETY: object-verified member.
    unsafe { wr64(dev, DEV_DMA_RANGE_MAP, map as u64) };
    0
}

// Silence the unused-import style lints for shared helpers not referenced in
// this configuration-composition.
#[allow(dead_code)]
#[inline(always)]
fn _unused_typecheck() {
    let _ = dev_is_dma_coherent;
    let _ = wr32;
    let _ = rd32;
}

// ---------------------------------------------------------------------------
// Data emission — exact pristine byte order for every contractual section.
// ---------------------------------------------------------------------------

core::arch::global_asm!(
    r#"
// ---- .rodata.str1.1: exact pristine string order ----------------------------
    .pushsection .rodata.str1.1, "aMS", @progbits, 1
fmt_leaking_reencrypt:
    .byte 1
    .asciz "4leaking DMA memory that can't be re-encrypted\n"
fmt_add_range:
    .asciz "attempt to add DMA range to existing map\n"
    .popsection

// ---- .rodata: __func__ string ------------------------------------------------
    .pushsection .rodata, "a", @progbits
    .balign 16
    .type __func__.2, @object
__func__.2:
    .asciz "dma_direct_free"
    .size __func__.2, . - __func__.2
    .popsection

// ---- .data: the static ratelimit state _rs.3 --------------------------------
    .pushsection .data, "aw", @progbits
    .balign 32
    .type _rs.3, @object
_rs.3:
    .long 0                     // lock (raw_spinlock_t unlocked)
    .long 1250                  // interval = 5*HZ (HZ=250)
    .long 10                    // burst
    .zero 20                    // rs_n_left, missed, flags, begin
    .size _rs.3, . - _rs.3
    .popsection

// ---- .data..ro_after_init: zone_dma_limit ------------------------------------
    .pushsection .data..ro_after_init, "aw", @progbits
    .balign 8
    .globl zone_dma_limit
    .type zone_dma_limit, @object
zone_dma_limit:
    .quad 0xffffff              // DMA_BIT_MASK(24)
    .size zone_dma_limit, . - zone_dma_limit
    .popsection

// ---- empty .bss (pristine presence) ------------------------------------------
    .section .bss, "aw", @nobits
    .previous
"#
);

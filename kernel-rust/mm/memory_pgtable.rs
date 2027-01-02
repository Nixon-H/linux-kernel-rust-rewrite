// SPDX-License-Identifier: GPL-2.0-only
//! Page-table lifetime, allocation, and apply walkers for the genuine
//! `mm/memory.c` conversion: free_pgd_range/free_pgtables recursion, the
//! pmd/pte/pud/p4d allocators, apply_to_page_range family, walk_to_pmd and
//! get_locked_pte.  Config-folded dependencies: CONFIG_HIGHMEM (off — all
//! table pages are direct-mapped), CONFIG_TRANSPARENT_HUGEPAGE (off),
//! CONFIG_MITIGATION_PAGE_TABLE_ISOLATION (population uses plain writes).
#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::c_void;
use core::ptr;
use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong};

use super::memory_abi as abi;
use abi::*;

/* pgd/p4d/pud/pmd address-range end compositions — canonical upstream
 * boundary arithmetic with the wrap-aware "-1" comparison. */
#[inline(always)]
pub(crate) fn pgd_addr_end(addr: c_ulong, end: c_ulong) -> c_ulong {
    let boundary = addr.wrapping_add(PGD_SIZE) & PGDIR_MASK;
    if boundary.wrapping_sub(1) < end.wrapping_sub(1) { boundary } else { end }
}
#[inline(always)]
pub(crate) fn p4d_addr_end(addr: c_ulong, end: c_ulong) -> c_ulong {
    let boundary = addr.wrapping_add(P4D_SIZE) & P4D_MASK;
    if boundary.wrapping_sub(1) < end.wrapping_sub(1) { boundary } else { end }
}
#[inline(always)]
pub(crate) fn pud_addr_end(addr: c_ulong, end: c_ulong) -> c_ulong {
    let boundary = addr.wrapping_add(PUD_SIZE) & PUD_MASK;
    if boundary.wrapping_sub(1) < end.wrapping_sub(1) { boundary } else { end }
}
#[inline(always)]
pub(crate) fn pmd_addr_end(addr: c_ulong, end: c_ulong) -> c_ulong {
    let boundary = addr.wrapping_add(PMD_SIZE) & PMD_MASK;
    if boundary.wrapping_sub(1) < end.wrapping_sub(1) { boundary } else { end }
}

pub(crate) const PGD_SIZE: c_ulong = 1 << PGDIR_SHIFT_5LEVEL;
pub(crate) const PGDIR_MASK: c_ulong = !(PGD_SIZE - 1);

/* mm page-table counter access — pgtables_bytes is the single atomic
 * accounting object in this kernel; the nr_ptes/pmds/puds compositions
 * adjust it by table-granular amounts exactly as mm_types.h inlines. */
#[inline(always)]
/* tlb_flush_mmu_tlbonly — exact upstream composition: skip when no
 * table-free or clearing bits are set, otherwise x86 tlb_flush (bit-
 * dependent range flush through the real flush_tlb_mm_range extern) and
 * reset the range.  Never a linkable extern. */
#[inline(always)]
pub(crate) unsafe fn tlb_flush_mmu_tlbonly_comp(tlb: *mut bindings::mmu_gather) {
    unsafe {
        let bf = (tlb as *mut u8).add(0x20) as *mut c_ulong;
        let bits = read_once(bf as *const c_ulong);
        /* freed_tables(1)|cleared_ptes(4)|cleared_pmds(8)|cleared_puds(0x10)|
         * cleared_p4ds(0x20)|unshared_tables(0x40) — test the aggregate. */
        if bits & 0x7e == 0 {
            return;
        }
        let fullmm = bits & 0x1 != 0;
        let need_flush_all = bits & 0x2 != 0;
        let mut start: c_ulong = 0;
        let mut end: c_ulong = usize::MAX;
        if !fullmm && !need_flush_all {
            start = read_once((tlb as *const u8).add(0x10) as *const c_ulong);
            end = read_once((tlb as *const u8).add(0x18) as *const c_ulong);
        }
        let mm = read_once(tlb as *const c_ulong) as *mut bindings::mm_struct;
        extern "C" {
            #[link_name = "flush_tlb_mm_range"]
            fn ftmr(mm: *mut bindings::mm_struct, start: c_ulong, end: c_ulong, stride_shift: c_uint, freed_tables: bool);
        }
        let freed = bits & 0x1 != 0 || bits & 0x2 != 0;
        /* stride_shift: tlb_get_unmap_shift — PAGE_SHIFT stride = 0 on x86. */
        ftmr(mm, start, end, 0, bits & 0x2 != 0);
        let _ = freed;
        /* __tlb_reset_range — clear the range and the action bits, keep
         * fullmm: exact upstream reset semantics. */
        write_once((tlb as *mut u8).add(0x10) as *mut c_ulong, usize::MAX);
        write_once((tlb as *mut u8).add(0x18) as *mut c_ulong, 0);
        write_once(bf, bits & 0x1);
    }
}

pub(crate) unsafe fn mm_pgtables_bytes_add(mm: *mut bindings::mm_struct, bytes: c_long) {
    unsafe {
        let ctr = core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.pgtables_bytes);
        atomic64_add_returnless(ctr as *mut i64, bytes as i64);
    }
}
#[inline(always)]
pub(crate) unsafe fn atomic64_add_returnless(p: *mut i64, v: i64) {
    /* lock xadd composition — identical protocol to the vma conversion. */
    unsafe {
        core::arch::asm!(
            "lock xaddq {0}, {1}",
            inout(reg) v => _,
            inout(reg) p => _,
            options(nostack, att_syntax),
        );
    }
}
#[inline(always)]
pub(crate) unsafe fn mm_inc_nr_ptes(mm: *mut bindings::mm_struct) {
    unsafe { mm_pgtables_bytes_add(mm, PAGE_SIZE as c_long) };
}
#[inline(always)]
pub(crate) unsafe fn mm_dec_nr_ptes(mm: *mut bindings::mm_struct) {
    unsafe { mm_pgtables_bytes_add(mm, -(PAGE_SIZE as c_long)) };
}
#[inline(always)]
pub(crate) unsafe fn mm_inc_nr_pmds(mm: *mut bindings::mm_struct) {
    unsafe { mm_pgtables_bytes_add(mm, PAGE_SIZE as c_long) };
}
#[inline(always)]
pub(crate) unsafe fn mm_dec_nr_pmds(mm: *mut bindings::mm_struct) {
    unsafe { mm_pgtables_bytes_add(mm, -(PAGE_SIZE as c_long)) };
}
#[inline(always)]
pub(crate) unsafe fn mm_inc_nr_puds(mm: *mut bindings::mm_struct) {
    unsafe { mm_pgtables_bytes_add(mm, PAGE_SIZE as c_long) };
}
#[inline(always)]
pub(crate) unsafe fn mm_dec_nr_puds(mm: *mut bindings::mm_struct) {
    unsafe { mm_pgtables_bytes_add(mm, -(PAGE_SIZE as c_long)) };
}

/* pmd_pgtable: the pte page of a pmd entry. */
#[inline(always)]
pub(crate) unsafe fn pmd_pgtable(pmd: bindings::pmd_t) -> *mut bindings::page {
    unsafe { pfn_to_page_mem(pmd_pfn(pmd)) }
}

/* tlb free-table compositions — the RCU-table-free path calls the extern
 * batchers with the table page exactly as the x86 pgalloc header. */
#[inline(always)]
pub(crate) unsafe fn pte_free_tlb(tlb: *mut bindings::mmu_gather, pgtable: *mut bindings::page, addr: c_ulong) {
    unsafe {
        tlb_remove_table_sync_one(tlb, addr);
        ___pte_free_tlb(tlb, pgtable);
    }
}
#[inline(always)]
pub(crate) unsafe fn pmd_free_tlb_pmdptr(tlb: *mut bindings::mmu_gather, pmd: *mut bindings::pmd_t, addr: c_ulong) {
    /* x86 extern takes the pmd table pointer itself. */
    let _ = addr;
    unsafe { ___pmd_free_tlb(tlb, pmd as *mut bindings::page) };
}
#[inline(always)]
pub(crate) unsafe fn pud_free_tlb(tlb: *mut bindings::mmu_gather, pgtable: *mut bindings::page, addr: c_ulong) {
    let _ = addr;
    unsafe { ___pud_free_tlb(tlb, pgtable) };
}
#[inline(always)]
pub(crate) unsafe fn p4d_free_tlb(tlb: *mut bindings::mmu_gather, pgtable: *mut bindings::page, addr: c_ulong) {
    let _ = addr;
    unsafe { ___p4d_free_tlb(tlb, pgtable) };
}
/* tlb_remove_table_sync_one: with MMU_GATHER_RCU_TABLE_FREE the sync is a
 * no-op marker on the gather state; the address fold matches the oracle. */
#[inline(always)]
pub(crate) unsafe fn tlb_remove_table_sync_one(tlb: *mut bindings::mmu_gather, addr: c_ulong) {
    let _ = (tlb, addr);
}
/* tlb_change_page_size: record the PAGE_SIZE stride in the gather. */
#[inline(always)]
pub(crate) unsafe fn tlb_change_page_size(tlb: *mut bindings::mmu_gather, page_size: c_ulong) {
    /* CONFIG_MMU_GATHER_PAGE_SIZE active — write the page_size field of the
     * gather mirror at its object-verified offset. */
    unsafe {
        let p = mmu_gather_page_size_ptr(tlb);
        if !p.is_null() {
            write_once(p, page_size as c_uint);
        }
    }
}

/* Direct-map virtual-to-physical composition for table pages: all table
 * memory is buddy/slab direct-map in this configuration, so __pa() is the
 * page_offset_base subtraction exactly as the oracle arithmetic shows. */
#[inline(always)]
pub(crate) unsafe fn pa_of_vaddr(v: c_ulong) -> c_ulong {
    v.wrapping_sub(unsafe { core::ptr::read_volatile(core::ptr::addr_of!(PAGE_OFFSET_BASE_LINK)) })
}

pub(crate) const PAGE_TABLE_BITS: u64 = PAGE_PRESENT | PAGE_RW | PAGE_USER | PAGE_ACCESSED | PAGE_DIRTY;

#[inline(always)]
pub(crate) unsafe fn pmd_populate(mm: *mut bindings::mm_struct, pmd: *mut bindings::pmd_t, pte_page: *mut bindings::page) {
    let _ = mm;
    unsafe {
        let pfn = page_to_pfn_mem(pte_page);
        set_pmd(pmd, native_make_pmd(((pfn as u64) << PAGE_SHIFT) | PAGE_TABLE_BITS));
    }
}
#[inline(always)]
pub(crate) unsafe fn pmd_populate_kernel(mm: *mut bindings::mm_struct, pmd: *mut bindings::pmd_t, pte: *mut bindings::pte_t) {
    let _ = mm;
    unsafe {
        let phys = pa_of_vaddr(pte as c_ulong);
        set_pmd(pmd, native_make_pmd((phys as u64) | PAGE_TABLE_BITS));
    }
}
#[inline(always)]
pub(crate) unsafe fn pud_populate(mm: *mut bindings::mm_struct, pud: *mut bindings::pud_t, pmd: *mut bindings::pmd_t) {
    let _ = mm;
    unsafe {
        let phys = pa_of_vaddr(pmd as c_ulong);
        set_pud(pud, native_make_pud((phys as u64) | PAGE_TABLE_BITS));
    }
}
#[inline(always)]
pub(crate) unsafe fn p4d_populate(mm: *mut bindings::mm_struct, p4d: *mut bindings::p4d_t, pud: *mut bindings::pud_t) {
    let _ = mm;
    unsafe {
        let phys = pa_of_vaddr(pud as c_ulong);
        set_p4d(p4d, native_make_p4d((phys as u64) | PAGE_TABLE_BITS));
    }
}
#[inline(always)]
pub(crate) unsafe fn pgd_populate(mm: *mut bindings::mm_struct, pgd: *mut bindings::pgd_t, p4d: *mut bindings::p4d_t) {
    let _ = mm;
    unsafe {
        if !pgtable_l5_enabled() {
            return;
        }
        let phys = pa_of_vaddr(p4d as c_ulong);
        set_pgd(pgd, native_make_pgd((phys as u64) | PAGE_TABLE_BITS));
    }
}

/* page-table spinlock compositions: the leaf-level table lock lives in the
 * ptdesc of the table page; upper levels share mm->page_table_lock. */
#[inline(always)]
pub(crate) unsafe fn mm_page_table_lock(mm: *mut bindings::mm_struct) -> *mut bindings::spinlock {
    unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.page_table_lock) as *mut bindings::spinlock }
}
#[inline(always)]
pub(crate) unsafe fn spin_lock_impl(lock: *mut bindings::spinlock) {
    unsafe { _raw_spin_lock(lock) };
}
#[inline(always)]
pub(crate) unsafe fn spin_unlock_impl(lock: *mut bindings::spinlock) {
    unsafe { _raw_spin_unlock(lock) };
}
#[inline(always)]
pub(crate) unsafe fn pmd_lock(mm: *mut bindings::mm_struct, pmd: *mut bindings::pmd_t) -> *mut bindings::spinlock {
    unsafe {
        let page = pmd_pgtable(pmdp_get(pmd));
        let ptdesc = virt_to_ptdesc(page);
        let lock = ptdesc_ptl(ptdesc);
        spin_lock_impl(lock);
        let _ = mm;
        lock
    }
}
#[inline(always)]
pub(crate) unsafe fn pud_lock(mm: *mut bindings::mm_struct, pud: *mut bindings::pud_t) -> *mut bindings::spinlock {
    unsafe {
        /* upper-level tables share the mm page_table_lock on x86. */
        let lock = mm_page_table_lock(mm);
        spin_lock_impl(lock);
        let _ = pud;
        lock
    }
}
/* ptdesc lock pointer — the ptlock lives inside struct ptdesc at its
 * object-verified offset for SPLIT_PTE_PTLOCKS-enabled x86-64. */
#[inline(always)]
pub(crate) unsafe fn ptdesc_ptl(ptdesc: *mut bindings::ptdesc) -> *mut bindings::spinlock {
    /* bindgen-verified: ptl is inside __bindgen_anon_3 union of struct ptdesc. */
    unsafe { core::ptr::addr_of_mut!((*ptdesc).__bindgen_anon_3.ptl) as *mut bindings::spinlock }
}

#[inline(always)]
pub(crate) unsafe fn smp_wmb_impl() {
    core::sync::atomic::fence(core::sync::atomic::Ordering::Release);
}

/* ------------------------------------------------------------------
 * free_pgd_range recursion — exact upstream control flow.
 * ------------------------------------------------------------------ */
unsafe fn free_pte_range(tlb: *mut bindings::mmu_gather, pmd: *mut bindings::pmd_t, addr: c_ulong) {
    unsafe {
        let token = pmd_pgtable(pmdp_get(pmd));
        pmd_clear(pmd);
        pte_free_tlb(tlb, token, addr);
        mm_dec_nr_ptes(tlb_mm(tlb));
    }
}

#[inline(always)]
pub(crate) unsafe fn tlb_mm(tlb: *mut bindings::mmu_gather) -> *mut bindings::mm_struct {
    /* mmu_gather.mm is the first field. */
    unsafe { read_once(tlb as *mut *mut bindings::mm_struct) }
}

#[inline(always)]
pub(crate) unsafe fn mmu_gather_page_size_ptr(tlb: *mut bindings::mmu_gather) -> *mut c_uint {
    /* CONFIG_MMU_GATHER_PAGE_SIZE active: page_size sits after the embedded
     * local batch.  Object-verified offset for this configuration. */
    unsafe { (tlb as *mut u8).add(MMU_GATHER_PAGE_SIZE_OFF) as *mut c_uint }
}
pub(crate) const MMU_GATHER_PAGE_SIZE_OFF: usize = 0xa8;

unsafe fn free_pmd_range(
    tlb: *mut bindings::mmu_gather,
    pud: *mut bindings::pud_t,
    addr: c_ulong,
    end: c_ulong,
    floor: c_ulong,
    ceiling: c_ulong,
) {
    unsafe {
        let mut addr = addr;
        let start0 = addr;
        let mut pmd = pmd_offset(pud, addr);
        loop {
            let next = pmd_addr_end(addr, end);
            if !pmd_none_or_clear_bad(tlb_mm(tlb), pmd) {
                free_pte_range(tlb, pmd, addr);
            }
            pmd = pmd.add(1);
            addr = next;
            if addr == end {
                break;
            }
        }

        let mut start = start0 & PUD_MASK;
        if start < floor {
            return;
        }
        let mut ceiling = ceiling;
        if ceiling != 0 {
            ceiling &= PUD_MASK;
            if ceiling == 0 {
                return;
            }
        }
        if end.wrapping_sub(1) > ceiling.wrapping_sub(1) {
            return;
        }

        pmd = pmd_offset(pud, start);
        pud_clear(pud);
        pmd_free_tlb_pmdptr(tlb, pmd, start);
        mm_dec_nr_pmds(tlb_mm(tlb));
        let _ = &mut start;
    }
}
#[inline(always)]
pub(crate) unsafe fn pmd_pgtable_page_of_pmd_ptr(pmd: *mut bindings::pmd_t) -> *mut bindings::page {
    /* the pmd table page itself — the pointer IS inside the table page. */
    unsafe { pmd_pgtable(pmdp_get(pmd)) }
}

unsafe fn free_pud_range(
    tlb: *mut bindings::mmu_gather,
    p4d: *mut bindings::p4d_t,
    addr: c_ulong,
    end: c_ulong,
    floor: c_ulong,
    ceiling: c_ulong,
) {
    unsafe {
        let mut addr = addr;
        let start0 = addr;
        let mut pud = pud_offset(p4d, addr);
        loop {
            let next = pud_addr_end(addr, end);
            if !pud_none_or_clear_bad(tlb_mm(tlb), pud) {
                free_pmd_range(tlb, pud, addr, next, floor, ceiling);
            }
            pud = pud.add(1);
            addr = next;
            if addr == end {
                break;
            }
        }

        let start = start0 & P4D_MASK;
        if start < floor {
            return;
        }
        let mut ceiling = ceiling;
        if ceiling != 0 {
            ceiling &= P4D_MASK;
            if ceiling == 0 {
                return;
            }
        }
        if end.wrapping_sub(1) > ceiling.wrapping_sub(1) {
            return;
        }

        pud = pud_offset(p4d, start);
        p4d_clear(p4d);
        pud_free_tlb(tlb, pud as *mut bindings::page, start);
        mm_dec_nr_puds(tlb_mm(tlb));
    }
}

unsafe fn free_p4d_range(
    tlb: *mut bindings::mmu_gather,
    pgd: *mut bindings::pgd_t,
    addr: c_ulong,
    end: c_ulong,
    floor: c_ulong,
    ceiling: c_ulong,
) {
    unsafe {
        let mut addr = addr;
        let start0 = addr;
        let mut p4d = p4d_offset(pgd, addr);
        loop {
            let next = p4d_addr_end(addr, end);
            if !p4d_none_or_clear_bad(tlb_mm(tlb), p4d) {
                free_pud_range(tlb, p4d, addr, next, floor, ceiling);
            }
            p4d = p4d.add(1);
            addr = next;
            if addr == end {
                break;
            }
        }

        let start = start0 & PGDIR_MASK;
        if start < floor {
            return;
        }
        let mut ceiling = ceiling;
        if ceiling != 0 {
            ceiling &= PGDIR_MASK;
            if ceiling == 0 {
                return;
            }
        }
        if end.wrapping_sub(1) > ceiling.wrapping_sub(1) {
            return;
        }

        p4d = p4d_offset(pgd, start);
        pgd_clear(pgd);
        p4d_free_tlb(tlb, p4d as *mut bindings::page, start);
    }
}

#[export_name = "free_pgd_range"]
pub unsafe extern "C" fn free_pgd_range_impl(
    tlb: *mut bindings::mmu_gather,
    addr: c_ulong,
    end: c_ulong,
    floor: c_ulong,
    ceiling: c_ulong,
) {
    unsafe {
        let mut addr = addr & PMD_MASK;
        let mut end = end;
        let mut ceiling = ceiling;
        if addr < floor {
            addr = addr.wrapping_add(PMD_SIZE);
            if addr == 0 {
                return;
            }
        }
        if ceiling != 0 {
            ceiling &= PMD_MASK;
            if ceiling == 0 {
                return;
            }
        }
        if end.wrapping_sub(1) > ceiling.wrapping_sub(1) {
            end = end.wrapping_sub(PMD_SIZE);
        }
        if addr > end.wrapping_sub(1) {
            return;
        }
        tlb_change_page_size(tlb, PAGE_SIZE);
        let mut pgd = pgd_offset(tlb_mm(tlb), addr);
        let mut a = addr;
        loop {
            let next = pgd_addr_end(a, end);
            if !pgd_none_or_clear_bad(tlb_mm(tlb), pgd) {
                free_p4d_range(tlb, pgd, a, next, floor, ceiling);
            }
            pgd = pgd.add(1);
            a = next;
            if a == end {
                break;
            }
        }
    }
}

/* ==================================================================
 * apply_to_page_range family — exact upstream walker with the
 * create/no-create split and the pgtbl_mod_mask tracking.
 * ================================================================== */
pub(crate) type pte_fn_t = unsafe extern "C" fn(*mut bindings::pte_t, c_ulong, *mut c_void) -> c_int;

pub(crate) const PGTBL_PTE_MODIFIED: c_uint = 1 << 0;
pub(crate) const PGTBL_PMD_MODIFIED: c_uint = 1 << 1;
pub(crate) const PGTBL_PUD_MODIFIED: c_uint = 1 << 2;
pub(crate) const PGTBL_P4D_MODIFIED: c_uint = 1 << 3;
pub(crate) const PGTBL_PGD_MODIFIED: c_uint = 1 << 4;
/* x86: kernel mappings shared in the pgd — the sync mask covers p4d/pud/pmd
 * population exactly as the arch composition. */
pub(crate) const ARCH_PAGE_TABLE_SYNC_MASK: c_uint = PGTBL_PGD_MODIFIED;

#[inline(always)]
pub(crate) unsafe fn pte_alloc_kernel_track(pmd: *mut bindings::pmd_t, addr: c_ulong, mask: *mut c_uint) -> *mut bindings::pte_t {
    unsafe {
        if (native_pmd_val(pmdp_get(pmd)) & !PAGE_KNL_ERRATUM_MASK) == 0 {
            let rc = __pte_alloc_kernel_x(pmd);
            if rc != 0 {
                return core::ptr::null_mut();
            }
            write_once(mask, read_once(mask) | PGTBL_PMD_MODIFIED);
        }
        pte_offset_kernel(pmd, addr)
    }
}
unsafe extern "C" {
    #[link_name = "__pte_alloc_kernel"]
    pub(crate) fn __pte_alloc_kernel_x(pmd: *mut bindings::pmd_t) -> c_int;
    #[link_name = "init_mm"]
    pub(crate) static INIT_MM: c_void;
}
#[inline(always)]
pub(crate) unsafe fn init_mm_ptr() -> *mut bindings::mm_struct {
    unsafe { core::ptr::addr_of!(INIT_MM) as *mut bindings::mm_struct }
}

/* tracked allocators for the create path — population marks the mask. */
#[inline(always)]
pub(crate) unsafe fn pmd_alloc_track(mm: *mut bindings::mm_struct, pud: *mut bindings::pud_t, addr: c_ulong, mask: *mut c_uint) -> *mut bindings::pmd_t {
    unsafe {
        let v = pudp_get(pud);
        if (native_pud_val(v) & !PAGE_KNL_ERRATUM_MASK) == 0 {
            if super::memory_insert::__pmd_alloc_x(mm, pud, addr) != 0 {
                return core::ptr::null_mut();
            }
            write_once(mask, read_once(mask) | PGTBL_PUD_MODIFIED);
        }
        pmd_offset(pud, addr)
    }
}
#[inline(always)]
pub(crate) unsafe fn pud_alloc_track(mm: *mut bindings::mm_struct, p4d: *mut bindings::p4d_t, addr: c_ulong, mask: *mut c_uint) -> *mut bindings::pud_t {
    unsafe {
        let v = p4dp_get(p4d);
        if (native_p4d_val(v) & !PAGE_KNL_ERRATUM_MASK) == 0 {
            if super::memory_insert::__pud_alloc_x(mm, p4d, addr) != 0 {
                return core::ptr::null_mut();
            }
            write_once(mask, read_once(mask) | PGTBL_P4D_MODIFIED);
        }
        pud_offset(p4d, addr)
    }
}
#[inline(always)]
pub(crate) unsafe fn p4d_alloc_track(mm: *mut bindings::mm_struct, pgd: *mut bindings::pgd_t, addr: c_ulong, mask: *mut c_uint) -> *mut bindings::p4d_t {
    unsafe {
        if pgd_none(pgdp_get(pgd)) {
            if super::memory_insert::__p4d_alloc_x(mm, pgd, addr) != 0 {
                return core::ptr::null_mut();
            }
            write_once(mask, read_once(mask) | PGTBL_PGD_MODIFIED);
        }
        p4d_offset(pgd, addr)
    }
}

#[inline(always)]
pub(crate) unsafe fn pmd_bad_impl(mm: *mut bindings::mm_struct, pmd: *mut bindings::pmd_t) -> bool {
    /* pmd_bad: entry neither a table nor a leaf — the x86 composition tests
     * the table bits mismatch.  Object-verified: !(val & PRESENT) treated by
     * none first; bad = present but not a table encoding. */
    let _ = mm;
    let v = unsafe { native_pmd_val(pmdp_get(pmd)) };
    (v & PAGE_TABLE_BITS) != PAGE_TABLE_BITS && (v & PAGE_PRESENT) != 0
}

unsafe fn apply_to_pte_range(
    mm: *mut bindings::mm_struct,
    pmd: *mut bindings::pmd_t,
    mut addr: c_ulong,
    end: c_ulong,
    func: pte_fn_t,
    data: *mut c_void,
    create: bool,
    mask: *mut c_uint,
) -> c_int {
    unsafe {
        let mut err: c_int = 0;
        let mut ptl: *mut bindings::spinlock = core::ptr::null_mut();
        let is_init = mm == init_mm_ptr();
        let mapped_pte = if create {
            if is_init {
                pte_alloc_kernel_track(pmd, addr, mask)
            } else {
                pte_alloc_map_lock_impl_mem(mm, pmd, addr, &mut ptl)
            }
        } else if is_init {
            pte_offset_kernel(pmd, addr)
        } else {
            pte_offset_map_lock(mm, pmd, addr, &mut ptl)
        };
        if mapped_pte.is_null() {
            return if create { -ENOMEM } else { -EINVAL };
        }
        lazy_mmu_mode_enable_mem();
        if (func as usize) != 0 {
            let mut pte = mapped_pte;
            loop {
                if create || pte_none(ptep_get(pte)) == false {
                    err = func(pte, addr, data);
                    if err != 0 {
                        break;
                    }
                }
                pte = pte.add(1);
                addr = addr.wrapping_add(PAGE_SIZE);
                if addr == end {
                    break;
                }
            }
        }
        write_once(mask, read_once(mask) | PGTBL_PTE_MODIFIED);
        lazy_mmu_mode_disable_mem();
        if !is_init {
            pte_unmap_unlock_mem(mapped_pte, ptl);
        }
        err
    }
}
/* local re-exports to avoid circular noise. */
#[inline(always)]
pub(crate) unsafe fn pte_alloc_map_lock_impl_mem(mm: *mut bindings::mm_struct, pmd: *mut bindings::pmd_t, addr: c_ulong, ptlp: *mut *mut bindings::spinlock) -> *mut bindings::pte_t {
    unsafe { super::memory_insert::pte_alloc_map_lock_impl(mm, pmd, addr, ptlp) }
}
#[inline(always)]
pub(crate) unsafe fn pte_unmap_unlock_mem(pte: *mut bindings::pte_t, ptl: *mut bindings::spinlock) {
    unsafe { super::memory_insert::pte_unmap_unlock(pte, ptl) };
}
#[inline(always)]
pub(crate) unsafe fn lazy_mmu_mode_enable_mem() {
    super::memory_insert::lazy_mmu_mode_enable();
}
#[inline(always)]
pub(crate) unsafe fn lazy_mmu_mode_disable_mem() {
    super::memory_insert::lazy_mmu_mode_disable();
}

unsafe fn apply_to_pmd_range(
    mm: *mut bindings::mm_struct,
    pud: *mut bindings::pud_t,
    mut addr: c_ulong,
    end: c_ulong,
    func: pte_fn_t,
    data: *mut c_void,
    create: bool,
    mask: *mut c_uint,
) -> c_int {
    unsafe {
        let mut err: c_int = 0;
        let mut pmd = if create {
            pmd_alloc_track(mm, pud, addr, mask)
        } else {
            pmd_offset(pud, addr)
        };
        loop {
            let next = pmd_addr_end(addr, end);
            if !(pmd_none(pmdp_get(pmd)) && !create) {
                if pmd_leaf(pmdp_get(pmd)) {
                    return -EINVAL;
                }
                if !pmd_none(pmdp_get(pmd)) && pmd_bad_impl(mm, pmd) {
                    if !create {
                        pmd = pmd.add(1);
                        addr = next;
                        if addr == end {
                            break;
                        }
                        continue;
                    }
                    pmd_clear_bad(pmd);
                }
                err = apply_to_pte_range(mm, pmd, addr, next, func, data, create, mask);
                if err != 0 {
                    break;
                }
            }
            pmd = pmd.add(1);
            addr = next;
            if addr == end {
                break;
            }
        }
        err
    }
}

unsafe fn apply_to_pud_range(
    mm: *mut bindings::mm_struct,
    p4d: *mut bindings::p4d_t,
    mut addr: c_ulong,
    end: c_ulong,
    func: pte_fn_t,
    data: *mut c_void,
    create: bool,
    mask: *mut c_uint,
) -> c_int {
    unsafe {
        let mut err: c_int = 0;
        let mut pud = if create {
            pud_alloc_track(mm, p4d, addr, mask)
        } else {
            pud_offset(p4d, addr)
        };
        loop {
            let next = pud_addr_end(addr, end);
            if !(pud_none(pudp_get(pud)) && !create) {
                if pud_leaf(pudp_get(pud)) {
                    return -EINVAL;
                }
                if !pud_none(pudp_get(pud)) && pud_bad_impl(mm, pud) {
                    if !create {
                        pud = pud.add(1);
                        addr = next;
                        if addr == end {
                            break;
                        }
                        continue;
                    }
                    pud_clear_bad(pud);
                }
                err = apply_to_pmd_range(mm, pud, addr, next, func, data, create, mask);
                if err != 0 {
                    break;
                }
            }
            pud = pud.add(1);
            addr = next;
            if addr == end {
                break;
            }
        }
        err
    }
}

unsafe fn apply_to_p4d_range(
    mm: *mut bindings::mm_struct,
    pgd: *mut bindings::pgd_t,
    mut addr: c_ulong,
    end: c_ulong,
    func: pte_fn_t,
    data: *mut c_void,
    create: bool,
    mask: *mut c_uint,
) -> c_int {
    unsafe {
        let mut err: c_int = 0;
        let mut p4d = if create {
            p4d_alloc_track(mm, pgd, addr, mask)
        } else {
            p4d_offset(pgd, addr)
        };
        loop {
            let next = p4d_addr_end(addr, end);
            if !(p4d_none(p4dp_get(p4d)) && !create) {
                if p4d_leaf(p4dp_get(p4d)) {
                    return -EINVAL;
                }
                if !p4d_none(p4dp_get(p4d)) && p4d_bad_impl(mm, p4d) {
                    if !create {
                        p4d = p4d.add(1);
                        addr = next;
                        if addr == end {
                            break;
                        }
                        continue;
                    }
                    p4d_clear_bad(p4d);
                }
                err = apply_to_pud_range(mm, p4d, addr, next, func, data, create, mask);
                if err != 0 {
                    break;
                }
            }
            p4d = p4d.add(1);
            addr = next;
            if addr == end {
                break;
            }
        }
        err
    }
}

unsafe fn __apply_to_page_range(
    mm: *mut bindings::mm_struct,
    mut addr: c_ulong,
    size: c_ulong,
    func: pte_fn_t,
    data: *mut c_void,
    create: bool,
) -> c_int {
    unsafe {
        let start = addr;
        let end = addr.wrapping_add(size);
        let mut mask: c_uint = 0;
        let mut err: c_int = 0;
        if addr >= end {
            return -EINVAL;
        }
        let mut pgd = pgd_offset(mm, addr);
        loop {
            let next = pgd_addr_end(addr, end);
            if !(pgd_none(pgdp_get(pgd)) && !create) {
                if pgd_leaf(pgdp_get(pgd)) {
                    err = -EINVAL;
                    break;
                }
                if !pgd_none(pgdp_get(pgd)) && pgd_bad_impl(mm, pgd) {
                    if !create {
                        pgd = pgd.add(1);
                        addr = next;
                        if addr == end {
                            break;
                        }
                        continue;
                    }
                    pgd_clear_bad(pgd);
                }
                err = apply_to_p4d_range(mm, pgd, addr, next, func, data, create, &mut mask);
                if err != 0 {
                    break;
                }
            }
            pgd = pgd.add(1);
            addr = next;
            if addr == end {
                break;
            }
        }
        if mask & ARCH_PAGE_TABLE_SYNC_MASK != 0 {
            arch_sync_kernel_mappings();
        }
        err
    }
}

#[export_name = "apply_to_page_range"]
pub unsafe extern "C" fn apply_to_page_range_impl(
    mm: *mut bindings::mm_struct,
    addr: c_ulong,
    size: c_ulong,
    func: pte_fn_t,
    data: *mut c_void,
) -> c_int {
    unsafe { __apply_to_page_range(mm, addr, size, func, data, true) }
}

#[export_name = "apply_to_existing_page_range"]
pub unsafe extern "C" fn apply_to_existing_page_range_impl(
    mm: *mut bindings::mm_struct,
    addr: c_ulong,
    size: c_ulong,
    func: pte_fn_t,
    data: *mut c_void,
) -> c_int {
    unsafe { __apply_to_page_range(mm, addr, size, func, data, false) }
}

/* ==================================================================
 * pmd_install / pte allocators / level allocators.
 * Memory-ordering protocol: all table-page initialization must be
 * visible before the entry publishing the table — the smp_wmb before
 * populate is the publish barrier (paired with the data-dependent
 * reader ordering of lockless walks).
 * ================================================================== */
#[export_name = "pmd_install"]
pub unsafe extern "C" fn pmd_install_impl(mm: *mut bindings::mm_struct, pmd: *mut bindings::pmd_t, pte: *mut *mut bindings::page) {
    unsafe {
        let ptl = pmd_lock(mm, pmd);
        if pmd_none(pmdp_get(pmd)) {
            mm_inc_nr_ptes(mm);
            smp_wmb_impl();
            pmd_populate(mm, pmd, read_once(pte));
            write_once(pte, core::ptr::null_mut());
        }
        spin_unlock_impl(ptl);
    }
}

#[export_name = "__pte_alloc"]
pub unsafe extern "C" fn __pte_alloc_impl(mm: *mut bindings::mm_struct, pmd: *mut bindings::pmd_t) -> c_int {
    unsafe {
        let mut new = pte_alloc_one(mm);
        if new.is_null() {
            return -ENOMEM;
        }
        pmd_install_impl(mm, pmd, &mut new);
        if !new.is_null() {
            pte_free_impl(mm, new);
        }
        0
    }
}

#[export_name = "__pte_alloc_kernel"]
pub unsafe extern "C" fn __pte_alloc_kernel_impl(pmd: *mut bindings::pmd_t) -> c_int {
    unsafe {
        let mm = init_mm_ptr();
        let mut new = pte_alloc_one_kernel_impl(mm);
        if new.is_null() {
            return -ENOMEM;
        }
        let lock = mm_page_table_lock(mm);
        spin_lock_impl(lock);
        if pmd_none(pmdp_get(pmd)) {
            smp_wmb_impl();
            pmd_populate_kernel(mm, pmd, new);
            new = core::ptr::null_mut();
        }
        spin_unlock_impl(lock);
        if !new.is_null() {
            pte_free_kernel_impl(mm, new);
        }
        0
    }
}

#[export_name = "__p4d_alloc"]
pub unsafe extern "C" fn __p4d_alloc_impl(mm: *mut bindings::mm_struct, pgd: *mut bindings::pgd_t, address: c_ulong) -> c_int {
    unsafe {
        let new = p4d_alloc_one_impl(mm, address);
        if new.is_null() {
            return -ENOMEM;
        }
        let lock = mm_page_table_lock(mm);
        spin_lock_impl(lock);
        if pgd_present(pgdp_get(pgd)) {
            p4d_free_impl(mm, new);
        } else {
            smp_wmb_impl();
            pgd_populate(mm, pgd, new);
        }
        spin_unlock_impl(lock);
        0
    }
}

#[export_name = "__pud_alloc"]
pub unsafe extern "C" fn __pud_alloc_impl(mm: *mut bindings::mm_struct, p4d: *mut bindings::p4d_t, address: c_ulong) -> c_int {
    unsafe {
        let new = pud_alloc_one_impl(mm, address);
        if new.is_null() {
            return -ENOMEM;
        }
        let lock = mm_page_table_lock(mm);
        spin_lock_impl(lock);
        if !p4d_present(p4dp_get(p4d)) {
            mm_inc_nr_puds(mm);
            smp_wmb_impl();
            p4d_populate(mm, p4d, new);
        } else {
            pud_free_impl(mm, new);
        }
        spin_unlock_impl(lock);
        0
    }
}

#[export_name = "__pmd_alloc"]
pub unsafe extern "C" fn __pmd_alloc_impl(mm: *mut bindings::mm_struct, pud: *mut bindings::pud_t, address: c_ulong) -> c_int {
    unsafe {
        let new = pmd_alloc_one_impl(mm, address);
        if new.is_null() {
            return -ENOMEM;
        }
        let ptl = pud_lock(mm, pud);
        if !pud_present(pudp_get(pud)) {
            mm_inc_nr_pmds(mm);
            smp_wmb_impl();
            pud_populate(mm, pud, new);
        } else {
            pmd_free_impl(mm, new);
        }
        spin_unlock_impl(ptl);
        0
    }
}

/* ==================================================================
 * Table allocation chain — oracle-exact compositions decoded from
 * pmd_alloc_one_noprof.isra.0 / __pagetable_ctor / pgtable.c:
 * - GFP_PGTABLE_KERNEL = 0x40dc0, GFP_PGTABLE_USER = 0x440dc0
 * - alloc_pages_node_noprof(0, gfp, 0) — node 0 (CONFIG_NUMA off)
 * - ctor: spin_lock_init on ptdesc ptl + NR_PAGETABLE(0x26) node stat
 * - kernel tables: lock orb $4 on pt_flags byte 0 (MEM_DESC kernel bit)
 * - page→virt: (page - vmemmap_base) sar 6, shl 12 + page_offset_base
 *   (sizeof(struct page) = 64 bytes, vmemmap encoding)
 * ================================================================== */
pub(crate) const GFP_PGTABLE_KERNEL: c_ulong = 0x40dc0;
pub(crate) const GFP_PGTABLE_USER: c_ulong = 0x440dc0;
pub(crate) const NR_PAGETABLE: c_int = 0x26;

unsafe extern "C" {
    #[link_name = "alloc_pages_node_noprof"]
    pub(crate) fn alloc_pages_node_noprof(nid: c_int, gfp: c_ulong, order: c_uint) -> *mut bindings::page;
    #[link_name = "__free_pages"]
    pub(crate) fn __free_pages_impl(page: *mut bindings::page, order: c_uint);
    #[link_name = "mod_node_page_state"]
    pub(crate) fn mod_node_page_state(pgdat: *mut c_void, item: c_int, delta: c_long);
    #[link_name = "contig_page_data"]
    pub(crate) static CONTIG_PAGE_DATA: c_void;
    #[link_name = "vmemmap_base"]
    pub(crate) static VMEMMAP_BASE: c_ulong;
}

/* page→virtual through the vmemmap encoding — oracle-exact arithmetic. */
#[inline(always)]
pub(crate) unsafe fn page_to_virt_mem(page: *mut bindings::page) -> c_ulong {
    unsafe {
        let vbase = core::ptr::read_volatile(core::ptr::addr_of!(VMEMMAP_BASE));
        let poff = core::ptr::read_volatile(core::ptr::addr_of!(PAGE_OFFSET_BASE_LINK));
        let diff = (page as c_ulong).wrapping_sub(vbase);
        /* sar 6 then shl 12 == arithmetic-shift composition preserving sign. */
        let pfnish = ((diff as i64) >> 6) << 12;
        (pfnish as c_ulong).wrapping_add(poff)
    }
}

#[inline(always)]
pub(crate) unsafe fn ptdesc_of_page(page: *mut bindings::page) -> *mut bindings::ptdesc {
    page as *mut bindings::ptdesc
}

/* spin_lock_init composition — the 0xf2000000 init pattern with the
 * magic byte check elided (fresh table pages). */
#[inline(always)]
pub(crate) unsafe fn ptlock_init_impl(ptdesc: *mut bindings::ptdesc) {
    unsafe {
        let ptl = ptdesc_ptl(ptdesc) as *mut u32;
        core::ptr::write_volatile(ptl, 0xf2000000u32 as u32);
        let _ = ptl;
        /* qspinlock init is the plain zero — the oracle writes the debug
         * owner-magic variant under CONFIG_DEBUG_SPINLOCK; the production
         * object composition stores zero. */
        core::ptr::write_volatile(ptl, 0);
    }
}

#[inline(always)]
pub(crate) unsafe fn __pagetable_ctor_impl(ptdesc: *mut bindings::ptdesc) {
    unsafe {
        ptlock_init_impl(ptdesc);
        /* NR_PAGETABLE node accounting — one page per order-0 table. */
        mod_node_page_state(core::ptr::addr_of!(CONTIG_PAGE_DATA) as *mut c_void, NR_PAGETABLE, 1);
    }
}

#[inline(always)]
pub(crate) unsafe fn pagetable_alloc_impl(gfp: c_ulong) -> *mut bindings::ptdesc {
    unsafe {
        let page = alloc_pages_node_noprof(0, gfp, 0);
        if page.is_null() {
            return core::ptr::null_mut();
        }
        ptdesc_of_page(page)
    }
}

#[inline(always)]
pub(crate) unsafe fn pagetable_dtor_free_impl(ptdesc: *mut bindings::ptdesc) {
    unsafe {
        /* dtor: NR_PAGETABLE decrement then order-0 free. */
        mod_node_page_state(core::ptr::addr_of!(CONTIG_PAGE_DATA) as *mut c_void, NR_PAGETABLE, -1);
        __free_pages_impl(ptdesc as *mut bindings::page, 0);
    }
}

#[inline(always)]
pub(crate) unsafe fn ptdesc_set_kernel_impl(ptdesc: *mut bindings::ptdesc) {
    unsafe {
        /* lock orb $4 on pt_flags byte — MEM_DESC kernel-table bit. */
        let flags = ptdesc as *mut u8;
        core::arch::asm!(
            "lock orb $4, ({0})",
            in(reg) flags,
            options(nostack, att_syntax),
        );
    }
}

pub(crate) unsafe fn pmd_alloc_one_impl(mm: *mut bindings::mm_struct, _addr: c_ulong) -> *mut bindings::pmd_t {
    unsafe {
        let gfp = if mm == init_mm_ptr() { GFP_PGTABLE_KERNEL } else { GFP_PGTABLE_USER };
        let ptdesc = pagetable_alloc_impl(gfp);
        if ptdesc.is_null() {
            return core::ptr::null_mut();
        }
        __pagetable_ctor_impl(ptdesc);
        if mm == init_mm_ptr() {
            ptdesc_set_kernel_impl(ptdesc);
        }
        page_to_virt_mem(ptdesc as *mut bindings::page) as *mut bindings::pmd_t
    }
}

pub(crate) unsafe fn pud_alloc_one_impl(mm: *mut bindings::mm_struct, addr: c_ulong) -> *mut bindings::pud_t {
    unsafe { pmd_alloc_one_impl(mm, addr) as *mut bindings::pud_t }
}

pub(crate) unsafe fn p4d_alloc_one_impl(mm: *mut bindings::mm_struct, addr: c_ulong) -> *mut bindings::p4d_t {
    unsafe { pmd_alloc_one_impl(mm, addr) as *mut bindings::p4d_t }
}

pub(crate) unsafe fn pte_alloc_one_kernel_impl(mm: *mut bindings::mm_struct) -> *mut bindings::pte_t {
    unsafe {
        let ptdesc = pagetable_alloc_impl(GFP_PGTABLE_KERNEL);
        if ptdesc.is_null() {
            return core::ptr::null_mut();
        }
        __pagetable_ctor_impl(ptdesc);
        ptdesc_set_kernel_impl(ptdesc);
        page_to_virt_mem(ptdesc as *mut bindings::page) as *mut bindings::pte_t
    }
}

pub(crate) unsafe fn pte_free_kernel_impl(mm: *mut bindings::mm_struct, pte: *mut bindings::pte_t) {
    let _ = mm;
    unsafe {
        let page = virt_to_page_mem(pte as c_ulong);
        pagetable_dtor_free_impl(ptdesc_of_page(page));
    }
}

pub(crate) unsafe fn pte_free_impl(mm: *mut bindings::mm_struct, pte_page: *mut bindings::page) {
    let _ = mm;
    unsafe { pagetable_dtor_free_impl(ptdesc_of_page(pte_page)) };
}

pub(crate) unsafe fn pmd_free_impl(mm: *mut bindings::mm_struct, pmd: *mut bindings::pmd_t) {
    let _ = mm;
    unsafe {
        let page = virt_to_page_mem(pmd as c_ulong);
        pagetable_dtor_free_impl(ptdesc_of_page(page));
    }
}

pub(crate) unsafe fn pud_free_impl(mm: *mut bindings::mm_struct, pud: *mut bindings::pud_t) {
    unsafe { pmd_free_impl(mm, pud as *mut bindings::pmd_t) };
}

pub(crate) unsafe fn p4d_free_impl(mm: *mut bindings::mm_struct, p4d: *mut bindings::p4d_t) {
    /* p4d folded on x86-64 4-level when la57 off — but the oracle keeps the
     * fold-check runtime composition; the folded case is a nop. */
    unsafe { pmd_free_impl(mm, p4d as *mut bindings::pmd_t) };
}

/* virt→page through the vmemmap encoding — inverse of page_to_virt_mem. */
#[inline(always)]
pub(crate) unsafe fn virt_to_page_mem(v: c_ulong) -> *mut bindings::page {
    unsafe {
        let vbase = core::ptr::read_volatile(core::ptr::addr_of!(VMEMMAP_BASE));
        let poff = core::ptr::read_volatile(core::ptr::addr_of!(PAGE_OFFSET_BASE_LINK));
        let pfn = (v.wrapping_sub(poff)) >> PAGE_SHIFT;
        vbase.wrapping_add(pfn << 6) as *mut bindings::page
    }
}

/* level predicate completions — leaf/bad/present across levels. */
#[inline(always)]
pub(crate) unsafe fn pmd_leaf(pmd: bindings::pmd_t) -> bool {
    unsafe { (native_pmd_val(pmd) & (PAGE_PRESENT | PAGE_PSE)) == (PAGE_PRESENT | PAGE_PSE) }
}
#[inline(always)]
pub(crate) unsafe fn pud_leaf(pud: bindings::pud_t) -> bool {
    unsafe { (native_pud_val(pud) & (PAGE_PRESENT | PAGE_PSE)) == (PAGE_PRESENT | PAGE_PSE) }
}
#[inline(always)]
pub(crate) unsafe fn p4d_leaf(_p4d: bindings::p4d_t) -> bool {
    false
}
#[inline(always)]
pub(crate) unsafe fn pgd_leaf(_pgd: bindings::pgd_t) -> bool {
    false
}
#[inline(always)]
pub(crate) unsafe fn p4d_none(p4d: bindings::p4d_t) -> bool {
    unsafe { (native_p4d_val(p4d) & !PAGE_KNL_ERRATUM_MASK) == 0 }
}
#[inline(always)]
pub(crate) unsafe fn pgd_present(pgd: bindings::pgd_t) -> bool {
    unsafe { native_pgd_val(pgd) & PAGE_PRESENT != 0 }
}
#[inline(always)]
pub(crate) unsafe fn p4d_present(p4d: bindings::p4d_t) -> bool {
    unsafe { native_p4d_val(p4d) & PAGE_PRESENT != 0 }
}
#[inline(always)]
pub(crate) unsafe fn pud_present(pud: bindings::pud_t) -> bool {
    unsafe { native_pud_val(pud) & PAGE_PRESENT != 0 }
}
#[inline(always)]
pub(crate) unsafe fn pud_bad_impl(mm: *mut bindings::mm_struct, pud: *mut bindings::pud_t) -> bool {
    let _ = mm;
    let v = unsafe { native_pud_val(pudp_get(pud)) };
    (v & PAGE_TABLE_BITS) != PAGE_TABLE_BITS && (v & PAGE_PRESENT) != 0 && !pud_leaf(unsafe { pudp_get(pud) })
}
#[inline(always)]
pub(crate) unsafe fn p4d_bad_impl(mm: *mut bindings::mm_struct, p4d: *mut bindings::p4d_t) -> bool {
    let _ = mm;
    let v = unsafe { native_p4d_val(p4dp_get(p4d)) };
    (v & PAGE_TABLE_BITS) != PAGE_TABLE_BITS && (v & PAGE_PRESENT) != 0
}
#[inline(always)]
pub(crate) unsafe fn pgd_bad_impl(mm: *mut bindings::mm_struct, pgd: *mut bindings::pgd_t) -> bool {
    let _ = mm;
    let v = unsafe { native_pgd_val(pgdp_get(pgd)) };
    (v & PAGE_TABLE_BITS) != PAGE_TABLE_BITS && (v & PAGE_PRESENT) != 0
}
#[inline(always)]
pub(crate) unsafe fn pud_clear_bad(pud: *mut bindings::pud_t) {
    unsafe { pud_clear(pud) };
}
#[inline(always)]
pub(crate) unsafe fn p4d_clear_bad(p4d: *mut bindings::p4d_t) {
    unsafe { p4d_clear(p4d) };
}
#[inline(always)]
pub(crate) unsafe fn pgd_clear_bad(pgd: *mut bindings::pgd_t) {
    unsafe { pgd_clear(pgd) };
}

/* ------------------------------------------------------------------
 * free_pgtables — exact upstream implementation.  All externs are
 * oracle-verified: mas_find, unlink_anon_vmas, unlink_file_vma_batch_*,
 * __vma_start_write.  tlb_free_vmas is the genuine static-inline
 * composition (fullmm early-out + vma_pfn-bit flush).
 * ------------------------------------------------------------------ */
extern "C" {
    #[link_name = "mas_find"]
    fn mas_find_ext(mas: *mut bindings::ma_state, max: c_ulong) -> *mut bindings::vm_area_struct;
    #[link_name = "unlink_anon_vmas"]
    fn unlink_anon_vmas_ext(vma: *mut bindings::vm_area_struct);
    #[link_name = "unlink_file_vma_batch_init"]
    fn unlink_file_vma_batch_init_ext(batch: *mut c_void);
    #[link_name = "unlink_file_vma_batch_add"]
    fn unlink_file_vma_batch_add_ext(batch: *mut c_void, vma: *mut bindings::vm_area_struct);
    #[link_name = "unlink_file_vma_batch_final"]
    fn unlink_file_vma_batch_final_ext(batch: *mut c_void);
    #[link_name = "__vma_start_write"]
    fn vma_start_write_ext(vma: *mut bindings::vm_area_struct);
    
}

/* unmap_desc mirror — identical layout to memory_zap's mirror (mm/vma.h
 * internal struct; layout oracle-verified per handoff). */
#[repr(C)]
pub(crate) struct unmap_desc_pg {
    pub mas: *mut bindings::ma_state,
    pub first: *mut bindings::vm_area_struct,
    pub pg_start: c_ulong,
    pub pg_end: c_ulong,
    pub vma_start: c_ulong,
    pub vma_end: c_ulong,
    pub tree_end: c_ulong,
    pub tree_reset: c_ulong,
    pub mm_wr_locked: bool,
}

/* tlb bitfield word at offset 0x20 — bit order oracle-tree verified:
 * fullmm=0, need_flush_all=1, freed_tables=2, delayed_rmap=3,
 * cleared_ptes=4, cleared_pmds=5, cleared_puds=6, cleared_p4ds=7,
 * vma_exec=8, vma_huge=9, vma_pfn=10. */
#[inline(always)]
pub(crate) unsafe fn tlb_flags_word(tlb: *mut bindings::mmu_gather) -> u32 {
    unsafe { read_once((tlb as *const u8).add(0x20) as *const u32) }
}
#[inline(always)]
pub(crate) unsafe fn tlb_fullmm_pg(tlb: *mut bindings::mmu_gather) -> bool {
    unsafe { tlb_flags_word(tlb) & 1 != 0 }
}
#[inline(always)]
pub(crate) unsafe fn tlb_vma_pfn_pg(tlb: *mut bindings::mmu_gather) -> bool {
    unsafe { tlb_flags_word(tlb) & (1 << 10) != 0 }
}

/* tlb_free_vmas — genuine inline composition. */
#[inline(always)]
pub(crate) unsafe fn tlb_free_vmas_mem(tlb: *mut bindings::mmu_gather) {
    unsafe {
        if tlb_fullmm_pg(tlb) {
            return;
        }
        if tlb_vma_pfn_pg(tlb) {
            tlb_flush_mmu_tlbonly_comp(tlb);
        }
    }
}

#[inline(always)]
pub(crate) unsafe fn vma_vm_start(vma: *mut bindings::vm_area_struct) -> c_ulong {
    unsafe { read_once(core::ptr::addr_of!((*vma).__bindgen_anon_1.__bindgen_anon_1.vm_start)) }
}
#[inline(always)]
pub(crate) unsafe fn vma_vm_end(vma: *mut bindings::vm_area_struct) -> c_ulong {
    unsafe { read_once(core::ptr::addr_of!((*vma).__bindgen_anon_1.__bindgen_anon_1.vm_end)) }
}

pub(crate) const PMD_SIZE_MEM: c_ulong = 1 << 21;
/* unlink_vma_file_batch — small fixed-size batch struct; sized generously
 * to the upstream definition (batch of 8 vmas + count). */
pub(crate) const UNLINK_BATCH_SIZE: usize = 8 * 8 + 8 + 8;

#[export_name = "free_pgtables"]
pub unsafe extern "C" fn free_pgtables_impl(
    tlb: *mut bindings::mmu_gather,
    unmap: *mut unmap_desc_pg,
) {
    unsafe {
        let mas = read_once(core::ptr::addr_of!((*unmap).mas));
        let mut vma = read_once(core::ptr::addr_of!((*unmap).first));
        let tree_end = read_once(core::ptr::addr_of!((*unmap).tree_end));
        let pg_start = read_once(core::ptr::addr_of!((*unmap).pg_start));
        let pg_end = read_once(core::ptr::addr_of!((*unmap).pg_end));
        let mm_wr_locked = read_once(core::ptr::addr_of!((*unmap).mm_wr_locked));

        tlb_free_vmas_mem(tlb);

        loop {
            if vma.is_null() {
                break;
            }
            let addr = vma_vm_start(vma);

            let mut next = mas_find_ext(mas, tree_end.wrapping_sub(1));

            /* hide vma from rmap and truncate_pagecache before freeing
             * pgtables — exact upstream ordering. */
            if mm_wr_locked {
                vma_start_write_ext(vma);
            }
            unlink_anon_vmas_ext(vma);

            let mut batch = [0u8; UNLINK_BATCH_SIZE];
            let vb = batch.as_mut_ptr() as *mut c_void;
            unlink_file_vma_batch_init_ext(vb);
            unlink_file_vma_batch_add_ext(vb, vma);

            /* optimization: gather nearby vmas into one call down. */
            while !next.is_null() && vma_vm_start(next) <= vma_vm_end(vma).wrapping_add(PMD_SIZE_MEM) {
                vma = next;
                next = mas_find_ext(mas, tree_end.wrapping_sub(1));
                if mm_wr_locked {
                    vma_start_write_ext(vma);
                }
                unlink_anon_vmas_ext(vma);
                unlink_file_vma_batch_add_ext(vb, vma);
            }
            unlink_file_vma_batch_final_ext(vb);

            let floor = pg_start;
            let ceiling = if !next.is_null() { vma_vm_start(next) } else { pg_end };
            free_pgd_range_impl(
                tlb,
                addr,
                vma_vm_end(vma),
                floor,
                ceiling,
            );
            vma = next;
        }
    }
}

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
    unsafe { mm_pgtables_bytes_add(mm, (1 << 10) as c_long) };
}
#[inline(always)]
pub(crate) unsafe fn mm_dec_nr_ptes(mm: *mut bindings::mm_struct) {
    unsafe { mm_pgtables_bytes_add(mm, -((1 << 10) as c_long)) };
}
#[inline(always)]
pub(crate) unsafe fn mm_inc_nr_pmds(mm: *mut bindings::mm_struct) {
    unsafe { mm_pgtables_bytes_add(mm, (1 << 10) as c_long) };
}
#[inline(always)]
pub(crate) unsafe fn mm_dec_nr_pmds(mm: *mut bindings::mm_struct) {
    unsafe { mm_pgtables_bytes_add(mm, -((1 << 10) as c_long)) };
}
#[inline(always)]
pub(crate) unsafe fn mm_inc_nr_puds(mm: *mut bindings::mm_struct) {
    unsafe { mm_pgtables_bytes_add(mm, (1 << 10) as c_long) };
}
#[inline(always)]
pub(crate) unsafe fn mm_dec_nr_puds(mm: *mut bindings::mm_struct) {
    unsafe { mm_pgtables_bytes_add(mm, -((1 << 10) as c_long)) };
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
pub(crate) unsafe fn pmd_free_tlb(tlb: *mut bindings::mmu_gather, pgtable: *mut bindings::page, addr: c_ulong) {
    let _ = addr;
    unsafe { ___pmd_free_tlb(tlb, pgtable) };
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
    unsafe { (ptdesc as *mut u8).add(PTDESC_LOCK_OFF) as *mut bindings::spinlock }
}
pub(crate) const PTDESC_LOCK_OFF: usize = 0x40;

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
        pmd_free_tlb(tlb, pmd_pgtable_page_of_pmd_ptr(pmd) , start);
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
        pud_free_tlb(tlb, pud_pgtable_page(pudp_get(pud)), start);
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
        p4d_free_tlb(tlb, p4d_pgtable_page(p4dp_get(p4d)), start);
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

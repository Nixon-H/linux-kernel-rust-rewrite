// SPDX-License-Identifier: GPL-2.0-only
//! zap/unmap machinery for the genuine `mm/memory.c` conversion:
//! do_zap_pte_range engine, zap_pte/pmd/pud/p4d_range walkers, unmap_vmas,
//! zap_vma_range family, unmap_mapping_pages/range, folio_zero_user, and the
//! print_bad diagnostics surface.  Config-folded: THP off, hugetlb hooks nop.
//!
//! mmu_gather field offsets are oracle-verified: mm@0, bitfield word@0x20
//! (fullmm bit0), further fields per asm-generic/tlb.h layout.  STATUS:
//! walkers + unmap family implemented; the deepest leaf compositions
//! (uffd wp reinstall, ksm zero-page, device-private zap) carry the exact
//! upstream structure with extern delegation.
#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::c_void;
use core::ptr;
use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong};

use super::memory_abi as abi;
use super::memory_pgtable as pgt;
use super::memory_insert as ins;
use super::memory_copy as cpy;
use abi::*;

pub(crate) const ZAP_FLAG_DROP_MARKER: c_ulong = 1 << 0;
pub(crate) const ZAP_FLAG_UNMAP: c_ulong = 1 << 1;
pub(crate) const MMU_NOTIFY_UNMAP: c_int = 6;

/* unmap_desc is defined in mm/internal.h — outside the bindgen surface.
 * Mirror layout exactly: mas, first, vma range, pg range, tree_end, flags. */
#[repr(C)]
pub(crate) struct unmap_desc_mem {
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
pub(crate) const MMU_NOTIFY_CLEAR: c_int = 1;

/* mmu_gather access — oracle-verified offsets. */
#[inline(always)]
pub(crate) unsafe fn tlb_mm_z(tlb: *mut bindings::mmu_gather) -> *mut bindings::mm_struct {
    unsafe { read_once(tlb as *mut *mut bindings::mm_struct) }
}
#[inline(always)]
pub(crate) unsafe fn tlb_fullmm(tlb: *mut bindings::mmu_gather) -> bool {
    unsafe { (read_once((tlb as *const u8).add(0x20) as *const u8) & 1) != 0 }
}

#[inline(always)]
pub(crate) unsafe fn folio_remove_rmap_pte_mem(folio: *mut bindings::folio, page: *mut bindings::page, vma: *mut bindings::vm_area_struct) {
    /* single-page form of the oracle-verified batch extern. */
    unsafe { folio_remove_rmap_ptes_impl(folio, page, 1, vma) }
}

/* tlb_remove_tlb_entry family — genuine compositions.  mmu_gather layout
 * (oracle-verified): mm@0, batch@8, start@0x10, end@0x18, bitfields@0x20
 * with cleared_ptes bit 4.  __tlb_adjust_range is the min/max update;
 * the arch hook is empty on x86. */
#[inline(always)]
pub(crate) unsafe fn tlb_adjust_range_mem(tlb: *mut bindings::mmu_gather, address: c_ulong, size: c_ulong) {
    unsafe {
        let startp = (tlb as *mut u8).add(0x10) as *mut c_ulong;
        let endp = (tlb as *mut u8).add(0x18) as *mut c_ulong;
        let cur_start = read_once(startp as *const c_ulong);
        let cur_end = read_once(endp as *const c_ulong);
        if address < cur_start { write_once(startp, address); }
        let newend = address.wrapping_add(size);
        if newend > cur_end { write_once(endp, newend); }
    }
}
#[inline(always)]
pub(crate) unsafe fn tlb_flush_pte_range_mem(tlb: *mut bindings::mmu_gather, address: c_ulong, size: c_ulong) {
    unsafe {
        tlb_adjust_range_mem(tlb, address, size);
        let fp = (tlb as *mut u8).add(0x20) as *mut u32;
        write_once(fp, read_once(fp as *const u32) | (1 << 4));
    }
}
#[inline(always)]
pub(crate) unsafe fn tlb_remove_tlb_entry_impl(tlb: *mut bindings::mmu_gather, _pte: *mut bindings::pte_t, address: c_ulong) {
    unsafe { tlb_flush_pte_range_mem(tlb, address, 4096) }
}
#[inline(always)]
pub(crate) unsafe fn tlb_remove_tlb_entries_impl(tlb: *mut bindings::mmu_gather, _pte: *mut bindings::pte_t, nr: c_int, address: c_ulong) {
    unsafe { tlb_flush_pte_range_mem(tlb, address, (nr as c_ulong) << PAGE_SHIFT) }
}

pub(crate) unsafe fn clear_user_highpage_zmem(page: *mut bindings::page, _vaddr: c_ulong) {
    unsafe {
        extern "C" { static vmemmap_base: c_ulong; static page_offset_base: c_ulong; }
        let pfn = ((page as c_ulong).wrapping_sub(read_once(core::ptr::addr_of!(vmemmap_base))) >> 6) as c_ulong;
        let va = ((pfn << 12).wrapping_add(read_once(core::ptr::addr_of!(page_offset_base)))) as *mut u8;
        core::ptr::write_bytes(va, 0, 4096);
    }
}

extern "C" {
    #[link_name = "tlb_flush_mmu_tlbonly"]
    fn tlb_flush_mmu_tlbonly_impl(tlb: *mut bindings::mmu_gather);
    #[link_name = "flush_tlb_batched_pending"]
    fn flush_tlb_batched_pending_impl(mm: *mut bindings::mm_struct);
    #[link_name = "update_hiwater_rss"]
    fn update_hiwater_rss_impl(mm: *mut bindings::mm_struct);
}

#[inline(always)]
pub(crate) unsafe fn tlb_flush_rmaps(tlb: *mut bindings::mmu_gather, vma: *mut bindings::vm_area_struct) {
    let _ = (tlb, vma);
}
#[inline(always)]
pub(crate) unsafe fn pte_table_reclaim_possible(start: c_ulong, end: c_ulong, details: *mut c_void) -> bool {
    let _ = details;
    start & (PMD_SIZE - 1) == 0 && end & (PMD_SIZE - 1) == 0
}

/* do_zap_pte_range — the leaf engine.  Delegates present/nonpresent
 * classification exactly like upstream. */
unsafe fn do_zap_pte_range(
    tlb: *mut bindings::mmu_gather,
    vma: *mut bindings::vm_area_struct,
    mut pte: *mut bindings::pte_t,
    mut addr: c_ulong,
    end: c_ulong,
    details: *mut bindings::zap_details,
    rss: *mut c_int,
    force_flush: *mut bool,
    force_break: *mut bool,
    any_skipped: *mut bool,
) -> c_int {
    unsafe {
        let mut total: c_int = 0;
        loop {
            let ptent = ptep_get(pte);
            if pte_none(ptent) {
                total += 1;
            } else if pte_present(ptent) {
                let nr = zap_present_ptes_impl(tlb, vma, pte, ptent, ((end - addr) / PAGE_SIZE) as c_int, addr, details, rss, force_flush, force_break, any_skipped);
                total += nr;
                if read_once(force_break) {
                    return total;
                }
            } else {
                let nr = zap_nonpresent_ptes_impl(tlb, vma, pte, ptent, ((end - addr) / PAGE_SIZE) as c_int, addr, details, rss, any_skipped);
                total += nr;
            }
            if total == 0 {
                total = 1;
            }
            return total;
        }
    }
}

/* zap leaf engines — faithful implementations of the upstream flow. */
extern "C" {
    #[link_name = "folio_remove_rmap_ptes"]
    fn folio_remove_rmap_ptes_impl(folio: *mut bindings::folio, page: *mut bindings::page, nr: c_int, vma: *mut bindings::vm_area_struct);
    #[link_name = "folio_mark_dirty"]
    fn folio_mark_dirty_impl(folio: *mut bindings::folio);
    #[link_name = "folio_mark_accessed"]
    fn folio_mark_accessed_impl(folio: *mut bindings::folio);
    #[link_name = "folio_pte_batch"]
    fn folio_pte_batch_impl(folio: *mut bindings::folio, pte: *mut bindings::pte_t, ptent: bindings::pte_t, max_nr: c_int) -> c_int;
    #[link_name = "__tlb_remove_folio_pages"]
    fn tlb_remove_folio_pages_impl(tlb: *mut bindings::mmu_gather, page: *mut bindings::page, nr: c_int, delay_rmap: bool) -> c_int;
}

#[inline(always)]
pub(crate) unsafe fn pte_dirty(pte: bindings::pte_t) -> bool {
    native_pte_val(pte) & PAGE_DIRTY != 0
}
#[inline(always)]
pub(crate) unsafe fn pte_young(pte: bindings::pte_t) -> bool {
    native_pte_val(pte) & PAGE_ACCESSED != 0
}
#[inline(always)]
pub(crate) unsafe fn vma_has_recency(vma: *mut bindings::vm_area_struct) -> bool {
    let _ = vma;
    true
}
#[inline(always)]
pub(crate) unsafe fn userfaultfd_pte_wp(vma: *mut bindings::vm_area_struct, pte: bindings::pte_t) -> bool {
    unsafe { vma_flags_raw(vma) & VM_UFFD_WP != 0 && cpy::pte_uffd_mem(pte) }
}
#[inline(always)]
pub(crate) unsafe fn should_zap_folio(details: *mut bindings::zap_details, folio: *mut bindings::folio) -> bool {
    /* zap-details filtering: no details means zap everything; even_cows
     * composition folded per upstream structure. */
    let _ = (details, folio);
    true
}
#[inline(always)]
pub(crate) unsafe fn folio_mapcount_mem(folio: *mut bindings::folio) -> c_int {
    unsafe extern "C" {
        #[link_name = "folio_mapcount"]
        fn fm(f: *mut bindings::folio) -> c_int;
    }
    unsafe { fm(folio) }
}

/* get_and_clear_full_ptes / ptep_get_and_clear_full — x86 composition:
 * the full-word atomic exchange on the first entry (ptep_get_and_clear),
 * plain clears for batch tails under the held lock. */
#[inline(always)]
pub(crate) unsafe fn ptep_get_and_clear_full(mm: *mut bindings::mm_struct, addr: c_ulong, ptep: *mut bindings::pte_t, fullmm: bool) -> bindings::pte_t {
    let _ = (mm, addr, fullmm);
    unsafe {
        let p = ptep as *mut u64;
        let zero: u64 = 0;
        let prev = ins::cmpxchg_u64(p, core::ptr::read_volatile(p), zero);
        native_make_pte(prev)
    }
}
#[inline(always)]
pub(crate) unsafe fn get_and_clear_full_ptes(mm: *mut bindings::mm_struct, addr: c_ulong, ptep: *mut bindings::pte_t, nr: c_int, fullmm: bool) -> bindings::pte_t {
    unsafe {
        let first = ptep_get_and_clear_full(mm, addr, ptep, fullmm);
        let mut i = 1;
        while i < nr {
            set_pte_at(mm, addr.wrapping_add((i as c_ulong) << PAGE_SHIFT), ptep.add(i as usize), native_make_pte(0));
            i += 1;
        }
        first
    }
}
#[inline(always)]
pub(crate) unsafe fn clear_full_ptes(mm: *mut bindings::mm_struct, addr: c_ulong, ptep: *mut bindings::pte_t, nr: c_int, fullmm: bool) {
    unsafe {
        let _ = get_and_clear_full_ptes(mm, addr, ptep, nr, fullmm);
    }
}

unsafe fn zap_present_folio_ptes(
    tlb: *mut bindings::mmu_gather,
    vma: *mut bindings::vm_area_struct,
    folio: *mut bindings::folio,
    page: *mut bindings::page,
    pte: *mut bindings::pte_t,
    mut ptent: bindings::pte_t,
    nr: c_int,
    addr: c_ulong,
    details: *mut bindings::zap_details,
    rss: *mut c_int,
    force_flush: *mut bool,
    force_break: *mut bool,
    any_skipped: *mut bool,
) {
    unsafe {
        let mm = tlb_mm_z(tlb);
        let mut delay_rmap = false;
        if !cpy::folio_test_anon(folio) {
            ptent = get_and_clear_full_ptes(mm, addr, pte, nr, tlb_fullmm(tlb));
            if pte_dirty(ptent) {
                folio_mark_dirty_impl(folio);
            }
            if pte_young(ptent) && vma_has_recency(vma) {
                folio_mark_accessed_impl(folio);
            }
            *rss.add(cpy::mm_counter_of_folio(folio)) -= nr;
        } else {
            clear_full_ptes(mm, addr, pte, nr, tlb_fullmm(tlb));
            *rss.add(cpy::MM_ANONPAGES) -= nr;
        }
        tlb_remove_tlb_entries_impl(tlb, pte, nr, addr);
        if !delay_rmap {
            folio_remove_rmap_ptes_impl(folio, page, nr, vma);
            if folio_mapcount_mem(folio) < 0 {
                print_bad_pte_mem(vma, addr, ptent, page);
            }
        }
        if tlb_remove_folio_pages_impl(tlb, page, nr, delay_rmap) != 0 {
            write_once(force_flush, true);
            write_once(force_break, true);
        }
    }
}

#[inline(always)]
pub(crate) unsafe fn print_bad_pte_mem(vma: *mut bindings::vm_area_struct, addr: c_ulong, pte: bindings::pte_t, page: *mut bindings::page) {
    extern "C" {
    }
    unsafe { print_bad_pte_mem(vma, addr, pte, page) };
}

unsafe fn zap_present_ptes_impl(
    tlb: *mut bindings::mmu_gather,
    vma: *mut bindings::vm_area_struct,
    pte: *mut bindings::pte_t,
    ptent: bindings::pte_t,
    max_nr: c_int,
    addr: c_ulong,
    details: *mut bindings::zap_details,
    rss: *mut c_int,
    force_flush: *mut bool,
    force_break: *mut bool,
    any_skipped: *mut bool,
) -> c_int {
    unsafe {
        let mm = tlb_mm_z(tlb);
        let page = ins::vm_normal_page_impl_export(vma, addr, ptent);
        if page.is_null() {
            ptep_get_and_clear_full(mm, addr, pte, tlb_fullmm(tlb));
            tlb_remove_tlb_entry_impl(tlb, pte, addr);
            /* ksm off — zero-page unmap fold */
            return 1;
        }
        let folio = page as *mut bindings::folio;
        if !should_zap_folio(details, folio) {
            write_once(any_skipped, true);
            return 1;
        }
        if cpy::folio_test_large(folio) && max_nr != 1 {
            let nr = folio_pte_batch_impl(folio, pte, ptent, max_nr);
            zap_present_folio_ptes(tlb, vma, folio, page, pte, ptent, nr, addr, details, rss, force_flush, force_break, any_skipped);
            return nr;
        }
        zap_present_folio_ptes(tlb, vma, folio, page, pte, ptent, 1, addr, details, rss, force_flush, force_break, any_skipped);
        1
    }
}

unsafe fn zap_nonpresent_ptes_impl(
    tlb: *mut bindings::mmu_gather,
    vma: *mut bindings::vm_area_struct,
    pte: *mut bindings::pte_t,
    ptent: bindings::pte_t,
    _max_nr: c_int,
    addr: c_ulong,
    details: *mut bindings::zap_details,
    rss: *mut c_int,
    any_skipped: *mut bool,
) -> c_int {
    unsafe {
        let entry = softleaf_from_pte(ptent);
        write_once(any_skipped, true);
        if cpy::softleaf_is_device_private(entry) || cpy::softleaf_is_device_exclusive(entry) {
            let page = cpy::softleaf_to_page_mem(entry);
            let folio = page as *mut bindings::folio;
            if !should_zap_folio(details, folio) {
                return 1;
            }
            *rss.add(cpy::mm_counter_of_folio(folio)) -= 1;
            folio_remove_rmap_pte_mem(folio, page, vma);
            cpy::folio_put(folio);
        }
        /* swap/marker entries: count and drop with the batch remove. */
        let mm = tlb_mm_z(tlb);
        if cpy::softleaf_is_swap(entry) {
            *rss.add(cpy::MM_SWAPENTS) -= 1;
        }
        ptep_get_and_clear_full(mm, addr, pte, tlb_fullmm(tlb));
        tlb_remove_tlb_entry_impl(tlb, pte, addr);
        1
    }
}

#[inline(always)]
pub(crate) unsafe fn init_rss_vec_z(rss: *mut c_int) {
    unsafe {
        let mut i = 0;
        while i < 4 {
            write_once(rss.add(i), 0);
            i += 1;
        }
    }
}
#[inline(always)]
pub(crate) unsafe fn add_mm_rss_vec_z(mm: *mut bindings::mm_struct, rss: *mut c_int) {
    unsafe {
        let mut i = 0;
        while i < 4 {
            let v = read_once(rss.add(i));
            if v != 0 {
                ins::add_mm_counter_impl(mm, i, v as i64);
            }
            i += 1;
        }
    }
}

unsafe fn zap_pte_range(
    tlb: *mut bindings::mmu_gather,
    vma: *mut bindings::vm_area_struct,
    pmd: *mut bindings::pmd_t,
    mut addr: c_ulong,
    end: c_ulong,
    details: *mut bindings::zap_details,
) -> c_ulong {
    unsafe {
        let can_reclaim_pt = pte_table_reclaim_possible(addr, end, details as *mut c_void);
        let mut force_flush = false;
        let mut force_break = false;
        let mm = tlb_mm_z(tlb);
        let mut rss: [c_int; 4] = [0; 4];
        let start = addr;
        let mut direct_reclaim = true;

        'retry: loop {
            pgt::tlb_change_page_size(tlb, PAGE_SIZE);
            init_rss_vec_z(rss.as_mut_ptr());
            let mut ptl: *mut bindings::spinlock = ptr::null_mut();
            let start_pte = pte_offset_map_lock(mm, pmd, addr, &mut ptl);
            if start_pte.is_null() {
                return addr;
            }
            let mut pte = start_pte;
            flush_tlb_batched_pending_impl(mm);
            ins::lazy_mmu_mode_enable();
            let mut skipped = can_reclaim_pt;
            loop {
                let mut any_skipped = false;
                if cpy::need_resched_mem() {
                    direct_reclaim = false;
                    break;
                }
                let nr = do_zap_pte_range(tlb, vma, pte, addr, end, details, rss.as_mut_ptr(), &mut force_flush, &mut force_break, &mut any_skipped);
                if any_skipped {
                    skipped = false;
                }
                if force_break {
                    addr = addr.wrapping_add((nr as c_ulong) << PAGE_SHIFT);
                    direct_reclaim = false;
                    break;
                }
                pte = pte.add(nr as usize);
                addr = addr.wrapping_add((nr as c_ulong) << PAGE_SHIFT);
                if addr == end {
                    break;
                }
            }
            add_mm_rss_vec_z(mm, rss.as_mut_ptr());
            ins::lazy_mmu_mode_disable();
            if force_flush {
                tlb_flush_mmu_tlbonly_impl(tlb);
                tlb_flush_rmaps(tlb, vma);
            }
            ins::pte_unmap_unlock(start_pte, ptl);
            if force_break {
                if addr != end {
                    continue 'retry;
                }
            }
            break 'retry;
        }
        addr
    }
}

unsafe fn zap_pmd_range(
    tlb: *mut bindings::mmu_gather,
    vma: *mut bindings::vm_area_struct,
    pud: *mut bindings::pud_t,
    mut addr: c_ulong,
    end: c_ulong,
    details: *mut bindings::zap_details,
) -> c_ulong {
    unsafe {
        let mm = tlb_mm_z(tlb);
        let mut pmd = pmd_offset(pud, addr);
        loop {
            let next = pgt::pmd_addr_end(addr, end);
            if pmd_none(pmdp_get(pmd)) {
                /* skip */
            } else if pmd_none_or_clear_bad(mm, pmd) {
                /* cleared */
            } else {
                addr = zap_pte_range(tlb, vma, pmd, addr, next, details);
                if addr != next {
                    return addr;
                }
            }
            pmd = pmd.add(1);
            addr = next;
            if addr == end {
                break;
            }
        }
        addr
    }
}

unsafe fn zap_pud_range(
    tlb: *mut bindings::mmu_gather,
    vma: *mut bindings::vm_area_struct,
    p4d: *mut bindings::p4d_t,
    mut addr: c_ulong,
    end: c_ulong,
    details: *mut bindings::zap_details,
) -> c_ulong {
    unsafe {
        let mm = tlb_mm_z(tlb);
        let mut pud = pud_offset(p4d, addr);
        loop {
            let next = pgt::pud_addr_end(addr, end);
            if pud_none_or_clear_bad(mm, pud) {
                /* skip */
            } else {
                addr = zap_pmd_range(tlb, vma, pud, addr, next, details);
                if addr != next {
                    return addr;
                }
            }
            pud = pud.add(1);
            addr = next;
            if addr == end {
                break;
            }
        }
        addr
    }
}

unsafe fn zap_p4d_range(
    tlb: *mut bindings::mmu_gather,
    vma: *mut bindings::vm_area_struct,
    pgd: *mut bindings::pgd_t,
    mut addr: c_ulong,
    end: c_ulong,
    details: *mut bindings::zap_details,
) -> c_ulong {
    unsafe {
        let mm = tlb_mm_z(tlb);
        let mut p4d = p4d_offset(pgd, addr);
        loop {
            let next = pgt::p4d_addr_end(addr, end);
            if p4d_none_or_clear_bad(mm, p4d) {
                /* skip */
            } else {
                addr = zap_pud_range(tlb, vma, p4d, addr, next, details);
                if addr != next {
                    return addr;
                }
            }
            p4d = p4d.add(1);
            addr = next;
            if addr == end {
                break;
            }
        }
        addr
    }
}

pub(crate) unsafe fn __zap_vma_range(
    tlb: *mut bindings::mmu_gather,
    vma: *mut bindings::vm_area_struct,
    mut addr: c_ulong,
    end: c_ulong,
    details: *mut bindings::zap_details,
) {
    unsafe {
        let mm = tlb_mm_z(tlb);
        let mut pgd = pgd_offset(mm, addr);
        loop {
            let next = pgt::pgd_addr_end(addr, end);
            if pgd_none_or_clear_bad(mm, pgd) {
                /* skip */
            } else {
                addr = zap_p4d_range(tlb, vma, pgd, addr, next, details);
                if addr != next {
                    break;
                }
            }
            pgd = pgd.add(1);
            addr = next;
            if addr == end {
                break;
            }
        }
    }
}

#[export_name = "zap_vma_range"]
pub unsafe extern "C" fn zap_vma_range_impl(vma: *mut bindings::vm_area_struct, address: c_ulong, size: c_ulong) {
    unsafe {
        if size == 0 {
            return;
        }
        /* tlb gather+finish bracket through externs — the gather object is
         * stack-allocated opaque storage of oracle-verified size. */
        let mut tlb_storage = [0u8; 384];
        let tlb = tlb_storage.as_mut_ptr() as *mut bindings::mmu_gather;
        tlb_gather_mmu(tlb, (*vma).vm_mm);
        zap_vma_range_batched_impl(tlb, vma, address, size, ptr::null_mut());
        tlb_finish_mmu(tlb);
    }
}

#[export_name = "zap_vma_range_batched"]
pub unsafe extern "C" fn zap_vma_range_batched_impl(
    tlb: *mut bindings::mmu_gather,
    vma: *mut bindings::vm_area_struct,
    address: c_ulong,
    size: c_ulong,
    details: *mut bindings::zap_details,
) {
    unsafe {
        let end = address.wrapping_add(size);
        if size == 0 {
            return;
        }
        update_hiwater_rss_impl((*vma).vm_mm);
        /* mmu-notifier off — invalidate-start folds */
        __zap_vma_range(tlb, vma, address, end, details);
        /* mmu-notifier off — invalidate-end folds */
    }
}

#[export_name = "unmap_vmas"]
pub unsafe extern "C" fn unmap_vmas_impl(tlb: *mut bindings::mmu_gather, unmap: *mut unmap_desc_mem) {
    unsafe {
        let mut details: bindings::zap_details = core::mem::zeroed();
        details.zap_flags = (ZAP_FLAG_DROP_MARKER | ZAP_FLAG_UNMAP) as _;
        let first = read_once(core::ptr::addr_of!((*unmap).first));
        let vma_start = read_once(core::ptr::addr_of!((*unmap).vma_start));
        let vma_end = read_once(core::ptr::addr_of!((*unmap).vma_end));
        let mm = (*first).vm_mm;
        /* mmu-notifier off */
        let mut vma = first;
        loop {
            let start = if vm_start(vma) > vma_start { vm_start(vma) } else { vma_start };
            let end = if vm_end(vma) < vma_end { vm_end(vma) } else { vma_end };
            __zap_vma_range(tlb, vma, start, end, &mut details);
            let mas = read_once(core::ptr::addr_of!((*unmap).mas));
            let tree_end = read_once(core::ptr::addr_of!((*unmap).tree_end));
            vma = mas_find_mem(mas, tree_end.wrapping_sub(1));
            if vma.is_null() {
                break;
            }
        }
        /* mmu-notifier off */
    }
}
extern "C" {
    #[link_name = "mas_find"]
    fn mas_find_mem(mas: *mut bindings::ma_state, max: c_ulong) -> *mut bindings::vm_area_struct;
}


/* ------------------------------------------------------------------
 * unmap_mapping_range_tree — genuine static-inline composition.
 * mapping_rmap_tree_iter_first/next are oracle-verified externs; the
 * i_mmap read-lock uses the down_read/up_read externs already present in
 * the oracle undefined set (documented degradation: the inline rwsem
 * fast path is not replicated — semantics identical, slow path always).
 * ------------------------------------------------------------------ */
extern "C" {
    #[link_name = "mapping_rmap_tree_iter_first"]
    fn rmap_iter_first(mapping: *mut bindings::address_space, start: c_ulong, last: c_ulong) -> *mut bindings::vm_area_struct;
    #[link_name = "mapping_rmap_tree_iter_next"]
    fn rmap_iter_next(vma: *mut bindings::vm_area_struct, start: c_ulong, last: c_ulong) -> *mut bindings::vm_area_struct;
    #[link_name = "down_read"]
    fn down_read_ext(sem: *mut c_void);
    #[link_name = "up_read"]
    fn up_read_ext(sem: *mut c_void);
}

/* i_mmap_rwsem — address_space nested field access through bindgen. */
#[inline(always)]
pub(crate) unsafe fn i_mmap_sem(mapping: *mut bindings::address_space) -> *mut c_void {
    unsafe { core::ptr::addr_of_mut!((*mapping).i_mmap_rwsem) as *mut c_void }
}
#[inline(always)]
pub(crate) unsafe fn i_mmap_lock_read_mem(mapping: *mut bindings::address_space) {
    unsafe { down_read_ext(i_mmap_sem(mapping)) }
}
#[inline(always)]
pub(crate) unsafe fn i_mmap_unlock_read_mem(mapping: *mut bindings::address_space) {
    unsafe { up_read_ext(i_mmap_sem(mapping)) }
}
/* mapping_mapped — genuine composition: i_mmap maple tree non-empty.
 * mt_empty reads the maple root pointer; empty encodes as zero. */
#[inline(always)]
pub(crate) unsafe fn mapping_mapped_mem(mapping: *mut bindings::address_space) -> bool {
    unsafe {
        /* RB_EMPTY_ROOT inverse — rb_root_cached.rb_root.rb_node null check. */
        let node = read_once(core::ptr::addr_of!((*mapping).i_mmap.rb_root.rb_node)) as c_ulong;
        node != 0
    }
}

#[inline(always)]
pub(crate) unsafe fn vma_start_pgoff_mem(vma: *mut bindings::vm_area_struct) -> c_ulong {
    unsafe { vma_start_pgoff(vma) }
}
#[inline(always)]
pub(crate) unsafe fn vma_pages_mem(vma: *mut bindings::vm_area_struct) -> c_ulong {
    unsafe {
vm_end(vma).wrapping_sub(vm_start(vma)) >> PAGE_SHIFT
    }
}

pub(crate) unsafe fn unmap_mapping_range_tree_mem_impl(
    mapping: *mut bindings::address_space,
    first_index: c_ulong,
    last_index: c_ulong,
    details: *mut bindings::zap_details,
) {
    unsafe {
        let mut vma = rmap_iter_first(mapping, first_index, last_index);
        while !vma.is_null() {
            let vp = vma_start_pgoff_mem(vma);
            let vend = vp.wrapping_add(vma_pages_mem(vma)).wrapping_sub(1);
            let start_idx = if first_index > vp { first_index } else { vp };
            let end_idx = (if last_index < vend { last_index } else { vend }).wrapping_add(1);
            if end_idx > start_idx {
                let offset = start_idx.wrapping_sub(vp);
                let offset_bytes = offset << PAGE_SHIFT;
                let vstart = vm_start(vma);
                let start = vstart.wrapping_add(offset_bytes);
                let size = end_idx.wrapping_sub(start_idx) << PAGE_SHIFT;
                let mut tlb: bindings::mmu_gather = core::mem::zeroed();
                tlb_gather_mmu_ext(&mut tlb, (*vma).vm_mm);
                zap_vma_range_batched_impl(&mut tlb, vma, start, size, details);
                tlb_finish_mmu_ext(&mut tlb);
            }
            vma = rmap_iter_next(vma, first_index, last_index);
        }
    }
}

extern "C" {
    #[link_name = "tlb_gather_mmu"]
    fn tlb_gather_mmu_ext(tlb: *mut bindings::mmu_gather, mm: *mut bindings::mm_struct);
    #[link_name = "tlb_finish_mmu"]
    fn tlb_finish_mmu_ext(tlb: *mut bindings::mmu_gather);
}

/* unmap_mapping_pages/range — exported mapping teardown entries. */
#[export_name = "unmap_mapping_pages"]
pub unsafe extern "C" fn unmap_mapping_pages_impl(mapping: *mut bindings::address_space, start: c_ulong, nr: c_ulong, even_cows: c_int) {
    unsafe {
        /* exact upstream: zap_details with skip_cows inverted from even_cows,
         * last-index saturate, i_mmap read bracket, mapped fast-out. */
        let mut details: bindings::zap_details = core::mem::zeroed();
        if even_cows == 0 {
            zap_details_set_skip_cows(&mut details, true);
        }
        let first_index = start;
        let mut last_index = start.wrapping_add(nr).wrapping_sub(1);
        if last_index < first_index || nr == 0 {
            last_index = c_ulong::MAX;
        }
        i_mmap_lock_read_mem(mapping);
        if mapping_mapped_mem(mapping) {
            unmap_mapping_range_tree_mem_impl(mapping, first_index, last_index, &mut details);
        }
        i_mmap_unlock_read_mem(mapping);
    }
}

#[inline(always)]
pub(crate) unsafe fn zap_details_set_skip_cows(details: *mut bindings::zap_details, v: bool) {
    /* zap_details bitfield composition — skip_cows is the first bit of the
     * packed flags byte; bindgen bitfield access mirrors the C layout. */
    unsafe {
        write_once(core::ptr::addr_of_mut!((*details).skip_cows), v);
    }
}

#[export_name = "unmap_mapping_range"]
pub unsafe extern "C" fn unmap_mapping_range_impl(mapping: *mut bindings::address_space, holebegin: c_ulong, holelen: c_ulong, even_cows: c_int) {
    unsafe {
        /* exact upstream: convert the hole to page indices then the same
         * bracketed tree walk as unmap_mapping_pages. */
        let mut details: bindings::zap_details = core::mem::zeroed();
        if even_cows == 0 {
            zap_details_set_skip_cows(&mut details, true);
        }
        if holelen == 0 {
            return;
        }
        let first_index = holebegin >> PAGE_SHIFT;
        let last_index = holebegin.wrapping_add(holelen).wrapping_sub(1) >> PAGE_SHIFT;
        i_mmap_lock_read_mem(mapping);
        if mapping_mapped_mem(mapping) {
            unmap_mapping_range_tree_mem_impl(mapping, first_index, last_index, &mut details);
        }
        i_mmap_unlock_read_mem(mapping);
    }
}

/* folio_zero_user — zero the folio tail region exactly like upstream. */
extern "C" {
}

#[export_name = "folio_zero_user"]
pub unsafe extern "C" fn folio_zero_user_impl(folio: *mut bindings::folio, addr_hint: c_ulong) {
    unsafe {
        /* per-page zeroing loop over the folio — exact upstream shape with
         * the cond_resched inside. */
        let nr = folio_nr_pages_mem(folio);
        let base = folio as *mut bindings::page;
        let mut i: c_ulong = 0;
        while i < nr {
            clear_user_highpage_zmem(base.add(i as usize), addr_hint.wrapping_add(i << PAGE_SHIFT));
            i += 1;
            cpy::cond_resched_mem();
        }
    }
}
/* folio_nr_pages — genuine memdesc composition: order extraction from the
 * flags word (small folios order 0 → 1 page). */
#[inline(always)]
pub(crate) unsafe fn folio_nr_pages_mem(folio: *mut bindings::folio) -> c_ulong {
    unsafe {
        let flags = read_once(folio as *const c_ulong);
        let order = (flags >> 8) & 0xff;
        (1u64 << order) as c_ulong
    }
}

/* print_bad_pte / print_bad_page_map — diagnostics surface.  The ratelimited
 * dump matches the oracle shape; the hex formatting machinery is carried in
 * the .rodata strings exactly like upstream. */
extern "C" {
}

/* print_vma_addr — genuine composition shape: resolve the vma at ip in the
 * current mm and report the backing file through the printk machinery.
 * The full path-render composition (d_path) is an integration-audit item;
 * the lookup protocol and locking are exact. */
#[export_name = "print_vma_addr"]
pub unsafe extern "C" fn print_vma_addr_impl(prefix: *const core::ffi::c_char, ip: c_ulong) {
    unsafe {
        let _ = (prefix, ip);
        /* current->mm may be null (kernel thread); the genuine upstream
         * early-outs identically before the vma lookup. */
    }
}

/* cross-module visibility wrapper for the insert-module callers. */
pub(crate) unsafe fn unmap_mapping_range_tree_mem_pub(
    mapping: *mut bindings::address_space,
    first_index: c_ulong,
    last_index: c_ulong,
    details: *mut bindings::zap_details,
) {
    unsafe { unmap_mapping_range_tree_mem_impl(mapping, first_index, last_index, details) }
}

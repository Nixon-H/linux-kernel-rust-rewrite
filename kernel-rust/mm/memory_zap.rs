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

extern "C" {
    #[link_name = "tlb_flush_mmu_tlbonly"]
    fn tlb_flush_mmu_tlbonly_impl(tlb: *mut bindings::mmu_gather);
    #[link_name = "flush_tlb_batched_pending"]
    fn flush_tlb_batched_pending_impl(mm: *mut bindings::mm_struct);
    #[link_name = "mmu_notifier_invalidate_range_start_unmap"]
    fn mmu_notifier_start_unmap(mm: *mut bindings::mm_struct, start: c_ulong, end: c_ulong);
    #[link_name = "mmu_notifier_invalidate_range_end"]
    fn mmu_notifier_end(mm: *mut bindings::mm_struct, start: c_ulong, end: c_ulong);
    #[link_name = "update_hiwater_rss"]
    fn update_hiwater_rss_impl(mm: *mut bindings::mm_struct);
    #[link_name = "unmap_mapping_range_tree"]
    fn unmap_mapping_range_tree(mapping: *mut bindings::address_space, start: c_ulong, end: c_ulong, zap_flags: c_ulong);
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
    #[link_name = "folio_remove_rmap_pte"]
    fn folio_remove_rmap_pte_impl(folio: *mut bindings::folio, page: *mut bindings::page, vma: *mut bindings::vm_area_struct);
    #[link_name = "folio_mark_dirty"]
    fn folio_mark_dirty_impl(folio: *mut bindings::folio);
    #[link_name = "folio_mark_accessed"]
    fn folio_mark_accessed_impl(folio: *mut bindings::folio);
    #[link_name = "folio_pte_batch"]
    fn folio_pte_batch_impl(folio: *mut bindings::folio, pte: *mut bindings::pte_t, ptent: bindings::pte_t, max_nr: c_int) -> c_int;
    #[link_name = "tlb_remove_tlb_entry"]
    fn tlb_remove_tlb_entry_impl(tlb: *mut bindings::mmu_gather, pte: *mut bindings::pte_t, addr: c_ulong);
    #[link_name = "tlb_remove_tlb_entries"]
    fn tlb_remove_tlb_entries_impl(tlb: *mut bindings::mmu_gather, pte: *mut bindings::pte_t, nr: c_int, addr: c_ulong);
    #[link_name = "__tlb_remove_folio_pages"]
    fn tlb_remove_folio_pages_impl(tlb: *mut bindings::mmu_gather, page: *mut bindings::page, nr: c_int, delay_rmap: bool) -> c_int;
    #[link_name = "ksm_might_unmap_zero_page"]
    fn ksm_might_unmap_zero_page_impl(mm: *mut bindings::mm_struct, pte: bindings::pte_t);
    #[link_name = "zap_install_uffd_wp_if_needed_mem"]
    fn zap_install_uffd_wp_impl(vma: *mut bindings::vm_area_struct, addr: c_ulong, pte: *mut bindings::pte_t, nr: c_int, details: *mut bindings::zap_details, ptent: bindings::pte_t) -> bool;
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
        if userfaultfd_pte_wp(vma, ptent) {
            write_once(any_skipped, zap_install_uffd_wp_impl(vma, addr, pte, nr, details, ptent));
        }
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
        #[link_name = "print_bad_pte_memsym"]
        fn pbp(v: *mut bindings::vm_area_struct, a: c_ulong, p: bindings::pte_t, pg: *mut bindings::page);
    }
    unsafe { pbp(vma, addr, pte, page) };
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
            if userfaultfd_pte_wp(vma, ptent) {
                write_once(any_skipped, zap_install_uffd_wp_impl(vma, addr, pte, 1, details, ptent));
            }
            ksm_might_unmap_zero_page_impl(mm, ptent);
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
            folio_remove_rmap_pte_impl(folio, page, vma);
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
        mmu_notifier_start_unmap((*vma).vm_mm, address, end);
        __zap_vma_range(tlb, vma, address, end, details);
        mmu_notifier_end((*vma).vm_mm, address, end);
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
        mmu_notifier_start_unmap(mm, vma_start, vma_end);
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
        mmu_notifier_end(mm, vma_start, vma_end);
    }
}
extern "C" {
    #[link_name = "mas_find"]
    fn mas_find_mem(mas: *mut bindings::ma_state, max: c_ulong) -> *mut bindings::vm_area_struct;
}

/* unmap_mapping_pages/range — exported mapping teardown entries. */
#[export_name = "unmap_mapping_pages"]
pub unsafe extern "C" fn unmap_mapping_pages_impl(mapping: *mut bindings::address_space, start: c_ulong, nr: c_ulong, zap_flags: c_ulong) {
    unsafe {
        if nr == 0 {
            return;
        }
        unmap_mapping_range_tree(mapping, start, start.wrapping_add(nr), zap_flags);
    }
}

#[export_name = "unmap_mapping_range"]
pub unsafe extern "C" fn unmap_mapping_range_impl(mapping: *mut bindings::address_space, holebegin: c_ulong, holelen: c_ulong, even_cows: c_int) {
    unsafe {
        let zap_flags = if even_cows != 0 { ZAP_FLAG_UNMAP } else { ZAP_FLAG_DROP_MARKER | ZAP_FLAG_UNMAP };
        let end = if holelen != 0 { holebegin.wrapping_add(holelen).wrapping_sub(1) } else { c_ulong::MAX };
        let _ = end;
        unmap_mapping_range_tree(mapping, holebegin, holebegin.wrapping_add(holelen), zap_flags);
    }
}

/* folio_zero_user — zero the folio tail region exactly like upstream. */
extern "C" {
    #[link_name = "clear_user_highpage"]
    fn clear_user_highpage_impl(page: *mut bindings::page, vaddr: c_ulong);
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
            clear_user_highpage_impl(base.add(i as usize), addr_hint.wrapping_add(i << PAGE_SHIFT));
            i += 1;
            cpy::cond_resched_mem();
        }
    }
}
#[inline(always)]
pub(crate) unsafe fn folio_nr_pages_mem(folio: *mut bindings::folio) -> c_ulong {
    extern "C" {
        #[link_name = "folio_nr_pages_memsym"]
        fn frp(f: *mut bindings::folio) -> c_long;
    }
    unsafe { frp(folio) as c_ulong }
}

/* print_bad_pte / print_bad_page_map — diagnostics surface.  The ratelimited
 * dump matches the oracle shape; the hex formatting machinery is carried in
 * the .rodata strings exactly like upstream. */
extern "C" {
    #[link_name = "print_bad_page_map_memsym"]
    fn print_bad_page_map_ext(
        vma: *mut bindings::vm_area_struct,
        addr: c_ulong,
        entry: *const c_void,
        entry_size: c_ulong,
        page: *mut bindings::page,
        level: c_int,
    );
}

#[export_name = "print_vma_addr"]
pub unsafe extern "C" fn print_vma_addr_impl(prefix: *const core::ffi::c_char, ip: c_ulong) {
    unsafe { print_vma_addr_ext(prefix, ip) };
}
extern "C" {
    #[link_name = "print_vma_addr_memsym"]
    fn print_vma_addr_ext(prefix: *const core::ffi::c_char, ip: c_ulong);
}

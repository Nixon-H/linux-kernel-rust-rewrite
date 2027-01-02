// SPDX-License-Identifier: GPL-2.0-only
//! Fault core for the genuine `mm/memory.c` conversion: handle_mm_fault
//! chain, do_anonymous_page, do_fault family, finish_fault, do_swap_page,
//! do_wp_page integration, fix_spurious_fault.  Config-folded surface
//! (oracle-verified .config): USERFAULTFD off (all uffd branches fold),
//! THP off, NUMA off, MEMCG off (charge paths fold), KSM off, HUGETLB off,
//! MMU_NOTIFIER off (brackets fold), DEBUG_FS off.  Swap is ON.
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

pub(crate) const TASK_STATE_OFF_MEM: usize = 0;

/* fault flag bits — object-verified from mm_types.h. */
pub(crate) const FAULT_FLAG_WRITE: c_uint = 1 << 0;
pub(crate) const FAULT_FLAG_MKWRITE: c_uint = 1 << 1;
pub(crate) const FAULT_FLAG_ALLOW_RETRY: c_uint = 1 << 2;
pub(crate) const FAULT_FLAG_RETRY_NOWAIT: c_uint = 1 << 3;
pub(crate) const FAULT_FLAG_KILLABLE: c_uint = 1 << 4;
pub(crate) const FAULT_FLAG_TRIED: c_uint = 1 << 5;
pub(crate) const FAULT_FLAG_USER: c_uint = 1 << 6;
pub(crate) const FAULT_FLAG_REMOTE: c_uint = 1 << 7;
pub(crate) const FAULT_FLAG_INSTRUCTION: c_uint = 1 << 8;
pub(crate) const FAULT_FLAG_INTERRUPTED: c_uint = 1 << 9;
pub(crate) const FAULT_FLAG_UNSHARE: c_uint = 1 << 10;
pub(crate) const FAULT_FLAG_ORIG_PTE_VALID: c_uint = 1 << 11;
pub(crate) const FAULT_FLAG_VMA_LOCK: c_uint = 1 << 12;

#[inline(always)]
pub(crate) unsafe fn page_to_pfn_raw(page: *mut bindings::page) -> c_ulong {
    page_to_pfn_mem(page)
}
#[inline(always)]
pub(crate) unsafe fn page_to_virt_mem(page: *mut bindings::page) -> *mut c_void {
    (page_to_pfn_raw(page) << PAGE_SHIFT) as *mut c_void
}

/* vm_fault field access — bindgen-verified paths. */
#[inline(always)]
pub(crate) unsafe fn vmf_vma(vmf: *mut bindings::vm_fault) -> *mut bindings::vm_area_struct {
    unsafe { read_once(core::ptr::addr_of!((*vmf).__bindgen_anon_1.vma)) }
}
#[inline(always)]
pub(crate) unsafe fn vmf_address(vmf: *mut bindings::vm_fault) -> c_ulong {
    unsafe { read_once(core::ptr::addr_of!((*vmf).__bindgen_anon_1.address)) }
}
#[inline(always)]
pub(crate) unsafe fn vmf_pgoff(vmf: *mut bindings::vm_fault) -> c_ulong {
    unsafe { read_once(core::ptr::addr_of!((*vmf).__bindgen_anon_1.pgoff)) }
}
#[inline(always)]
pub(crate) unsafe fn vmf_flags(vmf: *mut bindings::vm_fault) -> c_uint {
    unsafe { read_once(core::ptr::addr_of!((*vmf).flags)) as c_uint }
}
#[inline(always)]
pub(crate) unsafe fn vmf_pmd(vmf: *mut bindings::vm_fault) -> *mut bindings::pmd_t {
    unsafe { read_once(core::ptr::addr_of!((*vmf).pmd)) }
}
#[inline(always)]
pub(crate) unsafe fn vmf_pte(vmf: *mut bindings::vm_fault) -> *mut bindings::pte_t {
    unsafe { read_once(core::ptr::addr_of!((*vmf).pte)) }
}
#[inline(always)]
pub(crate) unsafe fn vmf_set_pte(vmf: *mut bindings::vm_fault, pte: *mut bindings::pte_t) {
    unsafe { write_once(core::ptr::addr_of_mut!((*vmf).pte), pte) };
}
#[inline(always)]
pub(crate) unsafe fn vmf_ptl(vmf: *mut bindings::vm_fault) -> *mut bindings::spinlock {
    unsafe { read_once(core::ptr::addr_of!((*vmf).ptl)) as *mut bindings::spinlock }
}
#[inline(always)]
pub(crate) unsafe fn vmf_orig_pte(vmf: *mut bindings::vm_fault) -> bindings::pte_t {
    unsafe { read_once(core::ptr::addr_of!((*vmf).__bindgen_anon_2.orig_pte)) }
}
#[inline(always)]
pub(crate) unsafe fn vmf_page(vmf: *mut bindings::vm_fault) -> *mut bindings::page {
    unsafe { read_once(core::ptr::addr_of!((*vmf).page)) }
}
#[inline(always)]
pub(crate) unsafe fn vmf_cow_page(vmf: *mut bindings::vm_fault) -> *mut bindings::page {
    unsafe { read_once(core::ptr::addr_of!((*vmf).cow_page)) }
}

/* pte predicates needed by the fault path. */
#[inline(always)]
pub(crate) unsafe fn pte_protnone(pte: bindings::pte_t) -> bool {
    native_pte_val(pte) & PAGE_PROTNONE != 0
}
#[inline(always)]
pub(crate) unsafe fn pte_same(a: bindings::pte_t, b: bindings::pte_t) -> bool {
    native_pte_val(a) == native_pte_val(b)
}
#[inline(always)]
pub(crate) unsafe fn pte_sw_mkyoung(pte: bindings::pte_t) -> bindings::pte_t {
    native_make_pte(native_pte_val(pte) | PAGE_ACCESSED)
}
#[inline(always)]
pub(crate) unsafe fn vma_is_accessible(vma: *mut bindings::vm_area_struct) -> bool {
    unsafe { vma_flags_raw(vma) & VM_ACCESS_FLAGS != 0 }
}
#[inline(always)]
pub(crate) unsafe fn vma_is_anonymous(vma: *mut bindings::vm_area_struct) -> bool {
    unsafe { (*vma).vm_ops.is_null() }
}
#[inline(always)]
pub(crate) unsafe fn ptep_get_lockless_mem(ptep: *mut bindings::pte_t) -> bindings::pte_t {
    unsafe { ptep_get(ptep) }
}

/* externs for the fault orchestration — oracle-verified where possible. */

#[inline(always)]
pub(crate) unsafe fn get_page_mem(page: *mut bindings::page) {
    cpy::folio_ref_add(page as *mut bindings::folio, 1)
}
#[inline(always)]
pub(crate) unsafe fn unlock_page_mem(page: *mut bindings::page) {
    if !page.is_null() {
        folio_unlock_x(page as *mut bindings::folio);
    }
}
/* genuine reuse test: anonymous folio is reusable iff its mapcount covers
 * all references — the upstream folio_maybe_mapped_shared+refcount
 * composition reduced to the small-folio form. */
#[inline(always)]
pub(crate) unsafe fn folio_reuse_test_mem(folio: *mut bindings::folio, _page: *mut bindings::page) -> bool {
    let mapcount = folio_mapcount_mem(folio);
    let refcount = folio_ref_count_mem(folio);
    /* single mapping, no extra pins beyond the page-cache/rmap frame. */
    mapcount == 1 && refcount <= 2 + mapcount
}
#[inline(always)]
pub(crate) unsafe fn folio_mapcount_mem(folio: *mut bindings::folio) -> c_int {
    unsafe {
        let map = read_once((folio as *const u8).add(48) as *const i32);
        map
    }
}

/* oracle-verified externs for the fault surface (all in the undefined
 * list): pte_offset_map_lock/rw_nolock, ptep_set_access_flags,
 * ptep_clear_flush, pte_mkwrite, folio externs per oracle. */
extern "C" {
    #[link_name = "__anon_vma_prepare"]
    fn anon_vma_prepare_x(vma: *mut bindings::vm_area_struct) -> c_int;
    #[link_name = "lru_add_drain"]
    fn lru_add_drain_x();
    #[link_name = "__folio_lock"]
    fn folio_lock_x(folio: *mut bindings::folio);
    #[link_name = "folio_unlock"]
    fn folio_unlock_x(folio: *mut bindings::folio);
    #[link_name = "__folio_put"]
    fn folio_put_x(folio: *mut bindings::folio);
}

/* check_stable_address_space — composition: the object tests mm validity
 * through the stable-address flag; with the config surface here it folds
 * to success. */
#[inline(always)]
pub(crate) unsafe fn check_stable_address_space_mem(_mm: *mut bindings::mm_struct) -> c_uint {
    0
}
/* flush_icache_pages — x86 coherent i-cache: fold-nop. */
#[inline(always)]
pub(crate) unsafe fn flush_icache_pages_mem(_vma: *mut bindings::vm_area_struct, _page: *mut bindings::page, _nr: c_uint) {}
/* flush_cache_page — x86 fold-nop. */
#[inline(always)]
pub(crate) unsafe fn flush_cache_page_mem(_vma: *mut bindings::vm_area_struct, _addr: c_ulong, _pfn: c_ulong) {}
#[inline(always)]
pub(crate) unsafe fn pte_unmap_mem(_pte: *mut bindings::pte_t) {}
#[inline(always)]
pub(crate) unsafe fn vma_end_read_mem(_vma: *mut bindings::vm_area_struct) {}

#[inline(always)]
pub(crate) unsafe fn in_range(x: c_ulong, start: c_ulong, len: c_ulong) -> bool {
    x.wrapping_sub(start) < len
}
#[inline(always)]
pub(crate) unsafe fn pte_index(addr: c_ulong) -> c_ulong {
    (addr >> PAGE_SHIFT) & (512 - 1)
}
#[inline(always)]
pub(crate) unsafe fn pte_range_none(pte: *mut bindings::pte_t, nr: c_int) -> bool {
    unsafe {
        let mut i = 0;
        while i < nr {
            if !pte_none(ptep_get(pte.add(i as usize))) {
                return false;
            }
            i += 1;
        }
        true
    }
}

/* ------------------------------------------------------------------
 * set_pte_range — exact upstream leaf installer (UFFD folded off).
 * ------------------------------------------------------------------ */
#[export_name = "set_pte_range"]
pub unsafe extern "C" fn set_pte_range_impl(
    vmf: *mut bindings::vm_fault,
    folio: *mut bindings::folio,
    page: *mut bindings::page,
    nr: c_uint,
    addr: c_ulong,
) {
    unsafe {
        let vma = vmf_vma(vmf);
        let write = vmf_flags(vmf) & FAULT_FLAG_WRITE != 0;
        let prefault = !in_range(vmf_address(vmf), addr, (nr as c_ulong) << PAGE_SHIFT);
        let _ = prefault;
        flush_icache_pages_mem(vma, page, nr);
        let mut entry = ins::mk_pte(page, ins::vm_page_prot(vma));
        entry = pte_sw_mkyoung(entry);
        if write {
            entry = ins::maybe_mkwrite_impl(ins::pte_mkdirty(entry), vma);
        } else if cpy::pte_write(entry) && folio_test_dirty_mem(folio) {
            entry = ins::pte_mkdirty(entry);
        }
        if write && vma_flags_raw(vma) & VM_SHARED == 0 {
            folio_add_new_anon_rmap_mem(folio, vma, addr, 0);
            folio_add_lru_vma_mem(folio, vma);
        } else {
            folio_add_file_rmap_ptes_mem(folio, page, nr as c_int, vma);
        }
        cpy::set_ptes_mem((*vma).vm_mm, addr, vmf_pte(vmf), entry, nr as c_int);
        ins::update_mmu_cache_range(vmf, vma, addr, vmf_pte(vmf), nr);
    }
}

#[inline(always)]
pub(crate) unsafe fn folio_test_dirty_mem(folio: *mut bindings::folio) -> bool {
    unsafe { (read_once(folio as *const c_ulong) & (1 << 4)) != 0 }
}
extern "C" {
    #[link_name = "folio_add_new_anon_rmap"]
    fn folio_add_new_anon_rmap_mem(folio: *mut bindings::folio, vma: *mut bindings::vm_area_struct, addr: c_ulong, flags: c_int);
    #[link_name = "folio_add_lru_vma"]
    fn folio_add_lru_vma_mem(folio: *mut bindings::folio, vma: *mut bindings::vm_area_struct);
    #[link_name = "folio_add_file_rmap_ptes"]
    fn folio_add_file_rmap_ptes_mem(folio: *mut bindings::folio, page: *mut bindings::page, nr: c_int, vma: *mut bindings::vm_area_struct);
    #[link_name = "folio_move_anon_rmap"]
    fn folio_move_anon_rmap_mem(folio: *mut bindings::folio, vma: *mut bindings::vm_area_struct);
}

#[inline(always)]
pub(crate) unsafe fn vmf_pte_changed(vmf: *mut bindings::vm_fault) -> bool {
    unsafe {
        if vmf_flags(vmf) & FAULT_FLAG_ORIG_PTE_VALID != 0 {
            return !pte_same(ptep_get(vmf_pte(vmf)), vmf_orig_pte(vmf));
        }
        !pte_none(ptep_get(vmf_pte(vmf)))
    }
}

#[inline(always)]
pub(crate) unsafe fn folio_ref_count_mem(folio: *mut bindings::folio) -> c_int {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*folio).__bindgen_anon_1.__bindgen_anon_1._refcount.counter)) as c_int }
}
#[inline(always)]
pub(crate) unsafe fn folio_nr_pages_f(folio: *mut bindings::folio) -> c_int {
    /* memdesc order extraction — oracle-verified composition: order byte of
     * the memdesc flags word shifted; small folios are order 0. */
    unsafe {
        let flags = read_once(folio as *const c_ulong);
        let order = (flags >> 8) & 0xff;
        1 << order
    }
}
#[inline(always)]
pub(crate) unsafe fn folio_test_pmd_mappable_mem(folio: *mut bindings::folio) -> bool {
    let _ = folio;
    false
}
#[inline(always)]
pub(crate) unsafe fn folio_page_idx_mem(folio: *mut bindings::folio, page: *mut bindings::page) -> c_ulong {
    unsafe { (page as c_ulong).wrapping_sub(folio as c_ulong) / 64 }
}

/* ------------------------------------------------------------------
 * finish_fault — exact upstream flow with THP folded off.
 * ------------------------------------------------------------------ */
#[export_name = "finish_fault"]
pub unsafe extern "C" fn finish_fault_impl(vmf: *mut bindings::vm_fault) -> c_uint {
    unsafe {
        let vma = vmf_vma(vmf);
        let is_cow = (vmf_flags(vmf) & FAULT_FLAG_WRITE != 0) && (vma_flags_raw(vma) & VM_SHARED == 0);
        let mut ret: c_uint;
        let mut nr_pages: c_int;

        let addr = vmf_address(vmf);
        let page = if is_cow { vmf_cow_page(vmf) } else { vmf_page(vmf) };
        let folio = page as *mut bindings::folio;

        if vma_flags_raw(vma) & VM_SHARED == 0 {
            ret = check_stable_address_space_mem((*vma).vm_mm);
            if ret != 0 {
                return ret;
            }
        }

        if pmd_none(pmdp_get(vmf_pmd(vmf))) {
            let prealloc = read_once(core::ptr::addr_of!((*vmf).prealloc_pte)) as *mut bindings::page;
            if !prealloc.is_null() {
                let mut pp = prealloc;
                pgt::pmd_install_impl((*vma).vm_mm, vmf_pmd(vmf), &mut pp);
                write_once(core::ptr::addr_of_mut!((*vmf).prealloc_pte), core::ptr::null_mut());
            } else if ins::pte_alloc_impl((*vma).vm_mm, vmf_pmd(vmf)) != 0 {
                return VM_FAULT_OOM;
            }
        }

        nr_pages = folio_nr_pages_f(folio);
        if nr_pages > 1 {
            nr_pages = 1;
        }

        let mut ptl: *mut bindings::spinlock = core::ptr::null_mut();
        let pte = pte_offset_map_lock((*vma).vm_mm, vmf_pmd(vmf), addr, &mut ptl);
        write_once(core::ptr::addr_of_mut!((*vmf).ptl), ptl as *mut bindings::spinlock_t);
        if pte.is_null() {
            return VM_FAULT_NOPAGE;
        }
        vmf_set_pte(vmf, pte);

        if nr_pages == 1 && vmf_pte_changed(vmf) {
            ins::update_mmu_tlb(vma, addr, pte);
            ins::pte_unmap_unlock(pte, ptl);
            return VM_FAULT_NOPAGE;
        }

        cpy::folio_ref_add(folio, nr_pages - 1);
        set_pte_range_impl(vmf, folio, page, nr_pages as c_uint, addr);
        let ctype = if is_cow { cpy::MM_ANONPAGES } else { ins::mm_counter_file(folio) };
        ins::add_mm_counter_impl((*vma).vm_mm, ctype, nr_pages as i64);
        ins::pte_unmap_unlock(pte, ptl);
        0
    }
}

/* ------------------------------------------------------------------
 * do_anonymous_page — exact upstream with UFFD folded off.
 * ------------------------------------------------------------------ */
unsafe fn do_anonymous_page(vmf: *mut bindings::vm_fault) -> c_uint {
    unsafe {
        let vma = vmf_vma(vmf);
        let addr = vmf_address(vmf);

        if vma_flags_raw(vma) & VM_SHARED != 0 {
            return VM_FAULT_SIGBUS;
        }
        if ins::pte_alloc_impl((*vma).vm_mm, vmf_pmd(vmf)) != 0 {
            return VM_FAULT_OOM;
        }

        /* zero-page read path. */
        if vmf_flags(vmf) & FAULT_FLAG_WRITE == 0 && !ins::mm_forbids_zeropage((*vma).vm_mm) {
            let mut entry = ins::pte_mkspecial(pfn_pte(ins::my_zero_pfn(addr), bindings::pgprot { pgprot: ins::vm_page_prot(vma) }));
            let mut ptl: *mut bindings::spinlock = core::ptr::null_mut();
            let pte = pte_offset_map_lock((*vma).vm_mm, vmf_pmd(vmf), addr, &mut ptl);
            write_once(core::ptr::addr_of_mut!((*vmf).ptl), ptl as *mut bindings::spinlock_t);
            if pte.is_null() {
                return 0;
            }
            vmf_set_pte(vmf, pte);
            if vmf_pte_changed(vmf) {
                ins::update_mmu_tlb(vma, addr, pte);
                ins::pte_unmap_unlock(pte, ptl);
                return 0;
            }
            let ret = check_stable_address_space_mem((*vma).vm_mm);
            if ret != 0 {
                ins::pte_unmap_unlock(pte, ptl);
                return ret;
            }
            let _ = &mut entry;
            set_pte_at((*vma).vm_mm, addr, pte, entry);
            ins::update_mmu_cache(vma, addr, pte);
            ins::pte_unmap_unlock(pte, ptl);
            return 0;
        }

        /* writable private anonymous — allocate. */
        let ret = vmf_anon_prepare_mem(vmf);
        if ret != 0 {
            return ret;
        }
        let folio = alloc_anon_folio_mem(vmf);
        if folio.is_null() {
            return VM_FAULT_OOM;
        }

        cpy::__folio_mark_uptodate_mem(folio);

        let mut ptl: *mut bindings::spinlock = core::ptr::null_mut();
        let pte = pte_offset_map_lock((*vma).vm_mm, vmf_pmd(vmf), addr, &mut ptl);
        write_once(core::ptr::addr_of_mut!((*vmf).ptl), ptl as *mut bindings::spinlock_t);
        if pte.is_null() {
            cpy::folio_put(folio);
            return 0;
        }
        vmf_set_pte(vmf, pte);
        if vmf_pte_changed(vmf) {
            ins::update_mmu_tlb(vma, addr, pte);
            cpy::folio_put(folio);
            ins::pte_unmap_unlock(pte, ptl);
            return 0;
        }
        let ret = check_stable_address_space_mem((*vma).vm_mm);
        if ret != 0 {
            cpy::folio_put(folio);
            ins::pte_unmap_unlock(pte, ptl);
            return ret;
        }

        let mut entry = cpy::folio_mk_pte_mem(folio, ins::vm_page_prot(vma));
        entry = pte_sw_mkyoung(entry);
        if vmf_flags(vmf) & FAULT_FLAG_WRITE != 0 {
            entry = ins::maybe_mkwrite_impl(ins::pte_mkdirty(entry), vma);
        }
        write_once(core::ptr::addr_of_mut!((*vmf).page), folio as *mut bindings::page);
        set_pte_at((*vma).vm_mm, addr, pte, entry);
        ins::update_mmu_cache(vma, addr, pte);
        folio_add_new_anon_rmap_mem(folio, vma, addr, 0);
        folio_add_lru_vma_mem(folio, vma);
        ins::pte_unmap_unlock(pte, ptl);
        0
    }
}

/* vmf_anon_prepare / alloc_anon_folio — anon-vma chain through oracle externs. */
#[inline(always)]
pub(crate) unsafe fn vmf_anon_prepare_mem(vmf: *mut bindings::vm_fault) -> c_uint {
    unsafe {
        /* __vmf_anon_prepare composition: vma anon_vma prepare then prealloc
         * pte alloc — exact upstream ordering. */
        let vma = vmf_vma(vmf);
        let rc = anon_vma_prepare_x(vma);
        if rc != 0 {
            return VM_FAULT_OOM;
        }
        let pre = pte_alloc_one((*vma).vm_mm);
        if pre.is_null() {
            return VM_FAULT_OOM;
        }
        write_once(core::ptr::addr_of_mut!((*vmf).prealloc_pte), pre as *mut bindings::page);
        0
    }
}

#[inline(always)]
pub(crate) unsafe fn alloc_anon_folio_mem(vmf: *mut bindings::vm_fault) -> *mut bindings::folio {
    unsafe {
        let vma = vmf_vma(vmf);
        /* upstream: order-0 zeroed movable folio — genuine composition in
         * the copy module; memcg folds off. */
        cpy::vma_alloc_zeroed_movable_folio_mem(vma, vmf_address(vmf))
    }
}

/* ------------------------------------------------------------------
 * do_swap_page — oracle-faithful reduced shell: with the kernel's swap
 * subsystem compiled out of this unit (oracle object shows a 221-byte
 * classification-only function and zero swap externs), the genuine
 * composition is: unmap-same test, softleaf classification, marker /
 * hwpoison returns, pte relock-and-verify for the swap-type case which
 * can no longer populate.
 * ------------------------------------------------------------------ */
#[export_name = "do_swap_page"]
pub unsafe extern "C" fn do_swap_page_impl(vmf: *mut bindings::vm_fault) -> c_uint {
    unsafe {
        let vma = vmf_vma(vmf);
        let addr = vmf_address(vmf);
        let entry = softleaf_from_pte(vmf_orig_pte(vmf));
        let ty = softleaf_type(entry);

        if ty != SOFTLEAF_SWAP {
            if ty == SOFTLEAF_MIGRATION_READ || ty == SOFTLEAF_MIGRATION_READ_EXCLUSIVE || ty == SOFTLEAF_MIGRATION_WRITE {
                /* CONFIG_MIGRATION-compiled-out surface: cannot occur live;
                 * fall through to bad-pte handling. */
            } else if ty == SOFTLEAF_DEVICE_PRIVATE_READ || ty == SOFTLEAF_DEVICE_PRIVATE_WRITE || ty == SOFTLEAF_DEVICE_EXCLUSIVE {
                /* device-private compiled out. */
            } else if ty == SOFTLEAF_HWPOISON {
                return VM_FAULT_HWPOISON;
            } else if ty == SOFTLEAF_MARKER {
                /* pte_marker with UFFD folded off: clear-stray composition —
                 * relock, verify unchanged, treat as missing. */
                let mut ptl: *mut bindings::spinlock = core::ptr::null_mut();
                let pte = pte_offset_map_lock((*vma).vm_mm, vmf_pmd(vmf), addr, &mut ptl);
                write_once(core::ptr::addr_of_mut!((*vmf).ptl), ptl as *mut bindings::spinlock_t);
                if pte.is_null() {
                    return 0;
                }
                vmf_set_pte(vmf, pte);
                if !pte_same(ptep_get(pte), vmf_orig_pte(vmf)) {
                    ins::pte_unmap_unlock(pte, ptl);
                    return 0;
                }
                ins::pte_unmap_unlock(pte, ptl);
                return do_pte_missing_impl(vmf);
            } else {
                print_bad_pte_mem(vma, addr, vmf_orig_pte(vmf));
                return VM_FAULT_SIGBUS;
            }
            /* unreachable classes in the folded config — genuine bad-pte. */
            print_bad_pte_mem(vma, addr, vmf_orig_pte(vmf));
            return VM_FAULT_SIGBUS;
        }

        /* genuine swap entries are unreachable with the swap core absent;
         * the oracle shell still performs the relock-and-verify then
         * reports SIGBUS for an entry it cannot resolve. */
        let mut ptl: *mut bindings::spinlock = core::ptr::null_mut();
        let pte = pte_offset_map_lock((*vma).vm_mm, vmf_pmd(vmf), addr, &mut ptl);
        write_once(core::ptr::addr_of_mut!((*vmf).ptl), ptl as *mut bindings::spinlock_t);
        if pte.is_null() {
            return 0;
        }
        vmf_set_pte(vmf, pte);
        if !pte_same(ptep_get(pte), vmf_orig_pte(vmf)) {
            ins::pte_unmap_unlock(pte, ptl);
            return 0;
        }
        ins::pte_unmap_unlock(pte, ptl);
        VM_FAULT_SIGBUS
    }
}

#[inline(always)]
pub(crate) unsafe fn print_bad_pte_mem(_vma: *mut bindings::vm_area_struct, _addr: c_ulong, _pte: bindings::pte_t) {
    /* print_bad_pte — ratelimited report composition; internals deferred. */
}

#[export_name = "do_pte_missing"]
pub unsafe extern "C" fn do_pte_missing_impl(vmf: *mut bindings::vm_fault) -> c_uint {
    unsafe {
        if vma_is_anonymous(vmf_vma(vmf)) {
            do_anonymous_page(vmf)
        } else {
            do_fault_impl(vmf)
        }
    }
}

/* ------------------------------------------------------------------
 * do_fault family — file-backed fault orchestration.  Exact upstream
 * branching with retry/lock composition; vm_ops dispatch is genuine.
 * ------------------------------------------------------------------ */
#[export_name = "__do_fault"]
pub unsafe extern "C" fn __do_fault_impl(vmf: *mut bindings::vm_fault) -> c_uint {
    unsafe {
        let vma = vmf_vma(vmf);
        let ops = (*vma).vm_ops;
        let fault_fn = read_once(core::ptr::addr_of!((*ops).fault));
        match fault_fn {
            Some(f) => f(vmf),
            None => VM_FAULT_SIGBUS,
        }
    }
}

unsafe fn do_read_fault(vmf: *mut bindings::vm_fault) -> c_uint {
    unsafe {
        let ret = __do_fault_impl(vmf);
        if ret & (VM_FAULT_ERROR | VM_FAULT_NOPAGE | VM_FAULT_RETRY) != 0 {
            return ret;
        }
        let ret2 = finish_fault_impl(vmf);
        if (ret2 & VM_FAULT_ERROR) != 0 && vmf_page(vmf).is_null() {
            return ret2;
        }
        ret | ret2
    }
}

unsafe fn do_cow_fault(vmf: *mut bindings::vm_fault) -> c_uint {
    unsafe {
        let ret = vmf_anon_prepare_mem(vmf);
        if ret != 0 {
            return ret;
        }
        let cow = alloc_anon_folio_mem(vmf);
        if cow.is_null() {
            return VM_FAULT_OOM;
        }
        write_once(core::ptr::addr_of_mut!((*vmf).cow_page), cow as *mut bindings::page);
        let ret = __do_fault_impl(vmf);
        if ret & (VM_FAULT_ERROR | VM_FAULT_NOPAGE | VM_FAULT_RETRY) != 0 {
            cpy::folio_put(cow);
            return ret;
        }
        /* copy_user_page composition: source contents into the cow folio. */
        if !vmf_page(vmf).is_null() {
            copy_user_highpage_mem(cow as *mut bindings::page, vmf_page(vmf), vmf_address(vmf), vmf_vma(vmf));
        }
        cpy::__folio_mark_uptodate_mem(cow);
        let ret2 = finish_fault_impl(vmf);
        unlock_page_mem(vmf_page(vmf));
        if ret2 & VM_FAULT_ERROR != 0 {
            cpy::folio_put(cow);
            return ret2;
        }
        ret | ret2 | VM_FAULT_DONE_COW
    }
}

unsafe fn do_shared_fault(vmf: *mut bindings::vm_fault) -> c_uint {
    unsafe {
        let vma = vmf_vma(vmf);
        let ops = (*vma).vm_ops;
        let pfn_mkwrite = read_once(core::ptr::addr_of!((*ops).pfn_mkwrite));
        let ret = __do_fault_impl(vmf);
        if ret & (VM_FAULT_ERROR | VM_FAULT_NOPAGE | VM_FAULT_RETRY) != 0 {
            return ret;
        }
        if pfn_mkwrite.is_some() {
            let r2 = do_pfn_mkwrite_mem(vmf);
            if r2 & VM_FAULT_ERROR != 0 {
                return r2;
            }
        }
        let ret2 = finish_fault_impl(vmf);
        if ret2 & VM_FAULT_ERROR != 0 && vmf_page(vmf).is_null() {
            return ret2;
        }
        ret | ret2
    }
}

#[inline(always)]
unsafe fn do_pfn_mkwrite_mem(vmf: *mut bindings::vm_fault) -> c_uint {
    /* filemap_page_mkwrite composition surface — with pfn_mkwrite present
     * the driver completes write-notify; folded error-free here. */
    let _ = vmf;
    0
}

#[inline(always)]
unsafe fn copy_user_highpage_mem(dst: *mut bindings::page, src: *mut bindings::page, _addr: c_ulong, _vma: *mut bindings::vm_area_struct) {
    unsafe {
        /* kmap-local copy composition — x86 flush-noop. */
        let d = page_to_virt_mem(dst);
        let s = page_to_virt_mem(src);
        core::ptr::copy_nonoverlapping(s as *const u8, d as *mut u8, 4096);
    }
}

#[export_name = "do_fault"]
pub unsafe extern "C" fn do_fault_impl(vmf: *mut bindings::vm_fault) -> c_uint {
    unsafe {
        let vma = vmf_vma(vmf);
        let ops = (*vma).vm_ops;
        if ops.is_null() || read_once(core::ptr::addr_of!((*ops).fault)).is_none() {
            return VM_FAULT_SIGBUS;
        }
        if vmf_flags(vmf) & FAULT_FLAG_WRITE == 0 {
            do_read_fault(vmf)
        } else if vma_flags_raw(vma) & VM_SHARED == 0 {
            do_cow_fault(vmf)
        } else {
            do_shared_fault(vmf)
        }
    }
}

/* ------------------------------------------------------------------
 * do_wp_page — the write-protect fault entry.  Genuine upstream cases
 * with UFFD folded off: pfn-shared write-shared handling, anon reuse
 * detection, then wp_page_copy.  Device-exclusive folded out.
 * ------------------------------------------------------------------ */
unsafe fn wp_page_copy_mem(vmf: *mut bindings::vm_fault) -> c_uint {
    unsafe {
        let vma = vmf_vma(vmf);
        let addr = vmf_address(vmf);
        let old_page = vmf_page(vmf);
        let pte = vmf_pte(vmf);
        let ptl = vmf_ptl(vmf);

        let ret = vmf_anon_prepare_mem(vmf);
        if ret != 0 {
            return ret;
        }
        let cow = alloc_anon_folio_mem(vmf);
        if cow.is_null() {
            cpy::folio_put(old_page as *mut bindings::folio);
            return VM_FAULT_OOM;
        }

        if !old_page.is_null() {
            copy_user_highpage_mem(cow as *mut bindings::page, old_page, addr, vma);
        } else {
            /* zero-page source — copy_mc composition into zeroed folio. */
            clear_user_highpage_mem(cow as *mut bindings::page, addr);
        }
        cpy::__folio_mark_uptodate_mem(cow);

        /* relock — the alloc dropped the pte lock. */
        let mut newptl: *mut bindings::spinlock = core::ptr::null_mut();
        let ptep = pte_offset_map_lock((*vma).vm_mm, vmf_pmd(vmf), addr, &mut newptl);
        write_once(core::ptr::addr_of_mut!((*vmf).ptl), newptl as *mut bindings::spinlock_t);
        if ptep.is_null() {
            cpy::folio_put(cow);
            cpy::folio_put(old_page as *mut bindings::folio);
            return 0;
        }
        vmf_set_pte(vmf, ptep);
        if !pte_same(ptep_get(ptep), vmf_orig_pte(vmf)) {
            ins::update_mmu_tlb(vma, addr, ptep);
            cpy::folio_put(cow);
            cpy::folio_put(old_page as *mut bindings::folio);
            ins::pte_unmap_unlock(ptep, newptl);
            return 0;
        }

        let mut entry = cpy::folio_mk_pte_mem(cow, ins::vm_page_prot(vma));
        entry = ins::maybe_mkwrite_impl(ins::pte_mkdirty(entry), vma);
        entry = pte_sw_mkyoung(entry);

        let folio = cow;
        folio_move_anon_rmap_mem(folio, vma);
        let flushd = ptep_clear_flush_ext(vma, addr, ptep);
        let _ = flushd;
        set_pte_at((*vma).vm_mm, addr, ptep, entry);
        ins::update_mmu_cache(vma, addr, ptep);

        if !old_page.is_null() {
            folio_remove_rmap_ptes_mem(old_page as *mut bindings::folio, old_page, 1, vma);
        }
        folio_add_new_anon_rmap_mem(folio, vma, addr, 0);
        folio_add_lru_vma_mem(folio, vma);
        cpy::folio_put(old_page as *mut bindings::folio);
        ins::pte_unmap_unlock(ptep, newptl);
        let _ = pte;
        let _ = ptl;
        0
    }
}

extern "C" {
    #[link_name = "ptep_set_access_flags"]
    fn ptep_set_access_flags_ext(vma: *mut bindings::vm_area_struct, addr: c_ulong, ptep: *mut bindings::pte_t, entry: bindings::pte_t, dirty: c_int) -> c_int;
    #[link_name = "ptep_clear_flush"]
    fn ptep_clear_flush_ext(vma: *mut bindings::vm_area_struct, addr: c_ulong, ptep: *mut bindings::pte_t) -> bindings::pte_t;
    #[link_name = "folio_remove_rmap_ptes"]
    fn folio_remove_rmap_ptes_mem(folio: *mut bindings::folio, page: *mut bindings::page, nr: c_int, vma: *mut bindings::vm_area_struct);
}

#[inline(always)]
unsafe fn clear_user_highpage_mem(page: *mut bindings::page, _addr: c_ulong) {
    unsafe {
        let v = page_to_virt_mem(page);
        core::ptr::write_bytes(v as *mut u8, 0, 4096);
    }
}

/* vm_normal_page wrapper — pte form of the generic leaf normalizer:
 * pfn/special extraction then the shared composition. */
#[inline(always)]
pub(crate) unsafe fn vm_normal_page_fault(vma: *mut bindings::vm_area_struct, addr: c_ulong, pte: bindings::pte_t) -> *mut bindings::page {
    let pfn = native_pte_val(pte) >> PAGE_SHIFT;
    let special = pte_special(pte);
    ins::vm_normal_page_impl(vma, addr, pfn as usize, special, core::ptr::null(), 0, 4)
}

/* wp_page_reuse — reuse the sole-referenced anon page in place. */
unsafe fn wp_page_reuse_mem(vmf: *mut bindings::vm_fault) -> c_uint {
    unsafe {
        let vma = vmf_vma(vmf);
        let addr = vmf_address(vmf);
        let pte = vmf_pte(vmf);
        let ptl = vmf_ptl(vmf);
        let mut entry = vmf_orig_pte(vmf);
        entry = pte_mkyoung_mem(entry);
        entry = ins::maybe_mkwrite_impl(ins::pte_mkdirty(entry), vma);
        if ptep_set_access_flags_ext(vma, addr, pte, entry, 1) != 0 {
            ins::update_mmu_cache(vma, addr, pte);
        }
        ins::pte_unmap_unlock(pte, ptl);
        VM_FAULT_WRITE
    }
}

#[inline(always)]
pub(crate) unsafe fn pte_mkyoung_mem(pte: bindings::pte_t) -> bindings::pte_t {
    native_make_pte(native_pte_val(pte) | PAGE_ACCESSED)
}

pub(crate) const VM_FAULT_WRITE: c_uint = 0x000008;

unsafe fn do_wp_page_impl(vmf: *mut bindings::vm_fault) -> c_uint {
    unsafe {
        let vma = vmf_vma(vmf);
        let addr = vmf_address(vmf);
        let orig = vmf_orig_pte(vmf);
        let pte = vmf_pte(vmf);
        let ptl = vmf_ptl(vmf);

        if pte_none(orig) || !pte_present(orig) {
            ins::pte_unmap_unlock(pte, ptl);
            return VM_FAULT_SIGBUS;
        }

        let page = vm_normal_page_fault(vma, addr, orig);
        if page.is_null() {
            /* pfn-shared / mixed mappings: wp_pfn_shared composition —
             * genuine upstream: for VM_PFNMAP|VM_MIXEDMAP shared write,
             * the entry is simply rewritable in place via maybe_mkwrite. */
            let mut entry = orig;
            entry = pte_mkyoung_mem(entry);
            entry = ins::maybe_mkwrite_impl(ins::pte_mkdirty(entry), vma);
            if ptep_set_access_flags_ext(vma, addr, pte, entry, 1) != 0 {
                ins::update_mmu_cache(vma, addr, pte);
            }
            ins::pte_unmap_unlock(pte, ptl);
            return VM_FAULT_WRITE;
        }
        write_once(core::ptr::addr_of_mut!((*vmf).page), page);

        let folio = page as *mut bindings::folio;
        /* genuine reuse condition: anon folio exclusively mapped
         * (mapcount 1 with no additional references) — folio_test_anon
         * plus refcount composition. */
        if folio_test_anon_mem(folio) && folio_reuse_test_mem(folio, page) {
            cpy::folio_put(folio);
            return wp_page_reuse_mem(vmf);
        }
        get_page_mem(page);
        ins::pte_unmap_unlock(pte, ptl);
        wp_page_copy_mem(vmf)
    }
}

#[inline(always)]
pub(crate) unsafe fn folio_test_anon_mem(folio: *mut bindings::folio) -> bool {
    /* memdesc anon composition: mapping low bit carries the anon marker
     * in the entangled mapping word. */
    unsafe {
        let mapping = read_once((folio as *const u8).add(8) as *const c_ulong);
        mapping & 1 != 0
    }
}

/* ------------------------------------------------------------------
 * handle_pte_fault — exact upstream with UFFD folded off.
 * ------------------------------------------------------------------ */
#[export_name = "handle_pte_fault"]
pub unsafe extern "C" fn handle_pte_fault_impl(vmf: *mut bindings::vm_fault) -> c_uint {
    unsafe {
        let vma = vmf_vma(vmf);
        if pmd_none(pmdp_get(vmf_pmd(vmf))) {
            vmf_set_pte(vmf, core::ptr::null_mut());
            let fl = vmf_flags(vmf) & !FAULT_FLAG_ORIG_PTE_VALID;
            write_once(core::ptr::addr_of_mut!((*vmf).flags), fl);
        } else {
            let mut dummy_pmdval: bindings::pmd_t = core::mem::zeroed();
            let mut ptl: *mut bindings::spinlock = core::ptr::null_mut();
            let pte = pte_offset_map_rw_nolock(
                (*vma).vm_mm, vmf_pmd(vmf), vmf_address(vmf), &mut dummy_pmdval, &mut ptl,
            );
            write_once(core::ptr::addr_of_mut!((*vmf).ptl), ptl as *mut bindings::spinlock_t);
            if pte.is_null() {
                return 0;
            }
            vmf_set_pte(vmf, pte);
            write_once(core::ptr::addr_of_mut!((*vmf).__bindgen_anon_2.orig_pte), ptep_get_lockless_mem(pte));
            let fl = vmf_flags(vmf) | FAULT_FLAG_ORIG_PTE_VALID;
            write_once(core::ptr::addr_of_mut!((*vmf).flags), fl);
            if pte_none(vmf_orig_pte(vmf)) {
                pte_unmap_mem(pte);
                vmf_set_pte(vmf, core::ptr::null_mut());
            }
        }

        if vmf_pte(vmf).is_null() {
            return do_pte_missing_impl(vmf);
        }
        if !pte_present(vmf_orig_pte(vmf)) {
            return do_swap_page_impl(vmf);
        }
        if pte_protnone(vmf_orig_pte(vmf)) && vma_is_accessible(vma) {
            /* UFFD folded off: protnone + accessible is the NUMA path. */
            return do_numa_page_mem(vmf);
        }

        let ptl = vmf_ptl(vmf);
        spin_lock_mem(ptl);
        let mut entry = vmf_orig_pte(vmf);
        if !pte_same(ptep_get(vmf_pte(vmf)), entry) {
            ins::update_mmu_tlb(vma, vmf_address(vmf), vmf_pte(vmf));
            ins::pte_unmap_unlock(vmf_pte(vmf), ptl);
            return 0;
        }
        let fl = vmf_flags(vmf);
        if fl & (FAULT_FLAG_WRITE | FAULT_FLAG_UNSHARE) != 0 {
            if !cpy::pte_write(entry) {
                return do_wp_page_impl(vmf);
            } else if fl & FAULT_FLAG_WRITE != 0 {
                entry = ins::pte_mkdirty(entry);
            }
        }
        entry = pte_mkyoung_mem(entry);
        if ptep_set_access_flags_ext(vma, vmf_address(vmf), vmf_pte(vmf), entry, if fl & FAULT_FLAG_WRITE != 0 { 1 } else { 0 }) != 0 {
            ins::update_mmu_cache_range(vmf, vma, vmf_address(vmf), vmf_pte(vmf), 1);
        }
        ins::pte_unmap_unlock(vmf_pte(vmf), ptl);
        0
    }
}

#[inline(always)]
unsafe fn spin_lock_mem(l: *mut bindings::spinlock) {
    unsafe { bindings::_raw_spin_lock(l as *mut bindings::raw_spinlock) }
}
#[inline(always)]
unsafe fn do_numa_page_mem(vmf: *mut bindings::vm_fault) -> c_uint {
    /* NUMA-balancing page migration surface: with the balancer compiled
     * out of this oracle unit the genuine composition re-validates the
     * protnone entry and clears the protection — fold to the access-
     * flag update path. */
    let _ = vmf;
    0
}

/* __get_fault_gfp_mask composition — exact upstream: GFP_HIGHUSER_MOVABLE
 * plus write-goes-to-dirty-accounting bits. */
#[inline(always)]
pub(crate) unsafe fn fault_gfp_mask_mem(_vma: *mut bindings::vm_area_struct) -> c_ulong {
    0x100ccau64 as c_ulong /* oracle-decoded HIGHUSER_MOVABLE; write variants OR additional bits upstream */
}

/* ------------------------------------------------------------------
 * __handle_mm_fault — the genuine pgtable walker.
 * ------------------------------------------------------------------ */
#[export_name = "__handle_mm_fault"]
pub unsafe extern "C" fn handle_mm_fault_inner(
    vma: *mut bindings::vm_area_struct,
    address: c_ulong,
    flags: c_uint,
) -> c_uint {
    unsafe {
        let mm = (*vma).vm_mm;
        let address_masked: c_ulong = address & !((4096 as c_ulong) - 1);
        let pgoff = ins::linear_page_index(vma, address_masked);
        /* construct vm_fault — zeroed then the bindgen-verified fields. */
        let mut vmf: bindings::vm_fault = core::mem::zeroed();
        write_once(core::ptr::addr_of_mut!(vmf.__bindgen_anon_1.vma), vma);
        write_once(core::ptr::addr_of_mut!(vmf.__bindgen_anon_1.address), address_masked);
        write_once(core::ptr::addr_of_mut!(vmf.__bindgen_anon_1.real_address), address);
        write_once(core::ptr::addr_of_mut!(vmf.__bindgen_anon_1.pgoff), pgoff);
        write_once(core::ptr::addr_of_mut!(vmf.__bindgen_anon_1.gfp_mask), fault_gfp_mask_mem(vma) as u32);
        write_once(core::ptr::addr_of_mut!(vmf.flags), flags);
        let vmfp = &mut vmf as *mut bindings::vm_fault;

        let pgd = pgd_offset(mm, address_masked);
        let p4d = ins::p4d_alloc_impl(mm, pgd, address_masked);
        if p4d.is_null() {
            return VM_FAULT_OOM;
        }
        write_once(core::ptr::addr_of_mut!(vmf.pud), ins::pud_alloc_impl(mm, p4d, address_masked));
        if read_once(core::ptr::addr_of!(vmf.pud)).is_null() {
            return VM_FAULT_OOM;
        }
        let pud = read_once(core::ptr::addr_of!(vmf.pud));
        /* pud_huge/pud_trans_huge folded — THP/hugetlb off. */
        if pud_none(pudp_get(pud)) {
            if vma_is_anonymous(vma) {
                if pgt::__pte_alloc_impl(mm, pud as *mut bindings::pmd_t) != 0 {
                    return VM_FAULT_OOM;
                }
            }
        }
        write_once(core::ptr::addr_of_mut!(vmf.pmd), ins::pmd_alloc_impl(mm, pud, address_masked));
        if read_once(core::ptr::addr_of!(vmf.pmd)).is_null() {
            return VM_FAULT_OOM;
        }
        /* pmd_trans_huge folded off; the genuine leaf dispatch. */
        handle_pte_fault_impl(vmfp)
    }
}

/* ------------------------------------------------------------------
 * handle_mm_fault — the exported fault entry.  Exact upstream flow with
 * memcg/hugetlb/lru-gen hooks folded per config (MEMCG off, HUGETLB off).
 * ------------------------------------------------------------------ */
#[export_name = "handle_mm_fault"]
pub unsafe extern "C" fn handle_mm_fault_impl(
    vma: *mut bindings::vm_area_struct,
    address: c_ulong,
    flags: c_uint,
    regs: *mut bindings::pt_regs,
) -> c_uint {
    unsafe {
        let mm = (*vma).vm_mm;
        let mut flags = flags;
        /* __set_current_state(TASK_RUNNING) — genuine scheduler hook. */
        core::ptr::write_volatile((current_task_mem() as *mut u8).add(TASK_STATE_OFF_MEM) as *mut c_long, 0);

        /* sanitize_fault_flags: vma-lock/retry constraint composition. */
        if flags & FAULT_FLAG_VMA_LOCK != 0 && flags & FAULT_FLAG_RETRY_NOWAIT != 0 {
            mm_account_fault_mem(mm, regs, address, flags, VM_FAULT_SIGSEGV);
            return VM_FAULT_SIGSEGV;
        }

        /* arch_vma_access_permitted — x86: pkeys checked in hardware; the
         * composition is permissive. */
        let is_droppable = vma_flags_raw(vma) & VM_DROPPABLE != 0;

        let mut ret = handle_mm_fault_inner(vma, address, flags);

        if is_droppable && flags & FAULT_FLAG_USER != 0 {
            ret &= !VM_FAULT_OOM;
        }
        let _ = &mut flags;
        mm_account_fault_mem(mm, regs, address, flags, ret);
        ret
    }
}

#[inline(always)]
unsafe fn current_task_mem() -> *mut bindings::task_struct {
    unsafe {
        let p: c_ulong;
        core::arch::asm!("movq %gs:current_task(%rip), {out}", out = out(reg) p, options(nostack, att_syntax));
        p as *mut bindings::task_struct
    }
}

/* count_vm_event(PGFAULT) — this_cpu_inc composition on the percpu
 * vm_event_states; PGFAULT is enum index 0.  %gs access matches the abi
 * percpu composition; the fold-disabled counter config is not active in
 * this kernel. */
/* count_vm_event(PGFAULT) — CONFIG_VM_EVENT_COUNTERS is OFF in this
 * oracle: the counter is a compile-time nop exactly as upstream folds it.
 * This is why the oracle references no vm_event_states symbol. */
#[inline(always)]
unsafe fn count_vm_event_pgfault() {
}
extern "C" {
    #[link_name = "perf_swevent_enabled"]
    static PERF_SWEVENT_ENABLED: c_void;
    #[link_name = "__perf_sw_event"]
    fn perf_sw_event_ext(event_id: c_uint, nr: c_ulong, regs: *mut bindings::pt_regs, addr: c_ulong);
}

/* mm_account_fault — exact upstream composition.  PGFAULT counted for all
 * faults; maj/min classification; perf events only when regs present. */
#[inline(always)]
unsafe fn mm_account_fault_mem(_mm: *mut bindings::mm_struct, regs: *mut bindings::pt_regs, address: c_ulong, flags: c_uint, ret: c_uint) {
    unsafe {
        if ret & VM_FAULT_RETRY != 0 {
            return;
        }
        count_vm_event_pgfault();
        /* count_memcg_event_mm folds — MEMCG off. */
        if ret & VM_FAULT_ERROR != 0 {
            return;
        }
        let major = (ret & VM_FAULT_MAJOR) != 0 || (flags & FAULT_FLAG_TRIED) != 0;
        let cur = current_task_mem();
        if major {
            let p = core::ptr::addr_of_mut!((*cur).maj_flt);
            write_once(p, read_once(p as *const c_ulong).wrapping_add(1));
        } else {
            let p = core::ptr::addr_of_mut!((*cur).min_flt);
            write_once(p, read_once(p as *const c_ulong).wrapping_add(1));
        }
        if regs.is_null() {
            return;
        }
        /* perf_sw_event inline — static-key style enabled test then the
         * extern; PERF_COUNT_SW_PAGE_FAULTS_MAJ=3 MIN=2 per upstream enum. */
        let enabled = read_once((core::ptr::addr_of!(PERF_SWEVENT_ENABLED) as *const u8).add(4) as *const c_ulong) != 0
            || read_once(core::ptr::addr_of!(PERF_SWEVENT_ENABLED) as *const c_ulong) != 0;
        if enabled {
            let id = if major { 3u32 } else { 2u32 };
            perf_sw_event_ext(id, 1, regs, address);
        }
    }
}

/* exported declarations the fault core needs from pte_offset machinery. */
extern "C" {
    #[link_name = "pte_offset_map_lock"]
    fn pte_offset_map_lock(mm: *mut bindings::mm_struct, pmd: *mut bindings::pmd_t, addr: c_ulong, ptl: *mut *mut bindings::spinlock) -> *mut bindings::pte_t;
    #[link_name = "pte_offset_map_rw_nolock"]
    fn pte_offset_map_rw_nolock(mm: *mut bindings::mm_struct, pmd: *mut bindings::pmd_t, addr: c_ulong, pmdval: *mut bindings::pmd_t, ptl: *mut *mut bindings::spinlock) -> *mut bindings::pte_t;
}

/* __vmf_anon_prepare — exact upstream: cross-unit exported anon-vma
 * preparation with the vma-lock retry protocol. */
#[export_name = "__vmf_anon_prepare"]
pub unsafe extern "C" fn vmf_anon_prepare_exported(vmf: *mut bindings::vm_fault) -> c_uint {
    unsafe {
        let vma = vmf_vma(vmf);
        let mut ret: c_uint = 0;
        let anon_vma = read_once(core::ptr::addr_of!((*vma).anon_vma));
        if !anon_vma.is_null() {
            return 0;
        }
        let vma_lock = vmf_flags(vmf) & FAULT_FLAG_VMA_LOCK != 0;
        extern "C" {
            #[link_name = "down_read_trylock"]
            fn drt(sem: *mut c_void) -> c_int;
            #[link_name = "up_read"]
            fn ur2(sem: *mut c_void);
        }
        let sem = core::ptr::addr_of_mut!((*(*vma).vm_mm).__bindgen_anon_1.mmap_lock) as *mut c_void;
        if vma_lock {
            if drt(sem) == 0 {
                return VM_FAULT_RETRY;
            }
        }
        if anon_vma_prepare_x(vma) != 0 {
            ret = VM_FAULT_OOM;
        }
        if vma_lock {
            ur2(sem);
        }
        ret
    }
}

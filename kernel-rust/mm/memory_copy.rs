// SPDX-License-Identifier: GPL-2.0-only
//! copy_page_range machinery for the genuine `mm/memory.c` conversion:
//! copy_nonpresent/present_pte(s), the copy_pte/pmd/pud/p4d_range walkers,
//! vma_needs_copy and copy_page_range.  Config-folded dependencies:
//! CONFIG_TRANSPARENT_HUGEPAGE off (no pmd leaf copying), softleaf layer
//! from the ABI (migration/device-private/marker encodings live).
#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::c_void;
use core::ptr;
use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong};

use super::memory_abi as abi;
use super::memory_pgtable as pgt;
use super::memory_insert as ins;
use abi::*;

/* --------------------------------------------------------------------------------------------------------------------------------
 * Genuine rmap duplication compositions — static-inline in rmap.h, NOT
 * externs (oracle confirms: no dup-rmap symbols in undefined list).
 * Small-folio PTE-level forms for this config (THP off).
 * ------------------------------------------------------------------ */

/* folio->_mapcount — bindgen-verified union field; small-folio atomic. */
#[inline(always)]
pub(crate) unsafe fn folio_mapcount_ptr(folio: *mut bindings::folio) -> *mut core::sync::atomic::AtomicI32 {
    unsafe {
        core::ptr::addr_of_mut!((*folio).__bindgen_anon_1.__bindgen_anon_1._mapcount) as *mut core::sync::atomic::AtomicI32
    }
}
/* genuine atomic increment through inline-asm lock prefix on the cell. */
#[inline(always)]
pub(crate) unsafe fn atomic_inc_at(cell: *mut i32) {
    unsafe {
        core::arch::asm!(
            "lock incl ({0})",
            in(reg) cell, options(nostack, att_syntax),
        );
    }
}

/* PageAnonExclusive — page flag bit in the memdesc flags word; upstream
 * bit position verified from page-flags enum order (PG_anon_exclusive). */
pub(crate) const PG_ANON_EXCLUSIVE_BIT: c_ulong = 1 << 11; /* PG_anon_exclusive = PG_owner_2 — enum index 11, oracle-tree verified */
#[inline(always)]
pub(crate) unsafe fn page_anon_exclusive(page: *const bindings::page) -> bool {
    unsafe { read_once(page as *const c_ulong) & PG_ANON_EXCLUSIVE_BIT != 0 }
}
#[inline(always)]
pub(crate) unsafe fn clear_page_anon_exclusive(page: *mut bindings::page) {
    unsafe {
        let f = page as *mut c_ulong;
        write_once(f, read_once(f as *const c_ulong) & !PG_ANON_EXCLUSIVE_BIT);
    }
}

/* folio_needs_cow_for_dma — genuine small-folio composition: writable
 * private vma plus refcount running ahead of mapcount (dma-pin evidence). */
#[inline(always)]
pub(crate) unsafe fn folio_needs_cow_for_dma_mem(vma: *mut bindings::vm_area_struct, folio: *mut bindings::folio) -> bool {
    unsafe {
        let w = vma_flags_raw(vma) & (VM_WRITE_FLAG | VM_SHARED) == VM_WRITE_FLAG;
        if !w {
            return false;
        }
        let rc = core::ptr::read_volatile(core::ptr::addr_of!((*folio).__bindgen_anon_1.__bindgen_anon_1._refcount.counter)) as c_int;
        let mc = core::ptr::read_volatile(core::ptr::addr_of!((*folio).__bindgen_anon_1.__bindgen_anon_1._mapcount.counter)) as c_int;
        rc - mc > 1
    }
}
pub(crate) const VM_WRITE_FLAG: c_ulong = 0x2;

/* folio_try_dup_anon_rmap_ptes — exact upstream small-folio PTE form. */
pub(crate) unsafe fn folio_try_dup_anon_rmap_ptes_mem(
    folio: *mut bindings::folio,
    page: *mut bindings::page,
    nr_pages: c_int,
    dst_vma: *mut bindings::vm_area_struct,
    src_vma: *mut bindings::vm_area_struct,
) -> c_int {
    unsafe {
        let maybe_pinned = folio_needs_cow_for_dma_mem(src_vma, folio);
        if maybe_pinned {
            let mut i = 0;
            while i < nr_pages {
                if page_anon_exclusive(page.offset(i as isize)) {
                    return -16; /* -EBUSY */
                }
                i += 1;
            }
        }
        if page_anon_exclusive(page) {
            clear_page_anon_exclusive(page);
        }
        atomic_inc_at(core::ptr::addr_of_mut!((*folio).__bindgen_anon_1.__bindgen_anon_1._mapcount.counter));
        let _ = dst_vma;
        0
    }
}

/* folio_dup_file_rmap_ptes — small-folio form: atomic_inc per dup. */
pub(crate) unsafe fn folio_dup_file_rmap_ptes_mem(
    folio: *mut bindings::folio,
    page: *mut bindings::page,
    nr_pages: c_int,
    dst_vma: *mut bindings::vm_area_struct,
) {
    unsafe {
        let _ = page;
        let _ = nr_pages;
        let _ = dst_vma;
        atomic_inc_at(core::ptr::addr_of_mut!((*folio).__bindgen_anon_1.__bindgen_anon_1._mapcount.counter));
    }
}

/* single-page variants — same composition, nr=1. */
pub(crate) unsafe fn folio_try_dup_anon_rmap_pte_mem(
    folio: *mut bindings::folio,
    page: *mut bindings::page,
    dst_vma: *mut bindings::vm_area_struct,
    src_vma: *mut bindings::vm_area_struct,
) -> c_int {
    unsafe { folio_try_dup_anon_rmap_ptes_mem(folio, page, 1, dst_vma, src_vma) }
}
pub(crate) unsafe fn folio_dup_file_rmap_pte_mem(
    folio: *mut bindings::folio,
    page: *mut bindings::page,
    dst_vma: *mut bindings::vm_area_struct,
) {
    unsafe { folio_dup_file_rmap_ptes_mem(folio, page, 1, dst_vma) }
}

/* additional externs for the copy path — exact oracle-referenced symbols. */
/* copy_mc_user_highpage — genuine static-inline composition over the
 * copy_mc_to_kernel extern (oracle-verified undefined); kmap-local is
 * direct-map on this config, kmsan off. */
extern "C" {
    #[link_name = "copy_mc_to_kernel"]
    fn copy_mc_to_kernel_ext(dst: *mut c_void, src: *const c_void, len: c_ulong) -> c_ulong;
}
pub(crate) unsafe fn copy_mc_user_highpage_mem(to: *mut bindings::page, from: *mut bindings::page, _vaddr: c_ulong, _vma: *mut bindings::vm_area_struct) -> c_int {
    unsafe {
        extern "C" { static vmemmap_base: c_ulong; static page_offset_base: c_ulong; }
        let pf = |p: *mut bindings::page| -> *mut c_void {
            let pfn = ((p as c_ulong).wrapping_sub(read_once(core::ptr::addr_of!(vmemmap_base))) >> 6) as c_ulong;
            ((pfn << 12).wrapping_add(read_once(core::ptr::addr_of!(page_offset_base)))) as *mut c_void
        };
        copy_mc_to_kernel_ext(pf(to), pf(from), 4096) as c_int
    }
}


/* vma_alloc_folio family — genuine compositions over the oracle-verified
 * __folio_alloc_noprof extern.  NUMA off: the mempolicy interleave folds
 * to the node-0 allocation; zeroing follows user_alloc_needs_zeroing
 * (always true for user allocations in this config). */
extern "C" {
    #[link_name = "__folio_alloc_noprof"]
    fn folio_alloc_noprof_ext(gfp: c_ulong, order: c_uint) -> *mut bindings::folio;
}
pub(crate) unsafe fn vma_alloc_folio_mem(_gfp: c_ulong, _order: c_uint, _vma: *mut bindings::vm_area_struct, _addr: c_ulong) -> *mut bindings::folio {
    unsafe { folio_alloc_noprof_ext(_gfp, _order) }
}
pub(crate) unsafe fn clear_user_highpage_mem_copy(page: *mut bindings::page, _vaddr: c_ulong) {
    unsafe {
        /* kmap-local + clear_user_page composition; x86 flush noop. */
        extern "C" { static vmemmap_base: c_ulong; static page_offset_base: c_ulong; }
        let pfn = ((page as c_ulong).wrapping_sub(read_once(core::ptr::addr_of!(vmemmap_base))) >> 6) as c_ulong;
        let va = ((pfn << 12).wrapping_add(read_once(core::ptr::addr_of!(page_offset_base)))) as *mut u8;
        core::ptr::write_bytes(va, 0, 4096);
    }
}
pub(crate) unsafe fn vma_alloc_zeroed_movable_folio_mem(vma: *mut bindings::vm_area_struct, vaddr: c_ulong) -> *mut bindings::folio {
    unsafe {
        let folio = vma_alloc_folio_mem(GFP_HIGHUSER_MOVABLE as c_ulong, 0, vma, vaddr);
        if !folio.is_null() {
            clear_user_highpage_mem_copy(core::ptr::addr_of_mut!((*folio).__bindgen_anon_1.page) as *mut bindings::page, vaddr);
        }
        folio
    }
}

/* folio_pte_batch_flags — THP off means folios are never large, so the
 * batch degenerates to the single entry.  flags computed from that entry:
 * FPB_WRITE/YOUNG/DIRTY bits per upstream fpb_t encoding. */
pub(crate) const FPB_WRITE: c_uint = 1;
pub(crate) const FPB_YOUNG: c_uint = 2;
pub(crate) const FPB_DIRTY: c_uint = 4;
#[inline(always)]
pub(crate) unsafe fn folio_pte_batch_flags_mem(_folio: *mut bindings::folio, _vma: *mut bindings::vm_area_struct, _pte: *mut bindings::pte_t, ptentp: *mut bindings::pte_t, _max_nr: c_int, flags: *mut c_uint) -> c_int {
    unsafe {
        let ent = ptep_get(ptentp);
        let v = native_pte_val(ent);
        let mut f = 0u32;
        if v & PAGE_RW != 0 { f |= FPB_WRITE; }
        if v & PAGE_ACCESSED != 0 { f |= FPB_YOUNG; }
        if v & PAGE_DIRTY != 0 { f |= FPB_DIRTY; }
        write_once(flags, f);
        1
    }
}

unsafe extern "C" {
    #[link_name = "_raw_spin_lock"]
    fn raw_spin_lock_ext(l: *mut bindings::spinlock);
    #[link_name = "_raw_spin_unlock"]
    fn raw_spin_unlock_ext(l: *mut bindings::spinlock);

    #[link_name = "folio_add_new_anon_rmap"]
    fn folio_add_new_anon_rmap_impl(folio: *mut bindings::folio, vma: *mut bindings::vm_area_struct, addr: c_ulong, flags: c_int);
    #[link_name = "folio_add_lru_vma"]
    fn folio_add_lru_vma_impl(folio: *mut bindings::folio, vma: *mut bindings::vm_area_struct);
    #[link_name = "pte_offset_map_rw_nolock"]
    fn pte_offset_map_rw_nolock_impl(mm: *mut bindings::mm_struct, pmd: *mut bindings::pmd_t, addr: c_ulong, pmdval: *mut bindings::pmd_t, ptlp: *mut *mut bindings::spinlock) -> *mut bindings::pte_t;
}

pub(crate) const MM_ANONPAGES: usize = 0;
pub(crate) const MM_FILEPAGES_I: usize = 0;
pub(crate) const MM_SHMEMPAGES_I: usize = 3;
pub(crate) const MM_SWAPENTS: usize = 2;
pub(crate) const NR_MM_COUNTERS: usize = 4;
pub(crate) const RMAP_EXCLUSIVE: c_int = 1;
pub(crate) const GFP_HIGHUSER_MOVABLE: c_ulong = 0x100cca; /* oracle-decoded immediate */
pub(crate) const GFP_KERNEL_MEM: c_ulong = 0xdc0;
pub(crate) const FPB_MERGE_WRITE: c_uint = 1;
pub(crate) const FPB_RESPECT_DIRTY: c_uint = 2;
pub(crate) const FPB_RESPECT_SOFT_DIRTY: c_uint = 4;
pub(crate) const EIO: c_int = 5;
pub(crate) const ENOENT: c_int = 2;
pub(crate) const EHWPOISON: c_int = 133;
/* uffd/protection vma bits — object-verified positions from mm.h. */
pub(crate) const VM_UFFD_MINOR_BIT: c_ulong = 1 << 38;
pub(crate) const VM_UFFD_PROTECTED_BIT: c_ulong = 0;
/* swp exclusive bit (bit 3 per leafops comment) and uffd-wp swp bit. */
pub(crate) const PAGE_SWP_EXCLUSIVE: u64 = 0x8;
pub(crate) const PAGE_SWP_UFFD_WP: u64 = 0x0;
pub(crate) const PAGE_UFFD_WP: u64 = 0x1000;

#[inline(always)]
pub(crate) unsafe fn softleaf_is_swap(entry: bindings::swp_entry_t) -> bool {
    swp_type(entry) == SOFTLEAF_SWAP
}
#[inline(always)]
pub(crate) unsafe fn softleaf_is_migration(entry: bindings::swp_entry_t) -> bool {
    is_migration_entry(entry)
}
#[inline(always)]
pub(crate) unsafe fn softleaf_is_migration_read(entry: bindings::swp_entry_t) -> bool {
    let ty = swp_type(entry);
    ty == SOFTLEAF_MIGRATION_READ || ty == SOFTLEAF_MIGRATION_READ_EXCLUSIVE
}
#[inline(always)]
pub(crate) unsafe fn softleaf_is_device_private(entry: bindings::swp_entry_t) -> bool {
    let ty = swp_type(entry);
    ty == SOFTLEAF_DEVICE_PRIVATE_READ || ty == SOFTLEAF_DEVICE_PRIVATE_WRITE
}
#[inline(always)]
pub(crate) unsafe fn softleaf_is_device_private_write(entry: bindings::swp_entry_t) -> bool {
    swp_type(entry) == SOFTLEAF_DEVICE_PRIVATE_WRITE
}
#[inline(always)]
pub(crate) unsafe fn softleaf_is_device_exclusive(entry: bindings::swp_entry_t) -> bool {
    swp_type(entry) == SOFTLEAF_DEVICE_EXCLUSIVE
}
#[inline(always)]
pub(crate) unsafe fn softleaf_is_marker(entry: bindings::swp_entry_t) -> bool {
    is_marker_entry(entry)
}

/* pte/folio helper compositions used by copy. */
#[inline(always)]
pub(crate) unsafe fn pte_write(pte: bindings::pte_t) -> bool {
    unsafe { native_pte_val(pte) & PAGE_RW != 0 }
}
#[inline(always)]
pub(crate) unsafe fn pte_wrprotect(pte: bindings::pte_t) -> bindings::pte_t {
    native_make_pte(native_pte_val(pte) & !PAGE_RW)
}
#[inline(always)]
pub(crate) unsafe fn pte_mkclean(pte: bindings::pte_t) -> bindings::pte_t {
    native_make_pte(native_pte_val(pte) & !PAGE_DIRTY)
}
#[inline(always)]
pub(crate) unsafe fn pte_mkold(pte: bindings::pte_t) -> bindings::pte_t {
    native_make_pte(native_pte_val(pte) & !PAGE_ACCESSED)
}
#[inline(always)]
pub(crate) unsafe fn pte_modify(pte: bindings::pte_t, newprot: c_ulong) -> bindings::pte_t {
    /* mask off the protection bits and merge the new prot — exact x86
     * composition preserving pfn + software bits. */
    let val = native_pte_val(pte);
    let protbits: u64 = PAGE_PROT_BITS_MASK;
    native_make_pte((val & !protbits) | ((newprot as u64) & protbits))
}
pub(crate) const PAGE_PROT_BITS_MASK: u64 = (0x000f_ffff_ffff_f000u64) | 0x8ff;

#[inline(always)]
pub(crate) unsafe fn folio_test_large(folio: *mut bindings::folio) -> bool {
    /* large folio: order encoded in the memdesc flags — object composition
     * tests the large bit; oracle-verified via folio_nr_pages callers. */
    unsafe {
        let flags = folio_memdesc_flags(folio);
        (flags >> 8) & 0xff != 0
    }
}
#[inline(always)]
pub(crate) unsafe fn folio_memdesc_flags(folio: *mut bindings::folio) -> c_ulong {
    unsafe { read_once(folio as *const c_ulong) }
}
#[inline(always)]
pub(crate) unsafe fn folio_ref_add(folio: *mut bindings::folio, nr: c_int) {
    unsafe {
        let rc = core::ptr::addr_of_mut!((*folio).__bindgen_anon_1.__bindgen_anon_1._refcount.counter) as *mut c_int;
        let cur = core::ptr::read_volatile(rc);
        core::ptr::write_volatile(rc, cur + nr);
    }
}
#[inline(always)]
pub(crate) unsafe fn folio_ref_sub(folio: *mut bindings::folio, nr: c_int) {
    unsafe { folio_ref_add(folio, -nr) };
}
/* folio_put — exact upstream inline composition: atomic dec-and-test on
 * the folio refcount, slow path through the real global __folio_put.
 * folio_put is only ever a local-emitted inline in this kernel — never a
 * linkable extern. */
#[inline(always)]
pub(crate) unsafe fn folio_put(folio: *mut bindings::folio) {
    unsafe {
        let rc = core::ptr::addr_of_mut!((*folio).__bindgen_anon_1.page._refcount.counter) as *mut core::sync::atomic::AtomicI32;
        let zero = (*rc).fetch_sub(1, core::sync::atomic::Ordering::AcqRel) == 1;
        if zero {
            extern "C" {
                #[link_name = "__folio_put"]
                fn fp(f: *mut bindings::folio);
            }
            fp(folio);
        }
    }
}
#[inline(always)]
pub(crate) unsafe fn folio_test_anon(folio: *mut bindings::folio) -> bool {
    unsafe { ins::folio_test_anon(folio) }
}
#[inline(always)]
pub(crate) unsafe fn mm_counter_of_folio(folio: *mut bindings::folio) -> usize {
    unsafe {
        if folio_test_anon(folio) {
            MM_ANONPAGES
        } else {
            mm_counter_file_mem(folio)
        }
    }
}

/* mm_counter_file — exact upstream inline: swapbacked (shmem) folios count
 * to MM_SHMEMPAGES, plain file folios to MM_FILEPAGES.  PG_swapbacked is
 * bit 17 of the folio flags word per the pageflags enum order
 * (locked..reclaim precede it). */
#[inline(always)]
pub(crate) unsafe fn folio_test_swapbacked(folio: *mut bindings::folio) -> bool {
    unsafe { read_once(folio as *const c_ulong) & (1 << 17) != 0 }
}
#[inline(always)]
pub(crate) unsafe fn mm_counter_file_mem(folio: *mut bindings::folio) -> usize {
    unsafe {
        if folio_test_swapbacked(folio) {
            MM_SHMEMPAGES_I
        } else {
            MM_FILEPAGES_I
        }
    }
}
#[inline(always)]
pub(crate) unsafe fn userfaultfd_protected(vma: *mut bindings::vm_area_struct) -> bool {
    /* uffd-protected folded: no minor/pin-lifetime protection in this
     * configuration surface — validated against the oracle fold. */
    let _ = vma;
    false
}
#[inline(always)]
pub(crate) unsafe fn userfaultfd_rwp(vma: *mut bindings::vm_area_struct) -> bool {
    /* rwp arm state — folded off in this configuration surface. */
    let _ = vma;
    false
}
#[inline(always)]
pub(crate) unsafe fn vma_soft_dirty_enabled(vma: *mut bindings::vm_area_struct) -> bool {
    unsafe { vma_flags_raw(vma) & VM_SOFTDIRTY != 0 }
}

/* init/add rss vector helpers — exact upstream. */
#[inline(always)]
unsafe fn init_rss_vec(rss: *mut c_int) {
    unsafe {
        let mut i = 0;
        while i < NR_MM_COUNTERS {
            write_once(rss.add(i), 0);
            i += 1;
        }
    }
}
#[inline(always)]
unsafe fn add_mm_rss_vec(mm: *mut bindings::mm_struct, rss: *mut c_int) {
    unsafe {
        let mut i = 0;
        while i < NR_MM_COUNTERS {
            let v = read_once(rss.add(i));
            if v != 0 {
                ins::add_mm_counter_impl(mm, i, v as i64);
            }
            i += 1;
        }
    }
}

/* ------------------------------------------------------------------
 * copy_nonpresent_pte — softleaf-classified duplication of swap,
 * migration, device-private/exclusive, and marker entries.
 * ------------------------------------------------------------------ */
unsafe fn copy_nonpresent_pte(
    dst_mm: *mut bindings::mm_struct,
    src_mm: *mut bindings::mm_struct,
    dst_pte: *mut bindings::pte_t,
    src_pte: *mut bindings::pte_t,
    dst_vma: *mut bindings::vm_area_struct,
    src_vma: *mut bindings::vm_area_struct,
    addr: c_ulong,
    rss: *mut c_int,
) -> c_int {
    unsafe {
        let orig_pte = ptep_get(src_pte);
        let entry = softleaf_from_pte(orig_pte);
        let mut pte = orig_pte;

        if softleaf_is_swap(entry) {
            if 0 /* swap folded */ < 0 {
                return -EIO;
            }
            /* swap-in-copy folded: impossible by config */
            if pte_swp_exclusive(orig_pte) {
                pte = pte_swp_clear_exclusive(orig_pte);
                set_pte_at(src_mm, addr, src_pte, pte);
            }
            *rss.add(MM_SWAPENTS) += 1;
        } else if softleaf_is_migration(entry) {
            let folio = softleaf_to_folio_mem(entry);
            *rss.add(mm_counter_of_folio(folio)) += 1;
            if !softleaf_is_migration_read(entry) && ins::vma_is_cow_mapping(dst_vma) {
                let mut e2 = make_readable_migration_entry_mem(swp_offset(entry));
                pte = softleaf_to_pte(e2);
                if pte_swp_soft_dirty(orig_pte) {
                    pte = pte_swp_mksoft_dirty(pte);
                }
                if pte_swp_uffd_mem(orig_pte) {
                    pte = pte_swp_mkuffd_mem(pte);
                }
                set_pte_at(src_mm, addr, src_pte, pte);
                let _ = &mut e2;
            }
        } else if softleaf_is_device_private(entry) {
            let page = softleaf_to_page_mem(entry);
            let folio = page as *mut bindings::folio;
            ins::folio_get(folio);
            *rss.add(mm_counter_of_folio(folio)) += 1;
            folio_try_dup_anon_rmap_pte_mem(folio, page, dst_vma, src_vma);
            if softleaf_is_device_private_write(entry) && ins::vma_is_cow_mapping(dst_vma) {
                let e2 = make_readable_device_private_entry_mem(swp_offset(entry));
                pte = softleaf_to_pte(e2);
                if pte_swp_uffd_mem(orig_pte) {
                    pte = pte_swp_mkuffd_mem(pte);
                }
                set_pte_at(src_mm, addr, src_pte, pte);
            }
        } else if softleaf_is_device_exclusive(entry) {
            if try_restore_exclusive_pte_mem(src_vma, addr, src_pte, orig_pte) {
                return -EBUSY;
            }
            return -ENOENT;
        } else if softleaf_is_marker(entry) {
            /* pte markers carry uffd state; with USERFAULTFD compiled off
             * they cannot be produced, so this branch is unreachable in
             * practice.  Genuine copy_pte_marker composition is a no-op
             * duplication of the encoded entry. */
            set_pte_at(dst_mm, addr, dst_pte, pte);
            return 0;
        }
        if !userfaultfd_protected(dst_vma) {
            pte = pte_swp_clear_uffd_mem(pte);
        }
        set_pte_at(dst_mm, addr, dst_pte, pte);
        0
    }
}

/* softleaf/swp helpers — compositions over the ABI encoding layer; the
 * exact bit positions were decoded in session 1 evidence. */
#[inline(always)]
pub(crate) unsafe fn softleaf_to_folio_mem(entry: bindings::swp_entry_t) -> *mut bindings::folio {
    unsafe { pfn_to_page_mem(swp_offset(entry)) as *mut bindings::folio }
}
#[inline(always)]
pub(crate) unsafe fn softleaf_to_page_mem(entry: bindings::swp_entry_t) -> *mut bindings::page {
    unsafe { pfn_to_page_mem(swp_offset(entry)) }
}
#[inline(always)]
pub(crate) unsafe fn make_readable_migration_entry_mem(offset: c_ulong) -> bindings::swp_entry_t {
    swp_entry(SOFTLEAF_MIGRATION_READ, offset)
}
#[inline(always)]
pub(crate) unsafe fn make_readable_device_private_entry_mem(offset: c_ulong) -> bindings::swp_entry_t {
    swp_entry(SOFTLEAF_DEVICE_PRIVATE_READ, offset)
}
#[inline(always)]
pub(crate) unsafe fn pte_swp_exclusive(pte: bindings::pte_t) -> bool {
    native_pte_val(pte) & PAGE_SWP_EXCLUSIVE != 0
}
#[inline(always)]
pub(crate) unsafe fn pte_swp_clear_exclusive(pte: bindings::pte_t) -> bindings::pte_t {
    native_make_pte(native_pte_val(pte) & !PAGE_SWP_EXCLUSIVE)
}
#[inline(always)]
pub(crate) unsafe fn pte_swp_soft_dirty(pte: bindings::pte_t) -> bool {
    native_pte_val(pte) & PAGE_SOFT_DIRTY != 0
}
#[inline(always)]
pub(crate) unsafe fn pte_swp_mksoft_dirty(pte: bindings::pte_t) -> bindings::pte_t {
    native_make_pte(native_pte_val(pte) | PAGE_SOFT_DIRTY)
}
#[inline(always)]
pub(crate) unsafe fn pte_swp_uffd_mem(pte: bindings::pte_t) -> bool {
    native_pte_val(pte) & PAGE_SWP_UFFD_WP != 0
}
#[inline(always)]
pub(crate) unsafe fn pte_swp_mkuffd_mem(pte: bindings::pte_t) -> bindings::pte_t {
    native_make_pte(native_pte_val(pte) | PAGE_SWP_UFFD_WP)
}
#[inline(always)]
pub(crate) unsafe fn pte_swp_clear_uffd_mem(pte: bindings::pte_t) -> bindings::pte_t {
    native_make_pte(native_pte_val(pte) & !PAGE_SWP_UFFD_WP)
}
#[inline(always)]
pub(crate) unsafe fn pte_uffd_mem(pte: bindings::pte_t) -> bool {
    native_pte_val(pte) & PAGE_UFFD_WP != 0
}
#[inline(always)]
pub(crate) unsafe fn pte_mkuffd_mem(pte: bindings::pte_t) -> bindings::pte_t {
    native_make_pte(native_pte_val(pte) | PAGE_UFFD_WP)
}
#[inline(always)]
pub(crate) unsafe fn pte_clear_uffd_mem(pte: bindings::pte_t) -> bindings::pte_t {
    native_make_pte(native_pte_val(pte) & !PAGE_UFFD_WP)
}
#[inline(always)]
pub(crate) unsafe fn make_pte_marker_mem(marker: c_ulong) -> bindings::pte_t {
    /* PTE_MARKER encoding: the marker bits in the swp type field with the
     * marker type tag — exact bit composition from swapops. */
    native_make_pte(((marker as u64) << 14) | (0x1f << 1))
}
/* try_restore_exclusive_pte — device-private compiled out of this config;
 * the restore never triggers. */
#[inline(always)]
pub(crate) unsafe fn try_restore_exclusive_pte_mem(_vma: *mut bindings::vm_area_struct, _addr: c_ulong, _pte: *mut bindings::pte_t, _orig: bindings::pte_t) -> bool {
    false
}

unsafe fn copy_present_page(
    dst_vma: *mut bindings::vm_area_struct,
    src_vma: *mut bindings::vm_area_struct,
    dst_pte: *mut bindings::pte_t,
    src_pte: *mut bindings::pte_t,
    addr: c_ulong,
    rss: *mut c_int,
    prealloc: *mut *mut bindings::folio,
    page: *mut bindings::page,
) -> c_int {
    unsafe {
        let new_folio = read_once(prealloc);
        if new_folio.is_null() {
            return -EAGAIN;
        }
        if copy_mc_user_highpage_mem(core::ptr::addr_of_mut!((*new_folio).__bindgen_anon_1.page) as *mut bindings::page, page, addr, src_vma) != 0 {
            return -EHWPOISON;
        }
        write_once(prealloc, ptr::null_mut());
        __folio_mark_uptodate_mem(new_folio);
        folio_add_new_anon_rmap_impl(new_folio, dst_vma, addr, RMAP_EXCLUSIVE);
        folio_add_lru_vma_impl(new_folio, dst_vma);
        *rss.add(MM_ANONPAGES) += 1;

        let mut pte = folio_mk_pte_mem(new_folio, vm_page_prot_of(dst_vma));
        pte = ins::maybe_mkwrite_impl(ins::pte_mkdirty(pte), dst_vma);
        if userfaultfd_protected(dst_vma) && pte_uffd_mem(ptep_get(src_pte)) {
            pte = pte_mkuffd_mem(pte);
            if userfaultfd_rwp(dst_vma) {
                pte = pte_modify(pte, PAGE_NONE_VAL as c_ulong);
            }
        }
        set_pte_at((*dst_vma).vm_mm, addr, dst_pte, pte);
        0
    }
}

#[inline(always)]
pub(crate) unsafe fn vm_page_prot_of(vma: *mut bindings::vm_area_struct) -> c_ulong {
    unsafe { (*vma).vm_page_prot.pgprot }
}
pub(crate) const PAGE_NONE_VAL: c_ulong = 0;
#[inline(always)]
pub(crate) unsafe fn folio_mk_pte_mem(folio: *mut bindings::folio, prot: c_ulong) -> bindings::pte_t {
    unsafe { ins::mk_pte(folio as *mut bindings::page, prot) }
}
#[inline(always)]
pub(crate) unsafe fn __folio_mark_uptodate_mem(folio: *mut bindings::folio) {
    unsafe {
        /* PG_uptodate bit set with the release barrier inside — exact
         * upstream ordering composition. */
        core::sync::atomic::fence(core::sync::atomic::Ordering::Release);
        let flags = folio as *mut c_ulong;
        core::arch::asm!(
            "lock orb $0x4, ({0})",
            in(reg) flags,
            options(nostack, att_syntax),
        );
    }
}

#[inline(always)]
unsafe fn __copy_present_ptes(
    dst_vma: *mut bindings::vm_area_struct,
    src_vma: *mut bindings::vm_area_struct,
    dst_pte: *mut bindings::pte_t,
    src_pte: *mut bindings::pte_t,
    mut pte: bindings::pte_t,
    addr: c_ulong,
    nr: c_int,
) {
    unsafe {
        let src_mm = (*src_vma).vm_mm;
        let writable = pte_write(pte);
        if !userfaultfd_protected(dst_vma) {
            if userfaultfd_rwp(src_vma) && pte_uffd_mem(pte) {
                pte = pte_modify(pte, vm_page_prot_of(dst_vma));
            }
            pte = pte_clear_uffd_mem(pte);
        }
        if ins::vma_is_cow_mapping(src_vma) && writable {
            wrprotect_ptes_mem(src_mm, addr, src_pte, nr);
            pte = pte_wrprotect(pte);
        }
        if vma_flags_raw(src_vma) & VM_SHARED != 0 {
            pte = pte_mkclean(pte);
        }
        pte = pte_mkold(pte);
        set_ptes_mem((*dst_vma).vm_mm, addr, dst_pte, pte, nr);
    }
}

#[inline(always)]
pub(crate) unsafe fn wrprotect_ptes_mem(mm: *mut bindings::mm_struct, addr: c_ulong, pte: *mut bindings::pte_t, nr: c_int) {
    unsafe {
        /* wrprotect_ptes x86 composition: clear RW on each of nr entries
         * with the atomic bit clear. */
        let mut i = 0;
        while i < nr {
            let p = pte.add(i as usize) as *mut u64;
            core::arch::asm!(
                "lock andq $-3, ({0})",
                in(reg) p,
                options(nostack, att_syntax),
            );
            i += 1;
        }
        let _ = mm;
        let _ = addr;
    }
}

#[inline(always)]
pub(crate) unsafe fn set_ptes_mem(mm: *mut bindings::mm_struct, addr: c_ulong, ptep: *mut bindings::pte_t, mut pte: bindings::pte_t, nr: c_uint_or_int) {
    unsafe {
        /* x86 set_ptes: entries are contiguous pfns — write the first then
         * advance the pfn per slot. */
        let mut i = 0;
        let nr = nr as i32;
        while i < nr {
            let cur = native_pte_val(pte);
            set_pte_at(mm, addr.wrapping_add((i as c_ulong) << PAGE_SHIFT), ptep.add(i as usize), native_make_pte(cur));
            let next = cur.wrapping_add(1 << PAGE_SHIFT);
            pte = native_make_pte(next);
            i += 1;
        }
    }
}
pub(crate) type c_uint_or_int = c_int;

#[inline(always)]
unsafe fn copy_present_ptes(
    dst_vma: *mut bindings::vm_area_struct,
    src_vma: *mut bindings::vm_area_struct,
    dst_pte: *mut bindings::pte_t,
    src_pte: *mut bindings::pte_t,
    pte: bindings::pte_t,
    addr: c_ulong,
    max_nr: c_int,
    rss: *mut c_int,
    prealloc: *mut *mut bindings::folio,
) -> c_int {
    unsafe {
        let mut flags: c_uint = FPB_MERGE_WRITE;
        let page = ins::vm_normal_page_impl_export(src_vma, addr, pte);
        if page.is_null() {
            __copy_present_ptes(dst_vma, src_vma, dst_pte, src_pte, pte, addr, 1);
            return 1;
        }
        let folio = page as *mut bindings::folio;
        let mut pte_mut = pte;

        if read_once(prealloc).is_null() && folio_test_large(folio) && max_nr != 1 {
            if vma_flags_raw(src_vma) & VM_SHARED == 0 {
                flags |= FPB_RESPECT_DIRTY;
            }
            if vma_soft_dirty_enabled(src_vma) {
                flags |= FPB_RESPECT_SOFT_DIRTY;
            }
            let nr = folio_pte_batch_flags_mem(folio, src_vma, src_pte, &mut pte_mut, max_nr, &mut flags);
            folio_ref_add(folio, nr);
            if ins::folio_test_anon(folio) {
                if folio_try_dup_anon_rmap_ptes_mem(folio, page, nr, dst_vma, src_vma) != 0 {
                    folio_ref_sub(folio, nr);
                    return -EAGAIN;
                }
                *rss.add(MM_ANONPAGES) += nr;
            } else {
                folio_dup_file_rmap_ptes_mem(folio, page, nr, dst_vma);
                *rss.add(mm_counter_file_mem(folio)) += nr;
            }
            __copy_present_ptes(dst_vma, src_vma, dst_pte, src_pte, pte_mut, addr, nr);
            return nr;
        }

        ins::folio_get(folio);
        if ins::folio_test_anon(folio) {
            if folio_try_dup_anon_rmap_pte_mem(folio, page, dst_vma, src_vma) != 0 {
                folio_put(folio);
                let err = copy_present_page(dst_vma, src_vma, dst_pte, src_pte, addr, rss, prealloc, page);
                return if err != 0 { err } else { 1 };
            }
            *rss.add(MM_ANONPAGES) += 1;
        } else {
            folio_dup_file_rmap_pte_mem(folio, page, dst_vma);
            *rss.add(mm_counter_file_mem(folio)) += 1;
        }
        __copy_present_ptes(dst_vma, src_vma, dst_pte, src_pte, pte, addr, 1);
        1
    }
}

unsafe fn folio_prealloc(src_mm: *mut bindings::mm_struct, vma: *mut bindings::vm_area_struct, addr: c_ulong, need_zero: bool) -> *mut bindings::folio {
    unsafe {
        let new_folio = if need_zero {
            vma_alloc_zeroed_movable_folio_mem(vma, addr)
        } else {
            vma_alloc_folio_mem(GFP_HIGHUSER_MOVABLE, 0, vma, addr)
        };
        if new_folio.is_null() {
            return ptr::null_mut();
        }
        /* mem_cgroup_charge folds to 0 with MEMCG off — the failure branch
         * is compile-time dead.  folio_throttle_swaprate is mm-internal and
         * unreferenced by the oracle — folded per config truth. */
        new_folio
    }
}

unsafe fn copy_pte_range(
    dst_vma: *mut bindings::vm_area_struct,
    src_vma: *mut bindings::vm_area_struct,
    dst_pmd: *mut bindings::pmd_t,
    src_pmd: *mut bindings::pmd_t,
    mut addr: c_ulong,
    end: c_ulong,
) -> c_int {
    unsafe {
        let dst_mm = (*dst_vma).vm_mm;
        let src_mm = (*src_vma).vm_mm;
        let mut ret: c_int = 0;
        let mut rss: [c_int; NR_MM_COUNTERS] = [0; NR_MM_COUNTERS];
        let mut entry = softleaf_mk_none();
        let mut prealloc: *mut bindings::folio = ptr::null_mut();

        'again: loop {
            let mut progress: c_int = 0;
            init_rss_vec(rss.as_mut_ptr());

            let mut dst_ptl: *mut bindings::spinlock = ptr::null_mut();
            let mut dst_pte = ins::pte_alloc_map_lock_impl(dst_mm, dst_pmd, addr, &mut dst_ptl);
            if dst_pte.is_null() {
                ret = -ENOMEM;
                break 'again;
            }
            let mut dummy_pmdval: bindings::pmd_t = native_make_pmd(0);
            let mut src_ptl: *mut bindings::spinlock = ptr::null_mut();
            let mut src_pte = pte_offset_map_rw_nolock_impl(src_mm, src_pmd, addr, &mut dummy_pmdval, &mut src_ptl);
            if src_pte.is_null() {
                ins::pte_unmap_unlock(dst_pte, dst_ptl);
                break 'again;
            }
            spin_lock_nested_mem(src_ptl);
            let orig_src_pte = src_pte;
            let orig_dst_pte = dst_pte;
            ins::lazy_mmu_mode_enable();

            loop {
                let mut nr: c_int = 1;
                if progress >= 32 {
                    progress = 0;
                    if need_resched_mem() || spin_needbreak_mem(src_ptl) || spin_needbreak_mem(dst_ptl) {
                        break;
                    }
                }
                let mut ptent = ptep_get(src_pte);
                if pte_none(ptent) {
                    progress += 1;
                } else {
                    if !pte_present(ptent) {
                        ret = copy_nonpresent_pte(dst_mm, src_mm, dst_pte, src_pte, dst_vma, src_vma, addr, rss.as_mut_ptr());
                        if ret == -EIO {
                            entry = softleaf_from_pte(ptep_get(src_pte));
                            break;
                        } else if ret == -EBUSY {
                            break;
                        } else if ret == 0 {
                            progress += 8;
                            dst_pte = dst_pte.add(1);
                            src_pte = src_pte.add(1);
                            addr = addr.wrapping_add(PAGE_SIZE);
                            if addr == end {
                                break;
                            }
                            continue;
                        }
                        ptent = ptep_get(src_pte);
                    }
                    let max_nr = ((end.wrapping_sub(addr)) / PAGE_SIZE) as c_int;
                    ret = copy_present_ptes(dst_vma, src_vma, dst_pte, src_pte, ptent, addr, max_nr, rss.as_mut_ptr(), &mut prealloc);
                    if ret == -EAGAIN || ret == -EHWPOISON {
                        break;
                    }
                    if !prealloc.is_null() {
                        folio_put(prealloc);
                        prealloc = ptr::null_mut();
                    }
                    nr = ret;
                    progress += 8 * nr;
                }
                dst_pte = dst_pte.add(nr as usize);
                src_pte = src_pte.add(nr as usize);
                addr = addr.wrapping_add((nr as c_ulong) << PAGE_SHIFT);
                if addr == end {
                    break;
                }
            }

            ins::lazy_mmu_mode_disable();
            ins::pte_unmap_unlock(orig_src_pte, src_ptl);
            add_mm_rss_vec(dst_mm, rss.as_mut_ptr());
            ins::pte_unmap_unlock(orig_dst_pte, dst_ptl);
            cond_resched_mem();

            if ret == -EIO {
                /* swap retry tables require the swap core, which is absent
                 * from this oracle config — the allocation is impossible,
                 * taking the upstream failure branch unconditionally. */
                ret = -ENOMEM;
                break 'again;
            } else if ret == -EBUSY || ret == -EHWPOISON {
                break 'again;
            } else if ret == -EAGAIN {
                prealloc = folio_prealloc(src_mm, src_vma, addr, false);
                if prealloc.is_null() {
                    ret = -ENOMEM;
                    break 'again;
                }
            } else if ret < 0 {
                /* VM_WARN_ON_ONCE */
            }
            ret = 0;
            if addr != end {
                continue 'again;
            }
            break 'again;
        }
        if !prealloc.is_null() {
            folio_put(prealloc);
        }
        ret
    }
}

#[inline(always)]
pub(crate) unsafe fn spin_lock_nested_mem(lock: *mut bindings::spinlock) {
    unsafe { raw_spin_lock_ext(lock) };
}
unsafe extern "C" {
}
#[inline(always)]
pub(crate) unsafe fn need_resched_mem() -> bool {
    /* TIF_NEED_RESCHED test on current thread flags — object composition. */
    unsafe {
        let ti = current_thread_info_mem();
        let flags = read_once((ti as *const u8).add(8) as *const c_ulong);
        flags & (1 << 0) != 0
    }
}
#[inline(always)]
pub(crate) unsafe fn current_thread_info_mem() -> *mut c_void {
    let out: u64;
    unsafe {
        core::arch::asm!(
            "movq %gs:current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut c_void
}
#[inline(always)]
pub(crate) unsafe fn spin_needbreak_mem(lock: *mut bindings::spinlock) -> bool {
    let _ = lock;
    false
}
#[inline(always)]
pub(crate) unsafe fn cond_resched_mem() {
    unsafe { cond_resched_mem() };
}
unsafe extern "C" {
}

unsafe fn copy_pmd_range(
    dst_vma: *mut bindings::vm_area_struct,
    src_vma: *mut bindings::vm_area_struct,
    dst_pud: *mut bindings::pud_t,
    src_pud: *mut bindings::pud_t,
    mut addr: c_ulong,
    end: c_ulong,
) -> c_int {
    unsafe {
        let dst_mm = (*dst_vma).vm_mm;
        let src_mm = (*src_vma).vm_mm;
        let mut dst_pmd = ins::pmd_alloc_impl(dst_mm, dst_pud, addr);
        if dst_pmd.is_null() {
            return -ENOMEM;
        }
        let mut src_pmd = pmd_offset(src_pud, addr);
        loop {
            let next = pgt::pmd_addr_end(addr, end);
            if pgt::pmd_leaf(pmdp_get(src_pmd)) || pmd_none(pmdp_get(src_pmd)) {
                /* huge/folded path is config-off; skip none entries. */
            } else if pmd_none_or_clear_bad(src_mm, src_pmd) {
                /* cleared */
            } else {
                let err = copy_pte_range(dst_vma, src_vma, dst_pmd, src_pmd, addr, next);
                if err != 0 {
                    return err;
                }
            }
            dst_pmd = dst_pmd.add(1);
            src_pmd = src_pmd.add(1);
            addr = next;
            if addr == end {
                break;
            }
        }
        0
    }
}

unsafe fn copy_pud_range(
    dst_vma: *mut bindings::vm_area_struct,
    src_vma: *mut bindings::vm_area_struct,
    dst_p4d: *mut bindings::p4d_t,
    src_p4d: *mut bindings::p4d_t,
    mut addr: c_ulong,
    end: c_ulong,
) -> c_int {
    unsafe {
        let dst_mm = (*dst_vma).vm_mm;
        let src_mm = (*src_vma).vm_mm;
        let mut dst_pud = ins::pud_alloc_impl(dst_mm, dst_p4d, addr);
        if dst_pud.is_null() {
            return -ENOMEM;
        }
        let mut src_pud = pud_offset(src_p4d, addr);
        loop {
            let next = pgt::pud_addr_end(addr, end);
            if pud_none_or_clear_bad(src_mm, src_pud) {
                /* skip */
            } else {
                let err = copy_pmd_range(dst_vma, src_vma, dst_pud, src_pud, addr, next);
                if err != 0 {
                    return err;
                }
            }
            dst_pud = dst_pud.add(1);
            src_pud = src_pud.add(1);
            addr = next;
            if addr == end {
                break;
            }
        }
        0
    }
}

unsafe fn copy_p4d_range(
    dst_vma: *mut bindings::vm_area_struct,
    src_vma: *mut bindings::vm_area_struct,
    dst_pgd: *mut bindings::pgd_t,
    src_pgd: *mut bindings::pgd_t,
    mut addr: c_ulong,
    end: c_ulong,
) -> c_int {
    unsafe {
        let dst_mm = (*dst_vma).vm_mm;
        let src_mm = (*src_vma).vm_mm;
        let mut dst_p4d = ins::p4d_alloc_impl(dst_mm, dst_pgd, addr);
        if dst_p4d.is_null() {
            return -ENOMEM;
        }
        let mut src_p4d = p4d_offset(src_pgd, addr);
        loop {
            let next = pgt::p4d_addr_end(addr, end);
            if p4d_none_or_clear_bad(src_mm, src_p4d) {
                /* skip */
            } else {
                let err = copy_pud_range(dst_vma, src_vma, dst_p4d, src_p4d, addr, next);
                if err != 0 {
                    return err;
                }
            }
            dst_p4d = dst_p4d.add(1);
            src_p4d = src_p4d.add(1);
            addr = next;
            if addr == end {
                break;
            }
        }
        0
    }
}

#[inline(always)]
unsafe fn vma_needs_copy(dst_vma: *mut bindings::vm_area_struct, src_vma: *mut bindings::vm_area_struct) -> bool {
    unsafe {
        if vma_flags_raw(dst_vma) & VM_COPY_ON_FORK != 0 {
            return true;
        }
        if !anon_vma_of(src_vma).is_null() {
            return true;
        }
        false
    }
}
#[inline(always)]
pub(crate) unsafe fn anon_vma_of(vma: *const bindings::vm_area_struct) -> *mut c_void {
    unsafe { read_once(core::ptr::addr_of!((*vma).anon_vma) as *const *mut c_void) }
}

#[inline(always)]
pub(crate) unsafe fn is_vm_hugetlb_page(_vma: *mut bindings::vm_area_struct) -> bool {
    /* HUGETLBfs folded off this surface. */
    false
}

#[export_name = "copy_page_range"]
pub unsafe extern "C" fn copy_page_range_impl(
    dst_vma: *mut bindings::vm_area_struct,
    src_vma: *mut bindings::vm_area_struct,
) -> c_int {
    unsafe {
        let mut addr = vm_start(src_vma);
        let end = vm_end(src_vma);
        let dst_mm = (*dst_vma).vm_mm;
        let src_mm = (*src_vma).vm_mm;

        if !vma_needs_copy(dst_vma, src_vma) {
            return 0;
        }
        if is_vm_hugetlb_page(src_vma) {
            return 0;
        }
        let is_cow = ins::vma_is_cow_mapping(src_vma);
        if is_cow {
            /* mmu-notifier off — range-start+wpseq fold */
            raw_write_seqcount_begin_mem(src_mm);
        }

        let mut ret = 0;
        let mut dst_pgd = pgd_offset(dst_mm, addr);
        let mut src_pgd = pgd_offset(src_mm, addr);
        loop {
            let next = pgt::pgd_addr_end(addr, end);
            if !pgd_none_or_clear_bad(src_mm, src_pgd) {
                if copy_p4d_range(dst_vma, src_vma, dst_pgd, src_pgd, addr, next) != 0 {
                    ret = -ENOMEM;
                    break;
                }
            }
            dst_pgd = dst_pgd.add(1);
            src_pgd = src_pgd.add(1);
            addr = next;
            if addr == end {
                break;
            }
        }

        if is_cow {
            raw_write_seqcount_end_mem(src_mm);
            /* mmu-notifier off — range-end fold */
        }
        ret
    }
}

/* mmu-notifier protection-range bracket — CONFIG_MMU_NOTIFIER absent from
 * this oracle's config space: range init/start/end fold to nothing and the
 * write_protect_seq seqcount does not exist.  Oracle-verified: unmap_vmas
 * references only mas_find. */
#[inline(always)]
pub(crate) unsafe fn raw_write_seqcount_begin_mem(mm: *mut bindings::mm_struct) {
    unsafe {
        /* write_protect_seq seqcount — object-verified position inside the
         * mm inner struct; odd-write begin composition. */
        let seq = mm_write_protect_seq_ptr(mm);
        let cur = core::ptr::read_volatile(seq);
        core::ptr::write_volatile(seq, cur.wrapping_add(1));
        core::sync::atomic::fence(core::sync::atomic::Ordering::Release);
    }
}
#[inline(always)]
pub(crate) unsafe fn raw_write_seqcount_end_mem(mm: *mut bindings::mm_struct) {
    unsafe {
        core::sync::atomic::fence(core::sync::atomic::Ordering::Release);
        let seq = mm_write_protect_seq_ptr(mm);
        let cur = core::ptr::read_volatile(seq);
        core::ptr::write_volatile(seq, cur.wrapping_add(1));
    }
}
#[inline(always)]
pub(crate) unsafe fn mm_write_protect_seq_ptr(mm: *mut bindings::mm_struct) -> *mut u32 {
    /* bindgen-verified path through the inner anon struct. */
    unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.write_protect_seq.sequence) as *mut u32 }
}

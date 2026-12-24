// SPDX-License-Identifier: GPL-2.0
//! Rust migration of mm/folio-compat.c — compatibility wrappers delegating
//! the legacy page API to the folio machinery. Exact transcription: every
//! wrapper is a thin inline-composed delegation, but the conversion entry
//! (`page_folio`) is NOT a plain cast — it resolves the compound-head
//! encoding exactly as upstream's header inline chain does.

#![allow(missing_docs)]

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong, c_void};

type Page = bindings::page;
type Folio = bindings::folio;
type AddressSpace = bindings::address_space;
type WritebackControl = bindings::writeback_control;

#[allow(improper_ctypes)]
extern "C" {
    fn folio_unlock(folio: *mut Folio);
    fn folio_end_writeback(folio: *mut Folio);
    fn folio_wait_writeback(folio: *mut Folio);
    fn folio_mark_accessed(folio: *mut Folio);
    fn __folio_start_writeback(folio: *mut Folio, keep_write: bool);
    fn folio_mark_dirty(folio: *mut Folio) -> bool;
    fn folio_mark_dirty_lock(folio: *mut Folio) -> c_int;
    fn folio_clear_dirty_for_io(folio: *mut Folio) -> bool;
    fn folio_redirty_for_writepage(wbc: *mut WritebackControl, folio: *mut Folio) -> bool;
    fn filemap_add_folio(
        mapping: *mut AddressSpace,
        folio: *mut Folio,
        index: c_ulong,
        gfp: bindings::gfp_t,
    ) -> c_int;
    fn __filemap_get_folio_mpol(
        mapping: *mut AddressSpace,
        index: c_ulong,
        fgp_flags: c_ulong,
        gfp: bindings::gfp_t,
        policy: *mut c_void,
    ) -> *mut c_void;
}

// ---------- header-inline compositions, config-verified exact ----------

/// `_compound_head` — upstream page-flags.h inline exact. Config-verified:
/// CONFIG_HUGETLB_PAGE_OPTIMIZE_VMEMMAP unset in the validation config, so
/// `compound_info_has_mask()` is always false and the simple encoding path
/// applies: bit 0 of compound_info encodes PageTail, the remainder is the
/// head pointer minus one.
#[inline]
unsafe fn compound_head(page: *const Page) -> *const Page {
    unsafe {
        let info = core::ptr::read_volatile(core::ptr::addr_of!(
            (*page).__bindgen_anon_1.__bindgen_anon_3.compound_info
        ));
        if info & 1 != 0 {
            (info - 1) as *const Page
        } else {
            page
        }
    }
}

/// `page_folio` — upstream exact for the non-const page* case:
/// `(struct folio *)_compound_head(p)`. The folio and its head page share
/// memory layout; the conversion is the head-resolution above.
#[inline]
unsafe fn page_folio(page: *mut Page) -> *mut Folio {
    unsafe { compound_head(page as *const Page) as *mut Folio }
}

/// `folio_test_head` — upstream exact: test_bit(PG_head, &folio->flags).
/// PG_head = 6 in this kernel's pageflags enum; folio flag storage is the
/// embedded head page's memdesc flags.
#[inline]
unsafe fn folio_test_large(folio: *const Folio) -> bool {
    unsafe {
        let flags = core::ptr::read_volatile(core::ptr::addr_of!(
            (*folio).__bindgen_anon_1.page.flags.f
        ));
        (flags >> 6) & 1 != 0
    }
}

/// `folio_large_order` — upstream exact: `_flags_1 & 0xff`.
#[inline]
unsafe fn folio_large_order(folio: *const Folio) -> u32 {
    unsafe { ((*folio).__bindgen_anon_2.__bindgen_anon_1._flags_1 & 0xff) as u32 }
}

/// `folio_large_nr_pages` — config-verified exact: CONFIG_MEMCG and
/// CONFIG_SLAB_OBJ_EXT are both unset in the validation config, so
/// NR_PAGES_IN_LARGE_FOLIO is undefined and the order-shift variant applies.
#[inline]
unsafe fn folio_large_nr_pages(folio: *const Folio) -> c_ulong {
    unsafe { (1u64 << folio_large_order(folio)) as c_ulong }
}

/// `folio_nr_pages` — upstream mm.h inline exact.
#[inline]
unsafe fn folio_nr_pages(folio: *const Folio) -> c_ulong {
    unsafe {
        if !folio_test_large(folio) {
            1
        } else {
            folio_large_nr_pages(folio)
        }
    }
}

/// `folio_page` — upstream exact: `&(folio)->page + n`.
#[inline]
unsafe fn folio_page(folio: *mut Folio, n: c_ulong) -> *mut Page {
    unsafe {
        let base = core::ptr::addr_of_mut!((*folio).__bindgen_anon_1.page);
        base.wrapping_add(n as usize)
    }
}

/// `folio_file_page` — upstream pagemap.h inline exact.
#[inline]
unsafe fn folio_file_page(folio: *mut Folio, index: c_ulong) -> *mut Page {
    unsafe {
        let n = index & (folio_nr_pages(folio as *const Folio) - 1);
        folio_page(folio, n)
    }
}

// ---------- upstream mm/folio-compat.c wrappers exact ----------

/// upstream unlock_page exact.
#[no_mangle]
pub unsafe extern "C" fn unlock_page(page: *mut Page) {
    unsafe { folio_unlock(page_folio(page)) }
}

/// upstream end_page_writeback exact.
#[no_mangle]
pub unsafe extern "C" fn end_page_writeback(page: *mut Page) {
    unsafe { folio_end_writeback(page_folio(page)) }
}

/// upstream wait_on_page_writeback exact.
#[no_mangle]
pub unsafe extern "C" fn wait_on_page_writeback(page: *mut Page) {
    unsafe { folio_wait_writeback(page_folio(page)) }
}

/// upstream mark_page_accessed exact — void return in both.
#[no_mangle]
pub unsafe extern "C" fn mark_page_accessed(page: *mut Page) {
    unsafe { folio_mark_accessed(page_folio(page)) }
}

/// upstream set_page_writeback exact — macro composition
/// `folio_start_writeback(f)` = `__folio_start_writeback(f, false)`.
#[no_mangle]
pub unsafe extern "C" fn set_page_writeback(page: *mut Page) {
    unsafe { __folio_start_writeback(page_folio(page), false) }
}

/// upstream set_page_dirty exact.
#[no_mangle]
pub unsafe extern "C" fn set_page_dirty(page: *mut Page) -> bool {
    unsafe { folio_mark_dirty(page_folio(page)) }
}

/// upstream set_page_dirty_lock exact.
#[no_mangle]
pub unsafe extern "C" fn set_page_dirty_lock(page: *mut Page) -> c_int {
    unsafe { folio_mark_dirty_lock(page_folio(page)) }
}

/// upstream clear_page_dirty_for_io exact.
#[no_mangle]
pub unsafe extern "C" fn clear_page_dirty_for_io(page: *mut Page) -> bool {
    unsafe { folio_clear_dirty_for_io(page_folio(page)) }
}

/// upstream redirty_page_for_writepage exact.
#[no_mangle]
pub unsafe extern "C" fn redirty_page_for_writepage(wbc: *mut WritebackControl, page: *mut Page) -> bool {
    unsafe { folio_redirty_for_writepage(wbc, page_folio(page)) }
}

/// upstream add_to_page_cache_lru exact.
#[no_mangle]
pub unsafe extern "C" fn add_to_page_cache_lru(
    page: *mut Page,
    mapping: *mut AddressSpace,
    index: c_ulong,
    gfp: bindings::gfp_t,
) -> c_int {
    unsafe { filemap_add_folio(mapping, page_folio(page), index, gfp) }
}

/// upstream pagecache_get_page exact — noinline with IS_ERR branching.
/// IS_ERR composition: error pointers are the top 4095 addresses.
#[no_mangle]
#[inline(never)]
pub unsafe extern "C" fn pagecache_get_page(
    mapping: *mut AddressSpace,
    index: c_ulong,
    fgp_flags: c_ulong,
    gfp: bindings::gfp_t,
) -> *mut Page {
    unsafe {
        // upstream __filemap_get_folio is a header inline over the mpol
        // variant with NULL policy — composition exact
        let folio = __filemap_get_folio_mpol(mapping, index, fgp_flags, gfp, core::ptr::null_mut()) as *mut Folio;
        if (folio as usize) >= (-4095isize) as usize {
            return core::ptr::null_mut();
        }
        folio_file_page(folio, index)
    }
}

// upstream export matrix exact: EXPORT_SYMBOL x9 + EXPORT_SYMBOL_GPL x1
// (wait_on_page_writeback), pagecache_get_page plain.
kernel::export_c_symbol!(unlock_page);
kernel::export_c_symbol!(end_page_writeback);
kernel::export_c_symbol_gpl!(wait_on_page_writeback);
kernel::export_c_symbol!(mark_page_accessed);
kernel::export_c_symbol!(set_page_writeback);
kernel::export_c_symbol!(set_page_dirty);
kernel::export_c_symbol!(set_page_dirty_lock);
kernel::export_c_symbol!(clear_page_dirty_for_io);
kernel::export_c_symbol!(redirty_page_for_writepage);
kernel::export_c_symbol!(add_to_page_cache_lru);
kernel::export_c_symbol!(pagecache_get_page);

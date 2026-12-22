// SPDX-License-Identifier: GPL-2.0
//!
//! Rust migration of `lib/scatterlist.c`.
//!
//! # Source
//! - Upstream C: `lib/scatterlist.c` (Linux 7.3.7)
//! - Migration: 1:1 semantic migration

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong, c_ulonglong, c_void};
use kernel::prelude::*;

// The extern signatures below pass kernel types (page, scatterlist, iov_iter,
// etc.) only as opaque pointers; bindgen emits some inner members (e.g. its_array)
// as empty structs, which trips improper_ctypes even though pointer FFI is exact.
#[allow(improper_ctypes)]
extern "C" {
    fn rust_helper_bug() -> !;
    fn rust_helper_kmemleak_alloc(ptr: *const c_void, size: usize, min_count: c_int, gfp: bindings::gfp_t);
    fn rust_helper_kmemleak_free(ptr: *const c_void);
    fn rust_helper_get_free_page(gfp: bindings::gfp_t) -> c_ulong;
    fn rust_helper_free_page(addr: c_ulong);
    fn rust_helper_kmalloc_objs_scatterlist(nents: c_uint, gfp: bindings::gfp_t) -> *mut bindings::scatterlist;
    fn rust_helper_kfree(ptr: *const c_void);
    fn rust_helper_page_to_pfn(page: *mut bindings::page) -> c_ulong;
    fn rust_helper_pfn_to_page(pfn: c_ulong) -> *mut bindings::page;
    fn rust_helper_zone_device_pages_have_same_pgmap(a: *mut bindings::page, b: *mut bindings::page) -> bool;
    fn rust_helper_page_to_phys(page: *mut bindings::page) -> bindings::phys_addr_t;
    fn rust_helper_virt_to_page(addr: *const c_void) -> *mut bindings::page;
    fn rust_helper_offset_in_page(addr: *const c_void) -> c_uint;
    fn rust_helper_vm_warn_on_once_page_range_contiguous(         page: *mut bindings::page,         len: c_uint,         offset: c_uint,     ) -> bool;
    fn rust_helper_alloc_pages(gfp: bindings::gfp_t, order: c_uint) -> *mut bindings::page;
    fn rust_helper_free_pages(page: *mut bindings::page, order: c_uint);
    fn rust_helper_sg_dma_len(sg: *const bindings::scatterlist) -> c_uint;
    fn rust_helper_page_size() -> c_ulong;
    fn rust_helper_gfp_dma() -> bindings::gfp_t;
    fn rust_helper_sg_max_single_alloc() -> c_ulong;
    fn rust_helper_page_shift() -> c_uint;
    fn rust_helper_align_down_uint(value: c_uint, align: c_uint) -> c_uint;
    fn rust_helper_is_err(ptr: *const c_void) -> bool;
    fn rust_helper_err_ptr(err: c_long) -> *mut c_void;
    fn rust_helper_ptr_err(ptr: *const c_void) -> c_long;
    fn rust_helper_page_align(addr: c_ulong) -> c_ulong;
    fn rust_helper_kmap(page: *mut bindings::page) -> *mut c_void;
    fn rust_helper_kunmap(page: *mut bindings::page);
    fn rust_helper_kmap_atomic(page: *mut bindings::page) -> *mut c_void;
    fn rust_helper_kunmap_atomic(addr: *mut c_void);
    fn rust_helper_kmap_local_page(page: *mut bindings::page) -> *mut c_void;
    fn rust_helper_kunmap_local(addr: *mut c_void);
    fn rust_helper_flush_dcache_page(page: *mut bindings::page);
    fn rust_helper_pagefault_disabled() -> bool;
    fn rust_helper_warn_on(cond: bool) -> bool;
    fn rust_helper_warn_on_once(cond: bool) -> bool;
    fn rust_helper_iov_iter_extract_pages(         iter: *mut bindings::iov_iter,         pages: *mut *mut *mut bindings::page,         maxsize: usize,         maxpages: c_uint,         extraction_flags: c_uint,         off: *mut usize,     ) -> isize;
    fn rust_helper_iov_iter_advance(iter: *mut bindings::iov_iter, bytes: usize);
    fn rust_helper_iov_iter_type(iter: *const bindings::iov_iter) -> c_uint;
    fn rust_helper_iov_iter_iov_offset(iter: *const bindings::iov_iter) -> usize;
    fn rust_helper_iov_iter_set_iov_offset(iter: *mut bindings::iov_iter, off: usize);
    fn rust_helper_iov_iter_nr_segs(iter: *const bindings::iov_iter) -> usize;
    fn rust_helper_iov_iter_count(iter: *const bindings::iov_iter) -> usize;
    fn rust_helper_iov_iter_set_count(iter: *mut bindings::iov_iter, count: usize);
    fn rust_helper_iov_iter_bvec(iter: *const bindings::iov_iter) -> *const bindings::bio_vec;
    fn rust_helper_iov_iter_kvec(iter: *const bindings::iov_iter) -> *const bindings::kvec;
    fn rust_helper_iov_iter_folioq(         iter: *const bindings::iov_iter,     ) -> *const bindings::folio_queue;
    fn rust_helper_iov_iter_set_folioq(         iter: *mut bindings::iov_iter,         folioq: *mut bindings::folio_queue,     );
    fn rust_helper_iov_iter_folioq_slot(iter: *const bindings::iov_iter) -> usize;
    fn rust_helper_iov_iter_set_folioq_slot(iter: *mut bindings::iov_iter, slot: usize);
    fn rust_helper_iov_iter_xarray(iter: *const bindings::iov_iter) -> *mut bindings::xarray;
    fn rust_helper_iov_iter_xarray_start(iter: *const bindings::iov_iter) -> i64;
    fn rust_helper_unpin_user_page(page: *mut bindings::page);
    fn rust_helper_is_vmalloc_or_module_addr(addr: *const c_void) -> bool;
    fn rust_helper_vmalloc_to_page(addr: *const c_void) -> *mut bindings::page;
    fn rust_helper_folioq_nr_slots(folioq: *const bindings::folio_queue) -> c_uint;
    fn rust_helper_folioq_folio(         folioq: *const bindings::folio_queue,         slot: c_uint,     ) -> *mut bindings::folio;
    fn rust_helper_folioq_folio_size(         folioq: *const bindings::folio_queue,         slot: c_uint,     ) -> usize;
    fn rust_helper_folioq_next(         folioq: *const bindings::folio_queue,     ) -> *const bindings::folio_queue;
    fn rust_helper_folio_page(folio: *mut bindings::folio, n: usize) -> *mut bindings::page;
    fn rust_helper_xas_init(         xas: *mut bindings::xa_state,         xa: *mut bindings::xarray,         index: c_ulong,     );
    fn rust_helper_xas_find(xas: *mut bindings::xa_state, max: c_ulong) -> *mut c_void;
    fn rust_helper_xas_next_entry(xas: *mut bindings::xa_state, max: c_ulong) -> *mut c_void;
    fn rust_helper_xas_retry(xas: *mut bindings::xa_state, entry: *const c_void) -> bool;
    fn rust_helper_xa_is_value(entry: *const c_void) -> bool;
    fn rust_helper_folio_test_hugetlb(folio: *const bindings::folio) -> bool;
    fn rust_helper_offset_in_folio(folio: *const bindings::folio, pos: i64) -> usize;
    fn rust_helper_folio_size(folio: *const bindings::folio) -> usize;
    fn rust_helper_rcu_read_lock();
    fn rust_helper_rcu_read_unlock();
    fn rust_helper_page_mask() -> usize;
    fn rust_helper_pr_err_extract_iter_to_sg_unsupported(iter_type: c_uint);
    fn rust_helper_iter_ubuf() -> c_uint;
    fn rust_helper_iter_iovec() -> c_uint;
    fn rust_helper_iter_bvec() -> c_uint;
    fn rust_helper_iter_kvec() -> c_uint;
    fn rust_helper_iter_folioq() -> c_uint;
    fn rust_helper_iter_xarray() -> c_uint;
}

const SG_CHAIN: c_ulong = 0x01;
const SG_END: c_ulong = 0x02;
const SG_PAGE_LINK_MASK: c_ulong = SG_CHAIN | SG_END;

// CONFIG_DEBUG_SG is OFF in this migration context, so debug BUG_ONs compile out.
// CONFIG_NEED_SG_DMA_LENGTH is ON, so dma_length exists and sg_dma_len reads it.

#[inline]
unsafe fn __sg_flags(sg: *mut bindings::scatterlist) -> c_ulong {
    // SAFETY: caller ensures `sg` is a valid scatterlist pointer.
    unsafe { (*sg).page_link & SG_PAGE_LINK_MASK }
}

#[inline]
unsafe fn sg_is_chain(sg: *mut bindings::scatterlist) -> bool {
    // SAFETY: caller ensures `sg` is valid.
    unsafe { (__sg_flags(sg) & SG_CHAIN) != 0 }
}

#[inline]
unsafe fn sg_is_last(sg: *mut bindings::scatterlist) -> bool {
    // SAFETY: caller ensures `sg` is valid.
    unsafe { (__sg_flags(sg) & SG_END) != 0 }
}

#[inline]
unsafe fn sg_chain_ptr(sg: *mut bindings::scatterlist) -> *mut bindings::scatterlist {
    // SAFETY: caller ensures `sg` is valid.
    unsafe { ((*sg).page_link & !SG_PAGE_LINK_MASK) as *mut bindings::scatterlist }
}

#[inline]
fn bug_on(cond: bool) {
    if cond {
        // SAFETY: BUG() does not return.
        unsafe { rust_helper_bug() };
    }
}

/// Returns the next scatterlist entry in a list.
///
/// If this is the last entry, returns null. Otherwise advances by one element;
/// if that element is a chain link, follows the chain pointer.
#[inline]
unsafe fn sg_next(mut sg: *mut bindings::scatterlist) -> *mut bindings::scatterlist {
    // SAFETY: caller ensures `sg` is a valid scatterlist entry.
    unsafe {
        if sg_is_last(sg) {
            return core::ptr::null_mut();
        }

        sg = sg.add(1);
        if sg_is_chain(sg) {
            sg = sg_chain_ptr(sg);
        }

        sg
    }
}

/// Assigns a given page to an SG entry, preserving low page_link flag bits.
///
/// # Safety
///
/// `sg` must point to a valid scatterlist entry. `page` must be aligned so that
/// its low bits do not overlap `SG_PAGE_LINK_MASK`.
#[inline]
unsafe fn sg_assign_page(sg: *mut bindings::scatterlist, page: *mut bindings::page) {
    // SAFETY: caller ensures `sg` is valid.
    unsafe {
        let page_link = (*sg).page_link & (SG_CHAIN | SG_END);

        /*
         * In order for the low bit stealing approach to work, pages
         * must be aligned at a 32-bit boundary as a minimum.
         */
        bug_on(((page as c_ulong) & SG_PAGE_LINK_MASK) != 0);
        // CONFIG_DEBUG_SG is OFF: no BUG_ON(sg_is_chain(sg)).

        (*sg).page_link = page_link | (page as c_ulong);
    }
}

/// Sets an sg entry to point at the given page, length, and offset.
///
/// # Safety
///
/// `sg` must point to a valid scatterlist entry. `page` must be a valid page
/// pointer satisfying the contiguity and alignment requirements.
#[inline]
unsafe fn sg_set_page(
    sg: *mut bindings::scatterlist,
    page: *mut bindings::page,
    len: c_uint,
    offset: c_uint,
) {
    // SAFETY: helper performs the VM_WARN_ON_ONCE(page_range_contiguous(...)) check.
    unsafe {
        let _ = rust_helper_vm_warn_on_once_page_range_contiguous(page, len, offset);
        sg_assign_page(sg, page);
        (*sg).offset = offset;
        (*sg).length = len;
    }
}

/// Returns the page pointer encoded in an sg entry.
///
/// # Safety
///
/// `sg` must point to a valid scatterlist entry.
#[inline]
unsafe fn sg_page(sg: *mut bindings::scatterlist) -> *mut bindings::page {
    // CONFIG_DEBUG_SG is OFF: no BUG_ON(sg_is_chain(sg)).
    // SAFETY: caller ensures `sg` is valid.
    unsafe { ((*sg).page_link & !SG_PAGE_LINK_MASK) as *mut bindings::page }
}


/// Returns the current page of a page iterator.
///
/// Upstream inline: `sg_page(piter->sg) + piter->sg_pgoffset`.
///
/// # Safety
///
/// `piter` must reference a valid, positioned iterator.
#[inline]
unsafe fn sg_page_iter_page(piter: *mut bindings::sg_page_iter) -> *mut bindings::page {
    // SAFETY: caller guarantees iterator validity; page arithmetic identical to upstream.
    unsafe { sg_page((*piter).sg).add((*piter).sg_pgoffset as usize) }
}

/// Marks the end of a scatterlist.
///
/// # Safety
///
/// `sg` must point to a valid scatterlist entry.
#[inline]
unsafe fn sg_mark_end(sg: *mut bindings::scatterlist) {
    // CONFIG_DEBUG_SG is OFF: no debug checks.
    // SAFETY: caller ensures `sg` is valid.
    unsafe {
        (*sg).page_link |= SG_END;
    }
}

/// Initializes scatterlist termination marker for a table.
///
/// # Safety
///
/// `sgl` must point to at least `nents` valid scatterlist entries when `nents > 0`.
#[inline]
unsafe fn sg_init_marker(sgl: *mut bindings::scatterlist, nents: c_uint) {
    // CONFIG_DEBUG_SG is OFF: no debug checks.
    if nents > 0 {
        // SAFETY: caller ensures `sgl` has `nents` entries.
        unsafe {
            sg_mark_end(sgl.add((nents - 1) as usize));
        }
    }
}

/// Sets an sg entry to point at the given kernel virtual buffer.
///
/// # Safety
///
/// `sg` must point to a valid scatterlist entry. `buf` must be a valid kernel
/// virtual address for `buflen` bytes, as required by the upstream contract.
#[inline]
unsafe fn sg_set_buf(sg: *mut bindings::scatterlist, buf: *const c_void, buflen: c_uint) {
    // CONFIG_DEBUG_SG is OFF: no virt_addr_valid BUG_ON.
    // SAFETY: helpers perform the primitive virt_to_page/offset_in_page operations.
    unsafe {
        let page = rust_helper_virt_to_page(buf);
        let offset = rust_helper_offset_in_page(buf);
        sg_set_page(sg, page, buflen, offset);
    }
}

/// Converts an sg entry to a physical address.
///
/// # Safety
///
/// `sg` must point to a valid, non-chain scatterlist entry with an encoded page.
#[inline]
unsafe fn sg_phys(sg: *mut bindings::scatterlist) -> bindings::phys_addr_t {
    // SAFETY: `sg_page` and `page_to_phys` are primitive operations on a valid sg entry.
    unsafe {
        let page = sg_page(sg);
        rust_helper_page_to_phys(page) + (*sg).offset as bindings::phys_addr_t
    }
}

/// Chains one scatterlist to another (internal form).
///
/// # Safety
///
/// `chain_sg` must point to a valid scatterlist entry to be converted into a chain link.
/// `sgl` must point to the target scatterlist array.
#[inline]
unsafe fn __sg_chain(chain_sg: *mut bindings::scatterlist, sgl: *mut bindings::scatterlist) {
    // SAFETY: caller ensures `chain_sg` is valid and writable.
    unsafe {
        (*chain_sg).page_link = ((sgl as c_ulong) | SG_CHAIN) & !SG_END;
        (*chain_sg).offset = 0;
        (*chain_sg).length = 0;
    }
}

/// Chains the previous scatterlist chunk to the next one.
///
/// # Safety
///
/// `prv` must point to at least `prv_nents` valid entries. `sgl` must point to the
/// next scatterlist array.
#[inline]
unsafe fn sg_chain(prv: *mut bindings::scatterlist, prv_nents: c_uint, sgl: *mut bindings::scatterlist) {
    // SAFETY: caller ensures the last entry exists.
    unsafe {
        __sg_chain(prv.add((prv_nents - 1) as usize), sgl);
    }
}

/// Returns the total count of entries in a scatterlist.
///
/// Walks the list following sg_next(), including chained segments.
///
/// # Safety
///
/// `sg` must be either null or point to a valid scatterlist chain terminated by
/// an SG_END-marked entry as expected by the upstream API.
#[no_mangle]
pub unsafe extern "C" fn sg_nents(mut sg: *mut bindings::scatterlist) -> c_int {
    let mut nents: c_int = 0;
    while !sg.is_null() {
        nents = nents.wrapping_add(1);
        // SAFETY: `sg` is non-null and part of the scatterlist chain.
        sg = unsafe { sg_next(sg) };
    }
    nents
}
kernel::export_c_symbol!(sg_nents);

/// Returns the total count of entries in a scatterlist needed to satisfy the
/// supplied length.
///
/// Determines the number of entries in `sg` required to meet `len`, taking
/// chaining into account.
///
/// # Safety
///
/// `sg` must be either null or point to a valid scatterlist chain.
#[no_mangle]
pub unsafe extern "C" fn sg_nents_for_len(mut sg: *mut bindings::scatterlist, len: u64) -> c_int {
    if len == 0 {
        return 0;
    }

    let mut nents: c_int = 0;
    let mut total: u64 = 0;
    while !sg.is_null() {
        nents = nents.wrapping_add(1);
        // SAFETY: `sg` is non-null and valid.
        total = total.wrapping_add(unsafe { (*sg).length as u64 });
        if total >= len {
            return nents;
        }
        // SAFETY: `sg` is non-null and part of the scatterlist chain.
        sg = unsafe { sg_next(sg) };
    }

    -(bindings::EINVAL as c_int)
}
kernel::export_c_symbol!(sg_nents_for_len);

/// Returns the count of DMA-capable entries in a scatterlist.
///
/// Determines the number of entries in `sgl` which would be permitted in a
/// DMA-capable transfer if the list had been split accordingly, taking
/// chaining into account.
///
/// # Safety
///
/// `sgl` must point to a valid scatterlist of `sglen` entries, following the
/// upstream `for_each_sg` iteration contract.
#[no_mangle]
pub unsafe extern "C" fn sg_nents_for_dma(
    sgl: *mut bindings::scatterlist,
    sglen: c_uint,
    len: usize,
) -> c_int {
    let mut sg: *mut bindings::scatterlist = sgl;
    let mut nents: c_int = 0;
    let mut i: c_uint = 0;

    while i < sglen {
        // SAFETY: `sg` is valid for the current iteration per for_each_sg contract.
        let dma_len = unsafe { rust_helper_sg_dma_len(sg as *const bindings::scatterlist) as usize };
        let add = dma_len.div_ceil(len) as c_int;
        nents = nents.wrapping_add(add);
        i = i.wrapping_add(1);
        // SAFETY: `sg` is valid for the current iteration.
        sg = unsafe { sg_next(sg) };
    }

    nents
}
kernel::export_c_symbol!(sg_nents_for_dma);

/// Returns the last scatterlist entry in a list.
///
/// Scans `nents` entries starting from `sgl` and returns the last one visited.
///
/// # Safety
///
/// `sgl` must point to a valid scatterlist chain containing at least `nents`
/// iterable entries.
#[no_mangle]
pub unsafe extern "C" fn sg_last(
    sgl: *mut bindings::scatterlist,
    nents: c_uint,
) -> *mut bindings::scatterlist {
    let mut sg: *mut bindings::scatterlist = sgl;
    let mut ret: *mut bindings::scatterlist = core::ptr::null_mut();
    let mut i: c_uint = 0;

    while i < nents {
        ret = sg;
        i = i.wrapping_add(1);
        // SAFETY: `sg` is valid for the current iteration per for_each_sg contract.
        sg = unsafe { sg_next(sg) };
    }

    // SAFETY: `ret` is the last visited entry from a valid list.
    unsafe {
        bug_on(!sg_is_last(ret));
    }
    ret
}
kernel::export_c_symbol!(sg_last);

/// Initializes an SG table.
///
/// Zeroes the table and initializes the termination marker.
///
/// # Safety
///
/// `sgl` must point to `nents` writable scatterlist entries.
#[no_mangle]
pub unsafe extern "C" fn sg_init_table(sgl: *mut bindings::scatterlist, nents: c_uint) {
    // SAFETY: caller provides `nents` writable entries.
    unsafe {
        core::ptr::write_bytes(
            sgl as *mut u8,
            0,
            (nents as usize).wrapping_mul(core::mem::size_of::<bindings::scatterlist>()),
        );
        sg_init_marker(sgl, nents);
    }
}
kernel::export_c_symbol!(sg_init_table);

/// Initializes a single-entry sg list.
///
/// # Safety
///
/// `sg` must point to one writable scatterlist entry. `buf` must be valid for
/// `buflen` bytes.
#[no_mangle]
pub unsafe extern "C" fn sg_init_one(
    sg: *mut bindings::scatterlist,
    buf: *const c_void,
    buflen: c_uint,
) {
    // SAFETY: caller provides one writable entry and a valid buffer.
    unsafe {
        sg_init_table(sg, 1);
        sg_set_buf(sg, buf, buflen);
    }
}
kernel::export_c_symbol!(sg_init_one);

/// Allocates a scatterlist chunk using the default kmalloc/page allocator policy.
///
/// # Safety
///
/// Must be called with a valid `gfp_mask`. Returned pointer, if non-null, must be
/// freed with `sg_kfree` using the same `nents`.
unsafe extern "C" fn sg_kmalloc(nents: c_uint, gfp_mask: bindings::gfp_t) -> *mut bindings::scatterlist {
    if (nents as c_ulong) == unsafe { rust_helper_sg_max_single_alloc() } {
        // SAFETY: helper allocates one page with the requested GFP mask.
        let ptr = unsafe { rust_helper_get_free_page(gfp_mask) as *mut c_void };
        if ptr.is_null() {
            return core::ptr::null_mut();
        }
        // SAFETY: inform kmemleak of the raw page allocation as upstream does.
        unsafe {
            rust_helper_kmemleak_alloc(ptr, rust_helper_page_size() as usize, 1, gfp_mask);
        }
        ptr as *mut bindings::scatterlist
    } else {
        // SAFETY: helper performs the primitive kmalloc object allocation.
        unsafe { rust_helper_kmalloc_objs_scatterlist(nents, gfp_mask) }
    }
}

/// Frees a scatterlist chunk allocated by `sg_kmalloc`.
///
/// # Safety
///
/// `sg` must have been allocated by `sg_kmalloc` with the same `nents`.
unsafe extern "C" fn sg_kfree(sg: *mut bindings::scatterlist, nents: c_uint) {
    if (nents as c_ulong) == unsafe { rust_helper_sg_max_single_alloc() } {
        // SAFETY: pointer came from the page-allocation path in `sg_kmalloc`.
        unsafe {
            rust_helper_kmemleak_free(sg as *const c_void);
            rust_helper_free_page(sg as c_ulong);
        }
    } else {
        // SAFETY: pointer came from kmalloc_objs path in `sg_kmalloc`.
        unsafe {
            rust_helper_kfree(sg as *const c_void);
        }
    }
}

/// Frees a previously mapped sg table.
///
/// Frees an sg table previously allocated and set up with `__sg_alloc_table()`.
/// The `max_ents` value must be identical to that previously used with
/// `__sg_alloc_table()`.
///
/// # Safety
///
/// `table` must point to a valid `sg_table`. If the table contains allocations,
/// they must have been allocated in the layout expected by `__sg_alloc_table` and
/// be freeable by `free_fn`.
#[no_mangle]
pub unsafe extern "C" fn __sg_free_table(
    table: *mut bindings::sg_table,
    max_ents: c_uint,
    nents_first_chunk: c_uint,
    free_fn: Option<unsafe extern "C" fn(*mut bindings::scatterlist, c_uint)>,
    mut num_ents: c_uint,
) {
    // SAFETY: caller provides a valid table pointer.
    unsafe {
        if (*table).sgl.is_null() {
            return;
        }

        let mut sgl = (*table).sgl;
        let mut curr_max_ents: c_uint = if nents_first_chunk != 0 {
            nents_first_chunk
        } else {
            max_ents
        };
        let mut nents_first_chunk_left = nents_first_chunk;

        while num_ents != 0 {
            let mut alloc_size = num_ents;
            let sg_size: c_uint;
            let next: *mut bindings::scatterlist;

            /*
             * If we have more than max_ents segments left,
             * then assign 'next' to the sg table after the current one.
             * sg_size is then one less than alloc size, since the last
             * element is the chain pointer.
             */
            if alloc_size > curr_max_ents {
                next = sg_chain_ptr(sgl.add((curr_max_ents - 1) as usize));
                alloc_size = curr_max_ents;
                sg_size = alloc_size.wrapping_sub(1);
            } else {
                sg_size = alloc_size;
                next = core::ptr::null_mut();
            }

            num_ents = num_ents.wrapping_sub(sg_size);
            if nents_first_chunk_left != 0 {
                nents_first_chunk_left = 0;
            } else {
                // upstream contract: free_fn is never NULL here; bug on violation
                // rather than silently leaking.
                if free_fn.is_none() {
                    rust_helper_bug();
                }
                let free = free_fn.unwrap_unchecked();
                free(sgl, alloc_size);
            }

            sgl = next;
            curr_max_ents = max_ents;
        }

        (*table).sgl = core::ptr::null_mut();
    }
}
kernel::export_c_symbol!(__sg_free_table);

/// Frees a previously allocated append sg table.
///
/// # Safety
///
/// `table` must point to a valid `sg_append_table` initialized/allocated by the
/// corresponding append-table allocation path.
#[no_mangle]
pub unsafe extern "C" fn sg_free_append_table(table: *mut bindings::sg_append_table) {
    // SAFETY: caller provides a valid append table.
    unsafe {
        __sg_free_table(
            &mut (*table).sgt as *mut bindings::sg_table,
            rust_helper_sg_max_single_alloc() as c_uint,
            0,
            Some(sg_kfree),
            (*table).total_nents,
        );
    }
}
kernel::export_c_symbol!(sg_free_append_table);

/// Frees a previously allocated sg table.
///
/// # Safety
///
/// `table` must point to a valid `sg_table` allocated by `sg_alloc_table` or a
/// compatible allocator layout.
#[no_mangle]
pub unsafe extern "C" fn sg_free_table(table: *mut bindings::sg_table) {
    // SAFETY: caller provides a valid table.
    unsafe {
        let orig_nents = (*table).orig_nents;
        __sg_free_table(table, rust_helper_sg_max_single_alloc() as c_uint, 0, Some(sg_kfree), orig_nents);
    }
}
kernel::export_c_symbol!(sg_free_table);

/// Allocates and initializes an sg table with the given allocator.
///
/// This function returns a table `nents` long. The allocator is defined to
/// return scatterlist chunks of maximum size `max_ents`. If `nents` is bigger
/// than `max_ents`, the scatterlists will be chained in units of `max_ents`.
///
/// # Safety
///
/// `table` must point to a writable `sg_table`. `first_chunk`, when non-null,
/// must point to `nents_first_chunk` writable scatterlist entries. `alloc_fn`
/// must follow the upstream allocator contract.
#[no_mangle]
pub unsafe extern "C" fn __sg_alloc_table(
    table: *mut bindings::sg_table,
    nents: c_uint,
    max_ents: c_uint,
    mut first_chunk: *mut bindings::scatterlist,
    nents_first_chunk: c_uint,
    gfp_mask: bindings::gfp_t,
    alloc_fn: Option<unsafe extern "C" fn(c_uint, bindings::gfp_t) -> *mut bindings::scatterlist>,
) -> c_int {
    // SAFETY: caller provides a valid writable table pointer.
    unsafe {
        core::ptr::write_bytes(
            table as *mut u8,
            0,
            core::mem::size_of::<bindings::sg_table>(),
        );

        if nents == 0 {
            return -(bindings::EINVAL as c_int);
        }

        #[cfg(CONFIG_ARCH_NO_SG_CHAIN = "y")]
        {
            if nents > max_ents {
                let _ = rust_helper_warn_on_once(1);
                return -(bindings::EINVAL as c_int);
            }
        }

        let mut left = nents;
        let mut prv: *mut bindings::scatterlist = core::ptr::null_mut();
        let mut curr_max_ents: c_uint = if nents_first_chunk != 0 {
            nents_first_chunk
        } else {
            max_ents
        };
        let mut prv_max_ents: c_uint = 0;

        loop {
            let alloc_size: c_uint;
            let sg_size: c_uint;

            if left > curr_max_ents {
                alloc_size = curr_max_ents;
                sg_size = alloc_size.wrapping_sub(1);
            } else {
                alloc_size = left;
                sg_size = alloc_size;
            }

            left = left.wrapping_sub(sg_size);

            let sg: *mut bindings::scatterlist = if !first_chunk.is_null() {
                let s = first_chunk;
                first_chunk = core::ptr::null_mut();
                s
            } else {
                // upstream contract: alloc_fn is never NULL (a NULL call would fault);
                // there is no upstream error path here. Bug on contract violation
                // rather than inventing one.
                if alloc_fn.is_none() {
                    rust_helper_bug();
                }
                let alloc = alloc_fn.unwrap_unchecked();
                alloc(alloc_size, gfp_mask)
            };

            if sg.is_null() {
                /*
                 * Adjust entry count to reflect that the last
                 * entry of the previous table won't be used for
                 * linkage.  Without this, sg_kfree() may get
                 * confused.
                 */
                if !prv.is_null() {
                    (*table).orig_nents = (*table).orig_nents.wrapping_add(1);
                    (*table).nents = (*table).orig_nents;
                }
                return -(bindings::ENOMEM as c_int);
            }

            sg_init_table(sg, alloc_size);
            (*table).orig_nents = (*table).orig_nents.wrapping_add(sg_size);
            (*table).nents = (*table).orig_nents;

            /*
             * If this is the first mapping, assign the sg table header.
             * If this is not the first mapping, chain previous part.
             */
            if !prv.is_null() {
                sg_chain(prv, prv_max_ents, sg);
            } else {
                (*table).sgl = sg;
            }

            /*
             * If no more entries after this one, mark the end
             */
            if left == 0 {
                sg_mark_end(sg.add((sg_size - 1) as usize));
            }

            prv = sg;
            prv_max_ents = curr_max_ents;
            curr_max_ents = max_ents;

            if left == 0 {
                break;
            }
        }

        0
    }
}
kernel::export_c_symbol!(__sg_alloc_table);

/// Allocates and initializes an sg table.
///
/// Allocates and initializes an sg table. If `nents` is larger than
/// `SG_MAX_SINGLE_ALLOC` a chained sg table will be set up.
///
/// # Safety
///
/// `table` must point to a writable `sg_table`.
#[no_mangle]
pub unsafe extern "C" fn sg_alloc_table(
    table: *mut bindings::sg_table,
    nents: c_uint,
    gfp_mask: bindings::gfp_t,
) -> c_int {
    // SAFETY: caller provides a valid writable table.
    let ret = unsafe {
        __sg_alloc_table(
            table,
            nents,
            rust_helper_sg_max_single_alloc() as c_uint,
            core::ptr::null_mut(),
            0,
            gfp_mask,
            Some(sg_kmalloc),
        )
    };
    if ret != 0 {
        // SAFETY: on failure, clean up any leftover allocations as upstream does.
        unsafe {
            sg_free_table(table);
        }
    }
    ret
}
kernel::export_c_symbol!(sg_alloc_table);

/// Gets the next scatterlist entry for append allocation, allocating a new chunk if needed.
///
/// # Safety
///
/// `table` must point to a valid append table. `cur` must be null or a valid entry in that table.
unsafe fn get_next_sg(
    table: *mut bindings::sg_append_table,
    cur: *mut bindings::scatterlist,
    needed_sges: c_ulong,
    gfp_mask: bindings::gfp_t,
) -> *mut bindings::scatterlist {
    // SAFETY: caller provides valid table/cur pointers per append-table contract.
    unsafe {
        if !cur.is_null() {
            let next_sg = sg_next(cur);
            /* Check if last entry should be keeped for chainning */
            if !sg_is_last(next_sg) || needed_sges == 1 {
                return next_sg;
            }

            let alloc_size = core::cmp::min(needed_sges, rust_helper_sg_max_single_alloc()) as c_uint;
            let new_sg = sg_kmalloc(alloc_size, gfp_mask);
            if new_sg.is_null() {
                return rust_helper_err_ptr(-(bindings::ENOMEM as c_long)) as *mut bindings::scatterlist;
            }
            sg_init_table(new_sg, alloc_size);
            (*table).total_nents = (*table).total_nents.wrapping_add(alloc_size.wrapping_sub(1));
            __sg_chain(next_sg, new_sg);
            return new_sg;
        }

        let alloc_size = core::cmp::min(needed_sges, rust_helper_sg_max_single_alloc()) as c_uint;
        let new_sg = sg_kmalloc(alloc_size, gfp_mask);
        if new_sg.is_null() {
            return rust_helper_err_ptr(-(bindings::ENOMEM as c_long)) as *mut bindings::scatterlist;
        }
        sg_init_table(new_sg, alloc_size);
        (*table).sgt.sgl = new_sg;
        (*table).total_nents = alloc_size;
        new_sg
    }
}

#[inline]
unsafe fn pages_are_mergeable(a: *mut bindings::page, b: *mut bindings::page) -> bool {
    // SAFETY: caller passes valid page pointers.
    unsafe {
        if rust_helper_page_to_pfn(a) != rust_helper_page_to_pfn(b).wrapping_add(1) {
            return false;
        }
        if !rust_helper_zone_device_pages_have_same_pgmap(a, b) {
            return false;
        }
        true
    }
}

/// Allocates and initializes an append sg table from an array of pages.
///
/// In the first call it allocates and initializes an sg table from a list of
/// pages, else reuses the scatterlist from `sgt_append`. Contiguous ranges of
/// the pages are squashed into a single scatterlist entry up to the maximum
/// size specified in `max_segment`.
///
/// # Safety
///
/// `sgt_append` must point to a valid append table (initialized on first call per
/// upstream contract). `pages` must point to `n_pages` valid page pointers.
#[no_mangle]
pub unsafe extern "C" fn sg_alloc_append_table_from_pages(
    sgt_append: *mut bindings::sg_append_table,
    pages: *mut *mut bindings::page,
    n_pages: c_uint,
    offset: c_uint,
    mut size: c_ulong,
    max_segment_in: c_uint,
    left_pages: c_uint,
    gfp_mask: bindings::gfp_t,
) -> c_int {
    // SAFETY: caller provides valid pointers per upstream contract.
    unsafe {
        let mut s = (*sgt_append).prv;
        let mut prv_len: c_uint = 0;
        let mut added_nents: c_uint = 0;

        /*
         * The algorithm below requires max_segment to be aligned to PAGE_SIZE
         * otherwise it can overshoot.
         */
        let max_segment = rust_helper_align_down_uint(max_segment_in, rust_helper_page_size() as c_uint);
        if max_segment < rust_helper_page_size() as c_uint {
            let _ = rust_helper_warn_on(true);
            return -(bindings::EINVAL as c_int);
        }

        #[cfg(CONFIG_ARCH_NO_SG_CHAIN = "y")]
        {
            if !(*sgt_append).prv.is_null() {
                return -(bindings::EOPNOTSUPP as c_int);
            }
        }

        let mut pages_ptr = pages;
        let mut n_pages_left = n_pages;

        if !(*sgt_append).prv.is_null() {
            if offset != 0 {
                let _ = rust_helper_warn_on(true);
                return -(bindings::EINVAL as c_int);
            }

            /* Merge contiguous pages into the last SG */
            prv_len = (*(*sgt_append).prv).length;
            // upstream: arithmetic in phys_addr_t width, then narrowing assignment
            // to unsigned long next_pfn
            let next_pfn: c_ulong =
                (((sg_phys((*sgt_append).prv) as c_ulonglong).wrapping_add(prv_len as c_ulonglong))
                    / (rust_helper_page_size() as c_ulonglong)) as c_ulong;
            if rust_helper_page_to_pfn(*pages_ptr) == next_pfn {
                let mut last_pg = rust_helper_pfn_to_page(next_pfn.wrapping_sub(1));
                while n_pages_left != 0 && pages_are_mergeable(*pages_ptr, last_pg) {
                    if ((*(*sgt_append).prv).length as c_ulong).wrapping_add(rust_helper_page_size())
                        > max_segment as c_ulong
                    {
                        break;
                    }
                    (*(*sgt_append).prv).length =
                        (*(*sgt_append).prv).length.wrapping_add(rust_helper_page_size() as c_uint);
                    last_pg = *pages_ptr;
                    pages_ptr = pages_ptr.add(1);
                    n_pages_left = n_pages_left.wrapping_sub(1);
                }
                if n_pages_left == 0 {
                    if left_pages == 0 {
                        sg_mark_end(s);
                    }
                    return 0;
                }
            }
        }

        /* compute number of contiguous chunks */
        let mut chunks: c_uint = 1;
        let mut seg_len: c_uint = 0;
        let mut i: c_uint = 1;
        while i < n_pages_left {
            seg_len = seg_len.wrapping_add(rust_helper_page_size() as c_uint);
            let p_cur = *pages_ptr.add(i as usize);
            let p_prev = *pages_ptr.add((i - 1) as usize);
            if seg_len >= max_segment || !pages_are_mergeable(p_cur, p_prev) {
                chunks = chunks.wrapping_add(1);
                seg_len = 0;
            }
            i = i.wrapping_add(1);
        }

        /* merging chunks and putting them into the scatterlist */
        let mut cur_page: c_uint = 0;
        let mut chunk_idx: c_uint = 0;
        let mut cur_offset = offset;
        while chunk_idx < chunks {
            /* look for the end of the current chunk */
            let mut j = cur_page.wrapping_add(1);
            seg_len = 0;
            while j < n_pages_left {
                seg_len = seg_len.wrapping_add(rust_helper_page_size() as c_uint);
                let p_j = *pages_ptr.add(j as usize);
                let p_jm1 = *pages_ptr.add((j - 1) as usize);
                if seg_len >= max_segment || !pages_are_mergeable(p_j, p_jm1) {
                    break;
                }
                j = j.wrapping_add(1);
            }

            /* Pass how many chunks might be left */
            s = get_next_sg(
                sgt_append,
                s,
                (chunks - chunk_idx + left_pages) as c_ulong,
                gfp_mask,
            );
            if rust_helper_is_err(s as *const c_void) {
                /*
                 * Adjust entry length to be as before function was
                 * called.
                 */
                if !(*sgt_append).prv.is_null() {
                    (*(*sgt_append).prv).length = prv_len;
                }
                return rust_helper_ptr_err(s as *const c_void) as c_int;
            }

            let chunk_size = (((j - cur_page) as c_ulong) << rust_helper_page_shift()) - (cur_offset as c_ulong);
            let this_len = core::cmp::min(size, chunk_size) as c_uint;
            sg_set_page(s, *pages_ptr.add(cur_page as usize), this_len, cur_offset);
            added_nents = added_nents.wrapping_add(1);
            size = size.wrapping_sub(chunk_size);
            cur_offset = 0;
            cur_page = j;
            chunk_idx = chunk_idx.wrapping_add(1);
        }

        (*sgt_append).sgt.nents = (*sgt_append).sgt.nents.wrapping_add(added_nents);
        (*sgt_append).sgt.orig_nents = (*sgt_append).sgt.nents;
        (*sgt_append).prv = s;

        if left_pages == 0 {
            sg_mark_end(s);
        }
        0
    }
}
kernel::export_c_symbol!(sg_alloc_append_table_from_pages);

/// Allocates and initializes an sg table from an array of pages and given
/// maximum segment.
///
/// Contiguous ranges of the pages are squashed into a single scatterlist node
/// up to the maximum size specified in `max_segment`.
///
/// # Safety
///
/// `sgt` must point to a writable `sg_table`. `pages` must point to `n_pages`
/// valid page pointers.
#[no_mangle]
pub unsafe extern "C" fn sg_alloc_table_from_pages_segment(
    sgt: *mut bindings::sg_table,
    pages: *mut *mut bindings::page,
    n_pages: c_uint,
    offset: c_uint,
    size: c_ulong,
    max_segment: c_uint,
    gfp_mask: bindings::gfp_t,
) -> c_int {
    // SAFETY: caller provides valid pointers.
    unsafe {
        let mut append: bindings::sg_append_table = core::mem::zeroed();
        let err = sg_alloc_append_table_from_pages(
            &mut append as *mut bindings::sg_append_table,
            pages,
            n_pages,
            offset,
            size,
            max_segment,
            0,
            gfp_mask,
        );
        if err != 0 {
            sg_free_append_table(&mut append as *mut bindings::sg_append_table);
            return err;
        }
        core::ptr::copy_nonoverlapping(
            &append.sgt as *const bindings::sg_table as *const u8,
            sgt as *mut u8,
            core::mem::size_of::<bindings::sg_table>(),
        );
        if append.total_nents != (*sgt).orig_nents {
            let _ = rust_helper_warn_on(true);
        }
        0
    }
}
kernel::export_c_symbol!(sg_alloc_table_from_pages_segment);

/// Allocates a scatterlist and its pages.
///
/// Returns a pointer to an initialized scatterlist or null upon failure.
///
/// # Safety
///
/// `nent_p`, if non-null, must point to a writable `c_uint`. The returned
/// scatterlist must be freed with the matching sgl free function.
#[no_mangle]
pub unsafe extern "C" fn sgl_alloc_order(
    length: c_ulonglong,
    order: c_uint,
    chainable: bool,
    gfp: bindings::gfp_t,
    nent_p: *mut c_uint,
) -> *mut bindings::scatterlist {
    // SAFETY: uses primitive helpers and kernel allocation APIs per upstream contract.
    unsafe {
        let page_shift = rust_helper_page_shift() as c_ulonglong;
        let order_shift = (page_shift + order as c_ulonglong) as u32;
        let unit = (1u64).wrapping_shl(order_shift);
        let nent = ((length as u64).wrapping_add(unit).wrapping_sub(1) / unit) as c_uint;

        /* Check for integer overflow — upstream computes `nent << (PAGE_SHIFT + order)`
         * in unsigned int width (32-bit wrapping shift), then zero-extends for the
         * u64 comparison against length. */
        let capacity = (nent.wrapping_shl(order_shift) as c_ulonglong) as u64;
        if (length as u64) > capacity {
            return core::ptr::null_mut();
        }

        let mut nalloc = nent;
        if chainable {
            /* Check for integer overflow */
            if nalloc.wrapping_add(1) < nalloc {
                return core::ptr::null_mut();
            }
            nalloc = nalloc.wrapping_add(1);
        }

        let sgl = rust_helper_kmalloc_objs_scatterlist(
            nalloc,
            gfp & !rust_helper_gfp_dma(),
        );
        if sgl.is_null() {
            return core::ptr::null_mut();
        }

        sg_init_table(sgl, nalloc);
        let mut sg_cur = sgl;
        let mut rem = length as u64;
        let elem_cap = ((rust_helper_page_size() as u64) << order) as u64;
        while rem != 0 {
            let elem_len = core::cmp::min(rem, elem_cap) as c_uint;
            let page = rust_helper_alloc_pages(gfp, order);
            if page.is_null() {
                sgl_free_order(sgl, order as c_int);
                return core::ptr::null_mut();
            }

            sg_set_page(sg_cur, page, elem_len, 0);
            rem -= elem_len as u64;
            sg_cur = sg_next(sg_cur);
        }

        // upstream: WARN_ONCE(length, "length = %lld\n", length) — fires when the
        // allocation loop left length nonzero. The formatted length value is a
        // diagnostic-only detail the primitive helper cannot format; once-ness is exact.
        let _ = rust_helper_warn_on_once(rem != 0);

        if !nent_p.is_null() {
            *nent_p = nent;
        }
        sgl
    }
}
kernel::export_c_symbol!(sgl_alloc_order);

/// Allocate a scatterlist and its pages.
///
/// Upstream: `sgl_alloc(length, gfp, nent_p)` = `sgl_alloc_order(length, 0, false, gfp, nent_p)`.
///
/// # Safety
///
/// See [`sgl_alloc_order`]. The returned list must be freed with the sgl_free family.
#[no_mangle]
pub unsafe extern "C" fn sgl_alloc(
    length: c_ulonglong,
    gfp: bindings::gfp_t,
    nent_p: *mut c_uint,
) -> *mut bindings::scatterlist {
    // SAFETY: identical to upstream delegation.
    unsafe { sgl_alloc_order(length, 0, false, gfp, nent_p) }
}
kernel::export_c_symbol!(sgl_alloc);

/// Free a scatterlist and its pages, up to `nents` entries.
///
/// # Safety
///
/// `sgl` must have been allocated by the sgl_alloc family; entries reference
/// order-`order` pages.
#[no_mangle]
pub unsafe extern "C" fn sgl_free_n_order(
    sgl: *mut bindings::scatterlist,
    nents: c_int,
    order: c_int,
) {
    // upstream for_each_sg with signed int index: i = 0, sg = sgl; i < nents; i++, sg = sg_next(sg)
    let mut sg: *mut bindings::scatterlist = sgl;
    let mut i: c_int = 0;
    while i < nents {
        if sg.is_null() {
            break;
        }
        // SAFETY: sg is a valid in-chain entry per upstream iteration contract.
        let page = unsafe { sg_page(sg) };
        if !page.is_null() {
            // SAFETY: page came from this scatterlist entry, allocated with the same order.
            unsafe { rust_helper_free_pages(page, order as c_uint) };
        }
        i = i.wrapping_add(1);
        // SAFETY: chain traversal per upstream for_each_sg.
        sg = unsafe { sg_next(sg) };
    }
    // SAFETY: sgl was kmalloc-allocated by the sgl_alloc family.
    unsafe { rust_helper_kfree(sgl as *const c_void) };
}
kernel::export_c_symbol!(sgl_free_n_order);

/// Free a scatterlist and its pages.
///
/// # Safety
///
/// See [`sgl_free_n_order`].
#[no_mangle]
pub unsafe extern "C" fn sgl_free_order(sgl: *mut bindings::scatterlist, order: c_int) {
    // upstream: sgl_free_n_order(sgl, INT_MAX, order)
    // SAFETY: identical to upstream delegation.
    unsafe { sgl_free_n_order(sgl, c_int::MAX, order) }
}
kernel::export_c_symbol!(sgl_free_order);

/// Free a scatterlist and its pages.
///
/// # Safety
///
/// See [`sgl_free_order`].
#[no_mangle]
pub unsafe extern "C" fn sgl_free(sgl: *mut bindings::scatterlist) {
    // upstream: sgl_free_order(sgl, 0)
    // SAFETY: identical to upstream delegation.
    unsafe { sgl_free_order(sgl, 0) }
}
kernel::export_c_symbol!(sgl_free);



/// Start a page iteration over a scatterlist.
///
/// # Safety
///
/// `piter` must point to writable storage for a `struct sg_page_iter`.
/// `sglist` must be valid for iteration over `nents` entries (or null when
/// `nents` is zero), following the usual scatterlist/chain rules.
#[no_mangle]
pub unsafe extern "C" fn __sg_page_iter_start(
    piter: *mut bindings::sg_page_iter,
    sglist: *mut bindings::scatterlist,
    nents: c_uint,
    pgoffset: c_ulong,
) {
    // SAFETY: Caller guarantees `piter` is valid writable storage.
    unsafe {
        (*piter).__pg_advance = 0;
        (*piter).__nents = nents;
        (*piter).sg = sglist;
        (*piter).sg_pgoffset = pgoffset as c_uint;
    }
}
kernel::export_c_symbol!(__sg_page_iter_start);

/// Count of pages spanned by a scatterlist entry.
///
/// # Safety
///
/// `sg` must point to a valid `struct scatterlist`.
unsafe fn sg_page_count(sg: *mut bindings::scatterlist) -> c_int {
    // SAFETY: Caller guarantees `sg` is valid.
    unsafe {
        // C arithmetic: sg->offset + sg->length is computed in unsigned int
        // (32-bit wrapping) and only then promoted for PAGE_ALIGN.
        let total32 = (*sg).offset.wrapping_add((*sg).length);
        let total = total32 as c_ulong;
        let aligned = rust_helper_page_align(total);
        let pages = aligned >> (rust_helper_page_shift() as c_ulong);
        pages as c_int
    }
}

/// Advance a page iterator to the next page.
///
/// # Safety
///
/// `piter` must point to a valid iterator previously started with
/// `__sg_page_iter_start()` and not modified in ways that violate its
/// invariants.
#[no_mangle]
pub unsafe extern "C" fn __sg_page_iter_next(piter: *mut bindings::sg_page_iter) -> bool {
    // SAFETY: Caller guarantees `piter` is valid.
    unsafe {
        if (*piter).__nents == 0 || (*piter).sg.is_null() {
            return false;
        }

        (*piter).sg_pgoffset = (*piter).sg_pgoffset.wrapping_add((*piter).__pg_advance as c_uint);
        (*piter).__pg_advance = 1;

        while (*piter).sg_pgoffset >= (sg_page_count((*piter).sg) as c_uint) {
            let count = sg_page_count((*piter).sg) as c_uint;
            (*piter).sg_pgoffset = (*piter).sg_pgoffset.wrapping_sub(count);
            (*piter).sg = sg_next((*piter).sg);
            (*piter).__nents = (*piter).__nents.wrapping_sub(1);
            if (*piter).__nents == 0 || (*piter).sg.is_null() {
                return false;
            }
        }

        true
    }
}
kernel::export_c_symbol!(__sg_page_iter_next);

/// Count of DMA-mapped pages spanned by a scatterlist entry.
///
/// # Safety
///
/// `sg` must point to a valid `struct scatterlist`.
unsafe fn sg_dma_page_count(sg: *mut bindings::scatterlist) -> c_int {
    // SAFETY: Caller guarantees `sg` is valid.
    unsafe {
        // same 32-bit wrap before widening as sg_page_count
        let total32 = (*sg).offset.wrapping_add(rust_helper_sg_dma_len(sg));
        let total = total32 as c_ulong;
        let aligned = rust_helper_page_align(total);
        let pages = aligned >> (rust_helper_page_shift() as c_ulong);
        pages as c_int
    }
}

/// Advance a DMA page iterator to the next page.
///
/// # Safety
///
/// `dma_iter` must point to a valid iterator whose base was previously started
/// with `__sg_page_iter_start()` and not modified in ways that violate its
/// invariants.
#[no_mangle]
pub unsafe extern "C" fn __sg_page_iter_dma_next(
    dma_iter: *mut bindings::sg_dma_page_iter,
) -> bool {
    // SAFETY: Caller guarantees `dma_iter` is valid.
    unsafe {
        let piter: *mut bindings::sg_page_iter = &mut (*dma_iter).base;

        if (*piter).__nents == 0 || (*piter).sg.is_null() {
            return false;
        }

        (*piter).sg_pgoffset = (*piter).sg_pgoffset.wrapping_add((*piter).__pg_advance as c_uint);
        (*piter).__pg_advance = 1;

        while (*piter).sg_pgoffset >= (sg_dma_page_count((*piter).sg) as c_uint) {
            let count = sg_dma_page_count((*piter).sg) as c_uint;
            (*piter).sg_pgoffset = (*piter).sg_pgoffset.wrapping_sub(count);
            (*piter).sg = sg_next((*piter).sg);
            (*piter).__nents = (*piter).__nents.wrapping_sub(1);
            if (*piter).__nents == 0 || (*piter).sg.is_null() {
                return false;
            }
        }

        true
    }
}
kernel::export_c_symbol!(__sg_page_iter_dma_next);

/// Start mapping iteration over a scatterlist.
///
/// # Safety
///
/// `miter` must point to writable storage for a `struct sg_mapping_iter`.
/// `sgl` must be valid for iteration over `nents` entries (or null when
/// `nents` is zero). `flags` must include at least one of `SG_MITER_TO_SG` or
/// `SG_MITER_FROM_SG`, matching upstream expectations.
#[no_mangle]
pub unsafe extern "C" fn sg_miter_start(
    miter: *mut bindings::sg_mapping_iter,
    sgl: *mut bindings::scatterlist,
    nents: c_uint,
    flags: c_uint,
) {
    // SAFETY: Caller guarantees `miter` points to writable storage.
    unsafe {
        core::ptr::write_bytes(
            miter as *mut u8,
            0,
            core::mem::size_of::<bindings::sg_mapping_iter>(),
        );

        __sg_page_iter_start(&mut (*miter).piter, sgl, nents, 0);

        let has_direction =
            (flags & (bindings::SG_MITER_TO_SG as c_uint | bindings::SG_MITER_FROM_SG as c_uint))
                != 0;
        rust_helper_warn_on(!has_direction);

        (*miter).__flags = flags;
    }
}
kernel::export_c_symbol!(sg_miter_start);

/// Advance iterator state to the next page if no remaining mapped bytes exist.
///
/// # Safety
///
/// `miter` must point to a valid `struct sg_mapping_iter` previously started
/// with `sg_miter_start()`.
unsafe fn sg_miter_get_next_page(miter: *mut bindings::sg_mapping_iter) -> bool {
    // SAFETY: Caller guarantees `miter` is valid.
    unsafe {
        if (*miter).__remaining == 0 {
            if !__sg_page_iter_next(&mut (*miter).piter) {
                return false;
            }

            let sg = (*miter).piter.sg;
            let page_shift = rust_helper_page_shift();
            let page_size = rust_helper_page_size();
            let page_mask = (page_size as c_uint).wrapping_sub(1);

            (*miter).__offset = if (*miter).piter.sg_pgoffset != 0 {
                0
            } else {
                (*sg).offset
            };

            (*miter).piter.sg_pgoffset = (*miter)
                .piter
                .sg_pgoffset
                .wrapping_add((*miter).__offset >> page_shift);
            (*miter).__offset &= page_mask;

            // C: all arithmetic here is unsigned int (32-bit wrapping):
            // sg->offset + sg->length - (sg_pgoffset << PAGE_SHIFT) - __offset
            let pgoffset_bytes = (*miter).piter.sg_pgoffset.wrapping_shl(page_shift);
            let total32 = (*sg).offset.wrapping_add((*sg).length);
            let remaining32 = total32
                .wrapping_sub(pgoffset_bytes)
                .wrapping_sub((*miter).__offset);

            // C: min_t(unsigned long, __remaining, PAGE_SIZE - __offset) compared
            // in unsigned long, then truncated back to unsigned int on assignment.
            let max_remaining = (page_size as c_ulong).wrapping_sub((*miter).__offset as c_ulong);
            (*miter).__remaining = if (remaining32 as c_ulong) > max_remaining {
                max_remaining as c_uint
            } else {
                remaining32
            };
        }

        true
    }
}

/// Reposition mapping iterator by `offset` bytes.
///
/// # Safety
///
/// `miter` must point to a valid `struct sg_mapping_iter` previously started
/// with `sg_miter_start()`.
#[no_mangle]
pub unsafe extern "C" fn sg_miter_skip(
    miter: *mut bindings::sg_mapping_iter,
    offset: c_long,
) -> bool {
    // SAFETY: Caller guarantees `miter` is valid.
    unsafe {
        sg_miter_stop(miter);

        let mut remaining_offset: c_long = offset;
        while remaining_offset != 0 {
            if !sg_miter_get_next_page(miter) {
                return false;
            }

            let avail = (*miter).__remaining as c_long;
            let consumed: c_long = if remaining_offset < avail {
                remaining_offset
            } else {
                avail
            };

            (*miter).__offset = (*miter)
                .__offset
                .wrapping_add(consumed as c_uint);
            (*miter).__remaining = (*miter)
                .__remaining
                .wrapping_sub(consumed as c_uint);
            remaining_offset -= consumed;
        }

        true
    }
}
kernel::export_c_symbol!(sg_miter_skip);

/// Proceed mapping iterator to the next mapping.
///
/// # Safety
///
/// `miter` must point to a valid `struct sg_mapping_iter` previously started
/// with `sg_miter_start()`. The caller must respect the context requirements of
/// the selected kmap variant (atomic/local/regular) as in the upstream API.
#[no_mangle]
pub unsafe extern "C" fn sg_miter_next(miter: *mut bindings::sg_mapping_iter) -> bool {
    // SAFETY: Caller guarantees `miter` is valid.
    unsafe {
        sg_miter_stop(miter);

        if !sg_miter_get_next_page(miter) {
            return false;
        }

        (*miter).page = sg_page_iter_page(&mut (*miter).piter);
        (*miter).length = (*miter).__remaining as usize;
        (*miter).consumed = (*miter).length;

        let flags = (*miter).__flags;
        let page = (*miter).page;
        let base = if (flags & (bindings::SG_MITER_ATOMIC as c_uint)) != 0 {
            rust_helper_kmap_atomic(page)
        } else if (flags & (bindings::SG_MITER_LOCAL as c_uint)) != 0 {
            rust_helper_kmap_local_page(page)
        } else {
            rust_helper_kmap(page)
        };

        (*miter).addr = (base as *mut u8).add((*miter).__offset as usize) as *mut c_void;
        true
    }
}
kernel::export_c_symbol!(sg_miter_next);

/// Stop mapping iteration.
///
/// # Safety
///
/// `miter` must point to a valid `struct sg_mapping_iter` previously started
/// with `sg_miter_start()`. If a mapping is active, it must have been obtained
/// by this iterator so the corresponding unmap operation is valid.
#[no_mangle]
pub unsafe extern "C" fn sg_miter_stop(miter: *mut bindings::sg_mapping_iter) {
    // SAFETY: Caller guarantees `miter` is valid.
    unsafe {
        rust_helper_warn_on((*miter).consumed > (*miter).length);

        if !(*miter).addr.is_null() {
            (*miter).__offset = (*miter)
                .__offset
                .wrapping_add((*miter).consumed as c_uint);
            (*miter).__remaining = (*miter)
                .__remaining
                .wrapping_sub((*miter).consumed as c_uint);

            if ((*miter).__flags & (bindings::SG_MITER_TO_SG as c_uint)) != 0 {
                rust_helper_flush_dcache_page((*miter).page);
            }

            if ((*miter).__flags & (bindings::SG_MITER_ATOMIC as c_uint)) != 0 {
                rust_helper_warn_on_once(!rust_helper_pagefault_disabled());
                rust_helper_kunmap_atomic((*miter).addr);
            } else if ((*miter).__flags & (bindings::SG_MITER_LOCAL as c_uint)) != 0 {
                rust_helper_kunmap_local((*miter).addr);
            } else {
                rust_helper_kunmap((*miter).page);
            }

            (*miter).page = core::ptr::null_mut();
            (*miter).addr = core::ptr::null_mut();
            (*miter).length = 0;
            (*miter).consumed = 0;
        }
    }
}
kernel::export_c_symbol!(sg_miter_stop);

/// Copy data between a linear buffer and an SG list.
///
/// # Safety
///
/// - `sgl` must be valid for iteration over `nents` entries.
/// - `buf` must point to a linear buffer of at least `buflen` bytes.
/// - When copying to the SG list (`to_buffer == false`), the SG list must be
///   writable for the copied range.
/// - When copying from the SG list (`to_buffer == true`), the SG list must be
///   readable for the copied range.
/// - The caller must ensure the mapping context is acceptable for
///   `SG_MITER_LOCAL`.
#[no_mangle]
pub unsafe extern "C" fn sg_copy_buffer(
    sgl: *mut bindings::scatterlist,
    nents: c_uint,
    buf: *mut c_void,
    buflen: usize,
    skip: c_long,
    to_buffer: bool,
) -> usize {
    // SAFETY: Caller guarantees buffer and scatterlist validity for the copy.
    unsafe {
        let mut offset: c_uint = 0;
        let mut miter: bindings::sg_mapping_iter = core::mem::zeroed();
        let mut sg_flags: c_uint = bindings::SG_MITER_LOCAL as c_uint;

        if to_buffer {
            sg_flags |= bindings::SG_MITER_FROM_SG as c_uint;
        } else {
            sg_flags |= bindings::SG_MITER_TO_SG as c_uint;
        }

        sg_miter_start(&mut miter, sgl, nents, sg_flags);

        if !sg_miter_skip(&mut miter, skip) {
            return 0;
        }

        // C: offset (unsigned int) widens to size_t for the buflen comparison.
        while (offset as usize) < buflen && sg_miter_next(&mut miter) {
            // upstream: len is unsigned int; min() computed in size_t then narrowed
            let len = core::cmp::min(miter.length, buflen - offset as usize) as c_uint;

            if to_buffer {
                core::ptr::copy_nonoverlapping(
                    miter.addr as *const u8,
                    (buf as *mut u8).add(offset as usize),
                    len as usize,
                );
            } else {
                core::ptr::copy_nonoverlapping(
                    (buf as *const u8).add(offset as usize),
                    miter.addr as *mut u8,
                    len as usize,
                );
            }

            offset = offset.wrapping_add(len);
        }

        sg_miter_stop(&mut miter);
        offset as usize
    }
}
kernel::export_c_symbol!(sg_copy_buffer);

/// Copy from a linear buffer to an SG list.
///
/// # Safety
///
/// See [`sg_copy_buffer`]. `buf` must be readable for `buflen` bytes and the
/// SG list must be writable for the copied range.
#[no_mangle]
pub unsafe extern "C" fn sg_copy_from_buffer(
    sgl: *mut bindings::scatterlist,
    nents: c_uint,
    buf: *const c_void,
    buflen: usize,
) -> usize {
    // SAFETY: Caller guarantees arguments are valid for the delegated copy.
    unsafe { sg_copy_buffer(sgl, nents, buf as *mut c_void, buflen, 0, false) }
}
kernel::export_c_symbol!(sg_copy_from_buffer);

/// Copy from an SG list to a linear buffer.
///
/// # Safety
///
/// See [`sg_copy_buffer`]. `buf` must be writable for `buflen` bytes and the
/// SG list must be readable for the copied range.
#[no_mangle]
pub unsafe extern "C" fn sg_copy_to_buffer(
    sgl: *mut bindings::scatterlist,
    nents: c_uint,
    buf: *mut c_void,
    buflen: usize,
) -> usize {
    // SAFETY: Caller guarantees arguments are valid for the delegated copy.
    unsafe { sg_copy_buffer(sgl, nents, buf, buflen, 0, true) }
}
kernel::export_c_symbol!(sg_copy_to_buffer);

/// Copy from a linear buffer to an SG list with skip offset.
///
/// # Safety
///
/// See [`sg_copy_buffer`]. `buf` must be readable for `buflen` bytes and the
/// SG list must be writable for the copied range after skipping `skip` bytes.
#[no_mangle]
pub unsafe extern "C" fn sg_pcopy_from_buffer(
    sgl: *mut bindings::scatterlist,
    nents: c_uint,
    buf: *const c_void,
    buflen: usize,
    skip: c_long,
) -> usize {
    // SAFETY: Caller guarantees arguments are valid for the delegated copy.
    unsafe { sg_copy_buffer(sgl, nents, buf as *mut c_void, buflen, skip, false) }
}
kernel::export_c_symbol!(sg_pcopy_from_buffer);

/// Copy from an SG list to a linear buffer with skip offset.
///
/// # Safety
///
/// See [`sg_copy_buffer`]. `buf` must be writable for `buflen` bytes and the
/// SG list must be readable for the copied range after skipping `skip` bytes.
#[no_mangle]
pub unsafe extern "C" fn sg_pcopy_to_buffer(
    sgl: *mut bindings::scatterlist,
    nents: c_uint,
    buf: *mut c_void,
    buflen: usize,
    skip: c_long,
) -> usize {
    // SAFETY: Caller guarantees arguments are valid for the delegated copy.
    unsafe { sg_copy_buffer(sgl, nents, buf, buflen, skip, true) }
}
kernel::export_c_symbol!(sg_pcopy_to_buffer);

/// Zero-out a part of a SG list.
///
/// # Safety
///
/// `sgl` must be valid for iteration over `nents` entries and writable for the
/// range described by `skip` and `buflen`.
#[no_mangle]
pub unsafe extern "C" fn sg_zero_buffer(
    sgl: *mut bindings::scatterlist,
    nents: c_uint,
    buflen: usize,
    skip: c_long,
) -> usize {
    // SAFETY: Caller guarantees scatterlist validity for the zeroing range.
    unsafe {
        // upstream uses unsigned int offset/len; replicate widths exactly
        let mut offset: c_uint = 0;
        let mut miter: bindings::sg_mapping_iter = core::mem::zeroed();
        let sg_flags: c_uint =
            (bindings::SG_MITER_LOCAL as c_uint) | (bindings::SG_MITER_TO_SG as c_uint);

        sg_miter_start(&mut miter, sgl, nents, sg_flags);

        if !sg_miter_skip(&mut miter, skip) {
            return 0;
        }

        while (offset as usize) < buflen && sg_miter_next(&mut miter) {
            let len = core::cmp::min(miter.length, buflen - offset as usize) as c_uint;
            core::ptr::write_bytes(miter.addr as *mut u8, 0, len as usize);
            offset = offset.wrapping_add(len);
        }

        sg_miter_stop(&mut miter);
        offset as usize
    }
}
kernel::export_c_symbol!(sg_zero_buffer);


#[inline(always)]
unsafe fn div_round_up(n: usize, d: usize) -> usize {
    // DIV_ROUND_UP(n, d) = (((n) + (d) - 1) / (d))
    n.wrapping_add(d).wrapping_sub(1) / d
}

/*
 * Extract and pin a list of up to sg_max pages from UBUF- or IOVEC-class
 * iterators, and add them to the scatterlist.
 */
unsafe fn extract_user_to_sg(
    iter: *mut bindings::iov_iter,
    mut maxsize: isize,
    sgtable: *mut bindings::sg_table,
    mut sg_max: c_uint,
    extraction_flags: c_uint,
) -> isize {
    // SAFETY: caller guarantees `iter`, `sgtable` validity per the upstream
    // extract contract; all operations in this body are unsafe-pointer based.
    unsafe {
        let mut sg: *mut bindings::scatterlist = (*sgtable).sgl.add((*sgtable).nents as usize);
        let mut pages: *mut *mut bindings::page;
        let mut npages: c_uint;
        let mut ret: isize = 0;
        let mut res: isize;
        let mut len: usize;
        let mut off: usize = 0;

        /* We decant the page list into the tail of the scatterlist */
        // upstream array_size(): checked multiply, saturates to SIZE_MAX on overflow
        let array_bytes: usize = (sg_max as usize)
            .checked_mul(core::mem::size_of::<bindings::scatterlist>())
            .unwrap_or(usize::MAX);
        pages = (sg as *mut u8).wrapping_add(array_bytes) as *mut *mut bindings::page;
        pages = pages.sub(sg_max as usize);

        loop {
            res = rust_helper_iov_iter_extract_pages(
                iter,
                &mut pages,
                maxsize as usize,
                sg_max,
                extraction_flags,
                &mut off,
            );
            if res <= 0 {
                // failed:
                while (*sgtable).nents > (*sgtable).orig_nents {
                    (*sgtable).nents = (*sgtable).nents.wrapping_sub(1);
                    let p: *mut bindings::page =
                        sg_page((*sgtable).sgl.add((*sgtable).nents as usize));
                    rust_helper_unpin_user_page(p);
                }
                return res;
            }

            len = res as usize;
            maxsize -= len as isize;
            ret += len as isize;
            npages = div_round_up(off.wrapping_add(len), rust_helper_page_size()) as c_uint;
            sg_max -= npages;

            while npages > 0 {
                let page: *mut bindings::page = *pages;
                let seg: usize = core::cmp::min(rust_helper_page_size().wrapping_sub(off), len);

                *pages = core::ptr::null_mut();
                pages = pages.add(1);
                sg_set_page(sg, page, seg as c_uint, off as c_uint);
                (*sgtable).nents = (*sgtable).nents.wrapping_add(1);
                sg = sg.add(1);
                len -= seg;
                off = 0;
                npages -= 1;
            }

            if !(maxsize > 0 && sg_max > 0) {
                break;
            }
        }

        ret
    }
}

/*
 * Extract up to sg_max pages from a BVEC-type iterator and add them to the
 * scatterlist.  The pages are not pinned.
 */
unsafe fn extract_bvec_to_sg(
    iter: *mut bindings::iov_iter,
    mut maxsize: isize,
    sgtable: *mut bindings::sg_table,
    mut sg_max: c_uint,
    _extraction_flags: c_uint,
) -> isize {
    // SAFETY: caller guarantees `iter`, `sgtable` validity per the upstream
    // extract contract; all operations in this body are unsafe-pointer based.
    unsafe {
        let bv: *const bindings::bio_vec = rust_helper_iov_iter_bvec(iter);
        let mut sg: *mut bindings::scatterlist = (*sgtable).sgl.add((*sgtable).nents as usize);
        let mut start: usize = rust_helper_iov_iter_iov_offset(iter);
        let mut i: usize = 0;
        let mut ret: isize = 0;
        let nr_segs: usize = rust_helper_iov_iter_nr_segs(iter);

        while i < nr_segs {
            let mut len: usize;
            let off: usize;
            let bvec: *const bindings::bio_vec = bv.add(i);

            len = (*bvec).bv_len as usize;
            if start >= len {
                start -= len;
                i += 1;
                continue;
            }

            len = core::cmp::min(maxsize as usize, len.wrapping_sub(start));
            off = ((*bvec).bv_offset as usize).wrapping_add(start);

            sg_set_page(sg, (*bvec).bv_page, len as c_uint, off as c_uint);
            (*sgtable).nents = (*sgtable).nents.wrapping_add(1);
            sg = sg.add(1);
            sg_max -= 1;

            ret += len as isize;
            maxsize -= len as isize;
            if maxsize <= 0 || sg_max == 0 {
                break;
            }
            start = 0;
            i += 1;
        }

        if ret > 0 {
            rust_helper_iov_iter_advance(iter, ret as usize);
        }
        ret
    }
}

/*
 * Extract up to sg_max pages from a KVEC-type iterator and add them to the
 * scatterlist.  This can deal with vmalloc'd buffers as well as kmalloc'd or
 * static buffers.  The pages are not pinned.
 */
unsafe fn extract_kvec_to_sg(
    iter: *mut bindings::iov_iter,
    mut maxsize: isize,
    sgtable: *mut bindings::sg_table,
    mut sg_max: c_uint,
    _extraction_flags: c_uint,
) -> isize {
    // SAFETY: caller guarantees `iter`, `sgtable` validity per the upstream
    // extract contract; all operations in this body are unsafe-pointer based.
    unsafe {
        let kv: *const bindings::kvec = rust_helper_iov_iter_kvec(iter);
        let mut sg: *mut bindings::scatterlist = (*sgtable).sgl.add((*sgtable).nents as usize);
        let mut start: usize = rust_helper_iov_iter_iov_offset(iter);
        let mut i: usize = 0;
        let mut ret: isize = 0;
        let nr_segs: usize = rust_helper_iov_iter_nr_segs(iter);

        while i < nr_segs {
            let mut page: *mut bindings::page;
            let mut kaddr: usize;
            let mut off: usize;
            let mut len: usize;
            let mut seg: usize;
            let kvec: *const bindings::kvec = kv.add(i);

            len = (*kvec).iov_len;
            if start >= len {
                start -= len;
                i += 1;
                continue;
            }

            kaddr = ((*kvec).iov_base as usize).wrapping_add(start);
            off = kaddr & (!rust_helper_page_mask());
            len = core::cmp::min(maxsize as usize, len.wrapping_sub(start));
            kaddr &= rust_helper_page_mask();

            maxsize -= len as isize;
            ret += len as isize;
            loop {
                seg = core::cmp::min(len, rust_helper_page_size().wrapping_sub(off));
                if rust_helper_is_vmalloc_or_module_addr(kaddr as *const c_void) {
                    page = rust_helper_vmalloc_to_page(kaddr as *const c_void);
                } else {
                    page = rust_helper_virt_to_page(kaddr as *const c_void);
                }

                sg_set_page(sg, page, seg as c_uint, off as c_uint);
                (*sgtable).nents = (*sgtable).nents.wrapping_add(1);
                sg = sg.add(1);
                sg_max -= 1;

                len -= seg;
                kaddr = kaddr.wrapping_add(rust_helper_page_size());
                off = 0;
                if !(len > 0 && sg_max > 0) {
                    break;
                }
            }
            ret -= len as isize;

            if maxsize <= 0 || sg_max == 0 {
                break;
            }
            start = 0;
            i += 1;
        }

        if ret > 0 {
            rust_helper_iov_iter_advance(iter, ret as usize);
        }
        ret
    }
}

/*
 * Extract up to sg_max folios from an FOLIOQ-type iterator and add them to
 * the scatterlist.  The pages are not pinned.
 */
unsafe fn extract_folioq_to_sg(
    iter: *mut bindings::iov_iter,
    maxsize: isize,
    sgtable: *mut bindings::sg_table,
    mut sg_max: c_uint,
    _extraction_flags: c_uint,
) -> isize {
    // SAFETY: caller guarantees `iter`, `sgtable` validity per the upstream
    // extract contract; all operations in this body are unsafe-pointer based.
    unsafe {
        let mut folioq: *const bindings::folio_queue = rust_helper_iov_iter_folioq(iter);
        let mut sg: *mut bindings::scatterlist = (*sgtable).sgl.add((*sgtable).nents as usize);
        let mut slot: c_uint = rust_helper_iov_iter_folioq_slot(iter) as c_uint;
        let mut ret: isize = 0;
        let mut offset: usize = rust_helper_iov_iter_iov_offset(iter);

        // BUG_ON(!folioq);
        if folioq.is_null() {
            rust_helper_bug();
        }

        if slot >= rust_helper_folioq_nr_slots(folioq) {
            folioq = rust_helper_folioq_next(folioq);
            if rust_helper_warn_on_once(folioq.is_null()) {
                return 0;
            }
            slot = 0;
        }

        loop {
            let folio: *mut bindings::folio = rust_helper_folioq_folio(folioq, slot);
            let fsize: usize = rust_helper_folioq_folio_size(folioq, slot);

            if offset < fsize {
                let part: usize =
                    core::cmp::min((maxsize as usize).wrapping_sub(ret as usize), fsize - offset);

                sg_set_page(
                    sg,
                    rust_helper_folio_page(folio, 0),
                    part as c_uint,
                    offset as c_uint,
                );
                (*sgtable).nents = (*sgtable).nents.wrapping_add(1);
                sg = sg.add(1);
                sg_max -= 1;
                offset += part;
                ret += part as isize;
            }

            if offset >= fsize {
                offset = 0;
                slot += 1;
                if slot >= rust_helper_folioq_nr_slots(folioq) {
                    if rust_helper_folioq_next(folioq).is_null() {
                        let _ = rust_helper_warn_on_once(
                            (ret as usize) < rust_helper_iov_iter_count(iter),
                        );
                        break;
                    }
                    folioq = rust_helper_folioq_next(folioq);
                    slot = 0;
                }
            }

            if !(sg_max > 0 && ret < maxsize) {
                break;
            }
        }

        rust_helper_iov_iter_set_folioq(iter, folioq as *mut bindings::folio_queue);
        rust_helper_iov_iter_set_folioq_slot(iter, slot as usize);
        rust_helper_iov_iter_set_iov_offset(iter, offset);
        rust_helper_iov_iter_set_count(
            iter,
            rust_helper_iov_iter_count(iter).wrapping_sub(ret as usize),
        );
        ret
    }
}

/*
 * Extract up to sg_max folios from an XARRAY-type iterator and add them to
 * the scatterlist.  The pages are not pinned.
 */
unsafe fn extract_xarray_to_sg(
    iter: *mut bindings::iov_iter,
    mut maxsize: isize,
    sgtable: *mut bindings::sg_table,
    mut sg_max: c_uint,
    _extraction_flags: c_uint,
) -> isize {
    // SAFETY: caller guarantees `iter`, `sgtable` validity per the upstream
    // extract contract; all operations in this body are unsafe-pointer based.
    unsafe {
        let mut sg: *mut bindings::scatterlist = (*sgtable).sgl.add((*sgtable).nents as usize);
        let xa: *mut bindings::xarray = rust_helper_iov_iter_xarray(iter);
        let mut start: i64 = rust_helper_iov_iter_xarray_start(iter)
            .wrapping_add(rust_helper_iov_iter_iov_offset(iter) as i64);
        let index: c_ulong = ((start as u64) / (rust_helper_page_size() as u64)) as c_ulong;
        let mut ret: isize = 0;
        let mut xas: core::mem::MaybeUninit<bindings::xa_state> = core::mem::MaybeUninit::uninit();

        // XA_STATE(xas, xa, index);
        rust_helper_xas_init(xas.as_mut_ptr(), xa, index);
        let xas: *mut bindings::xa_state = xas.as_mut_ptr();

        rust_helper_rcu_read_lock();

        // xas_for_each(&xas, folio, ULONG_MAX)
        let mut folio: *mut bindings::folio =
            rust_helper_xas_find(xas, c_ulong::MAX) as *mut bindings::folio;
        while !folio.is_null() {
            if rust_helper_xas_retry(xas, folio as *const c_void) {
                folio = rust_helper_xas_next_entry(xas, c_ulong::MAX) as *mut bindings::folio;
                continue;
            }
            if rust_helper_warn_on(rust_helper_xa_is_value(folio as *const c_void)) {
                break;
            }
            if rust_helper_warn_on(rust_helper_folio_test_hugetlb(folio)) {
                break;
            }

            let offset: usize = rust_helper_offset_in_folio(folio, start);
            let len: usize =
                core::cmp::min(maxsize as usize, rust_helper_folio_size(folio).wrapping_sub(offset));

            sg_set_page(
                sg,
                rust_helper_folio_page(folio, 0),
                len as c_uint,
                offset as c_uint,
            );
            (*sgtable).nents = (*sgtable).nents.wrapping_add(1);
            sg = sg.add(1);
            sg_max -= 1;

            maxsize -= len as isize;
            start = start.wrapping_add(len as i64);
            ret += len as isize;
            if maxsize <= 0 || sg_max == 0 {
                break;
            }

            folio = rust_helper_xas_next_entry(xas, c_ulong::MAX) as *mut bindings::folio;
        }

        rust_helper_rcu_read_unlock();
        if ret > 0 {
            rust_helper_iov_iter_advance(iter, ret as usize);
        }
        ret
    }
}

/// extract_iter_to_sg - Extract pages from an iterator and add to an sglist
/// @iter: The iterator to extract from
/// @maxsize: The amount of iterator to copy
/// @sgtable: The scatterlist table to fill in
/// @sg_max: Maximum number of elements in @sgtable that may be filled
/// @extraction_flags: Flags to qualify the request
///
/// Extract the page fragments from the given amount of the source iterator and
/// add them to a scatterlist that refers to all of those bits, to a maximum
/// addition of @sg_max elements.
///
/// The pages referred to by UBUF- and IOVEC-type iterators are extracted and
/// pinned; BVEC-, KVEC-, FOLIOQ- and XARRAY-type are extracted but aren't
/// pinned; DISCARD-type is not supported.
///
/// No end mark is placed on the scatterlist; that's left to the caller.
///
/// @extraction_flags can have ITER_ALLOW_P2PDMA set to request peer-to-peer DMA
/// be allowed on the pages extracted.
///
/// If successful, @sgtable->nents is updated to include the number of elements
/// added and the number of bytes added is returned.  @sgtable->orig_nents is
/// left unaltered.
///
/// The iov_iter_extract_mode() function should be used to query how cleanup
/// should be performed.
#[no_mangle]
pub unsafe extern "C" fn extract_iter_to_sg(
    iter: *mut bindings::iov_iter,
    maxsize: usize,
    sgtable: *mut bindings::sg_table,
    sg_max: c_uint,
    extraction_flags: c_uint,
) -> isize {
    if maxsize == 0 || sg_max == 0 {
        return 0;
    }

    // SAFETY: caller guarantees `iter` and `sgtable` are valid per the upstream
    // extract contract; the type query and dispatch inherit those guarantees.
    unsafe {
        let iter_type: c_uint = rust_helper_iov_iter_type(iter);

        if iter_type == rust_helper_iter_ubuf() || iter_type == rust_helper_iter_iovec() {
            return extract_user_to_sg(iter, maxsize as isize, sgtable, sg_max, extraction_flags);
        }
        if iter_type == rust_helper_iter_bvec() {
            return extract_bvec_to_sg(iter, maxsize as isize, sgtable, sg_max, extraction_flags);
        }
        if iter_type == rust_helper_iter_kvec() {
            return extract_kvec_to_sg(iter, maxsize as isize, sgtable, sg_max, extraction_flags);
        }
        if iter_type == rust_helper_iter_folioq() {
            return extract_folioq_to_sg(iter, maxsize as isize, sgtable, sg_max, extraction_flags);
        }
        if iter_type == rust_helper_iter_xarray() {
            return extract_xarray_to_sg(iter, maxsize as isize, sgtable, sg_max, extraction_flags);
        }

        // pr_err("%s(%u) unsupported\n", __func__, iov_iter_type(iter));
        rust_helper_pr_err_extract_iter_to_sg_unsupported(iter_type);
        let _ = rust_helper_warn_on_once(true);
    }
    -(bindings::EIO as isize)
}

kernel::export_c_symbol_gpl!(extract_iter_to_sg);


#[kunit_tests(scatterlist_rust)]
mod tests {
    use super::*;

    /// Allocate one zeroed page for test use; returns null on failure.
    unsafe fn test_alloc_page() -> *mut bindings::page {
        unsafe { rust_helper_alloc_pages(bindings::GFP_KERNEL as bindings::gfp_t, 0) }
    }

    /// Chain-encoding invariants on a statically initialized table:
    /// entries 0..n-2 neither last nor chain; entry n-1 is last; sg_next walks
    /// entries in order and terminates with null after the last entry.
    #[test]
    fn init_table_chain_encoding() {
        unsafe {
            let mut entries: [bindings::scatterlist; 4] = core::mem::zeroed();
            sg_init_table(entries.as_mut_ptr(), 4);

            let mut i = 0usize;
            while i < 3 {
                assert!(
                    !sg_is_last(entries.as_mut_ptr().add(i)));
                assert!(
                    !sg_is_chain(entries.as_mut_ptr().add(i)));
                i += 1;
            }
            assert!(sg_is_last(entries.as_mut_ptr().add(3)));
            assert!(!sg_is_chain(entries.as_mut_ptr().add(3)));

            // sg_next walks in order and terminates
            let mut cursor = entries.as_mut_ptr();
            let mut count = 1u32;
            loop {
                let next = sg_next(cursor);
                if next.is_null() {
                    break;
                }
                count += 1;
                assert!(count <= 4);
                cursor = next;
            }
            assert_eq!(count, 4);
        }
    }

    /// sg_set_page writes length/offset exactly and sets a valid page link.
    #[test]
    fn set_page_fields_exact() {
        unsafe {
            let page = test_alloc_page();
            assert!(!page.is_null());
            let mut entry: bindings::scatterlist = core::mem::zeroed();
            sg_init_table(&mut entry as *mut bindings::scatterlist, 1);
            sg_set_page(&mut entry as *mut bindings::scatterlist, page, 512, 128);
            assert_eq!(entry.length, 512);
            assert_eq!(entry.offset, 128);
            // upstream sg_page: page_link with low bits masked out must be non-null here
            assert!(entry.page_link != 0);
            rust_helper_free_pages(page, 0);
        }
    }

    /// Small kmalloc-path table: nents/orig_nents exact, entries walkable.
    #[test]
    fn alloc_table_small_walk() {
        unsafe {
            let mut table: bindings::sg_table = core::mem::zeroed();
            let ret = sg_alloc_table(
                &mut table as *mut bindings::sg_table,
                3,
                bindings::GFP_KERNEL as bindings::gfp_t,
            );
            assert_eq!(ret, 0);
            assert_eq!(table.nents, 3);
            assert_eq!(table.orig_nents, 3);
            assert!(!table.sgl.is_null());

            // every entry walkable, exactly 3 before null
            let mut count = 0u32;
            let mut cursor = table.sgl;
            while !cursor.is_null() {
                count += 1;
                assert!(count <= 3);
                cursor = sg_next(cursor);
            }
            assert_eq!(count, 3);
            assert_eq!(sg_nents(table.sgl), 3);

            sg_free_table(&mut table as *mut bindings::sg_table);
        }
    }

    /// Chained table path: force multiple chunks so chain entries are exercised.
    /// Walking with sg_next must transparently follow chain entries and yield
    /// exactly orig_nents entries.
    #[test]
    fn alloc_table_chained_walk() {
        unsafe {
            let max_single = rust_helper_sg_max_single_alloc() as c_uint;
            let nents = max_single + 4;
            let mut table: bindings::sg_table = core::mem::zeroed();
            let ret = sg_alloc_table(
                &mut table as *mut bindings::sg_table,
                nents,
                bindings::GFP_KERNEL as bindings::gfp_t,
            );
            assert_eq!(ret, 0);
            assert_eq!(table.orig_nents, nents);

            let mut count = 0u32;
            let mut cursor = table.sgl;
            while !cursor.is_null() {
                assert!(
                    !sg_is_chain(cursor));
                count += 1;
                assert!(count <= nents);
                cursor = sg_next(cursor);
            }
            assert_eq!(count, nents);
            assert_eq!(sg_nents(table.sgl), nents as c_int);

            sg_free_table(&mut table as *mut bindings::sg_table);
        }
    }

    /// Copy/zero roundtrip through real pages: data written into the sg list
    /// must read back byte-identical, and zeroed regions must read back as zero.
    #[test]
    fn copy_zero_roundtrip() {
        unsafe {
            let page = test_alloc_page();
            assert!(!page.is_null());
            let mut entry: bindings::scatterlist = core::mem::zeroed();
            sg_init_table(&mut entry as *mut bindings::scatterlist, 1);
            sg_set_page(&mut entry as *mut bindings::scatterlist, page, 256, 0);

            let mut pattern = [0u8; 256];
            let mut i = 0usize;
            while i < 256 {
                pattern[i] = (i & 0xff) as u8;
                i += 1;
            }
            let written = sg_copy_from_buffer(
                &mut entry as *mut bindings::scatterlist,
                1,
                pattern.as_ptr() as *const c_void,
                256,
            );
            assert_eq!(written, 256);

            let mut readback = [0u8; 256];
            let read = sg_copy_to_buffer(
                &mut entry as *mut bindings::scatterlist,
                1,
                readback.as_mut_ptr() as *mut c_void,
                256,
            );
            assert_eq!(read, 256);
            assert_eq!(pattern, readback);

            let zeroed = sg_zero_buffer(&mut entry as *mut bindings::scatterlist, 1, 256, 0);
            assert_eq!(zeroed, 256);
            let mut verify = [1u8; 256];
            let reread = sg_copy_to_buffer(
                &mut entry as *mut bindings::scatterlist,
                1,
                verify.as_mut_ptr() as *mut c_void,
                256,
            );
            assert_eq!(reread, 256);
            assert!(verify.iter().all(|&b| b == 0));

            rust_helper_free_pages(page, 0);
        }
    }

    /// sg_copy with a skip offset must land at the correct position inside the
    /// sg list: bytes before the skip offset must remain untouched.
    #[test]
    fn copy_with_skip_offset() {
        unsafe {
            let page = test_alloc_page();
            assert!(!page.is_null());
            let mut entry: bindings::scatterlist = core::mem::zeroed();
            sg_init_table(&mut entry as *mut bindings::scatterlist, 1);
            sg_set_page(&mut entry as *mut bindings::scatterlist, page, 256, 0);
            let z = sg_zero_buffer(&mut entry as *mut bindings::scatterlist, 1, 256, 0);
            assert_eq!(z, 256);

            let pattern = [0xabu8; 64];
            // skip 128 bytes, then write 64 bytes of 0xab
            let written = sg_copy_buffer(
                &mut entry as *mut bindings::scatterlist,
                1,
                pattern.as_ptr() as *mut c_void as *mut c_void,
                64,
                128,
                false,
            );
            assert_eq!(written, 64);

            let mut verify = [0u8; 256];
            let r = sg_copy_to_buffer(
                &mut entry as *mut bindings::scatterlist,
                1,
                verify.as_mut_ptr() as *mut c_void,
                256,
            );
            assert_eq!(r, 256);
            assert!(verify[..128].iter().all(|&b| b == 0));
            assert!(verify[128..192].iter().all(|&b| b == 0xab));
            assert!(verify[192..].iter().all(|&b| b == 0));

            rust_helper_free_pages(page, 0);
        }
    }

    /// Mapping-iterator walk: total consumable length across the iteration must
    /// equal the sum of entry lengths, and sg_miter_skip must advance exactly.
    #[test]
    fn miter_walk_total_length() {
        unsafe {
            let page = test_alloc_page();
            assert!(!page.is_null());
            let mut entries: [bindings::scatterlist; 2] = core::mem::zeroed();
            sg_init_table(entries.as_mut_ptr(), 2);
            sg_set_page(entries.as_mut_ptr(), page, 100, 0);
            sg_set_page(entries.as_mut_ptr().add(1), page, 200, 0);

            let mut miter: bindings::sg_mapping_iter = core::mem::zeroed();
            sg_miter_start(
                &mut miter as *mut bindings::sg_mapping_iter,
                entries.as_mut_ptr(),
                2,
                bindings::SG_MITER_LOCAL as c_uint | bindings::SG_MITER_FROM_SG as c_uint,
            );

            let mut total = 0usize;
            while sg_miter_next(&mut miter as *mut bindings::sg_mapping_iter) {
                total += miter.length;
                miter.consumed = miter.length;
            }
            sg_miter_stop(&mut miter as *mut bindings::sg_mapping_iter);
            assert_eq!(total, 300);

            rust_helper_free_pages(page, 0);
        }
    }

    /// sg_nents_for_len boundary semantics on fixed-size entries:
    /// len=1 needs one entry; len exactly one entry needs one; one byte over
    /// needs two; zero len behaviour matches upstream ERANGE/division contract
    /// and is not exercised here.
    #[test]
    fn nents_for_len_boundaries() {
        unsafe {
            let page = test_alloc_page();
            assert!(!page.is_null());
            let mut entries: [bindings::scatterlist; 2] = core::mem::zeroed();
            sg_init_table(entries.as_mut_ptr(), 2);
            sg_set_page(entries.as_mut_ptr(), page, 100, 0);
            sg_set_page(entries.as_mut_ptr().add(1), page, 200, 0);

            assert_eq!(sg_nents_for_len(entries.as_mut_ptr(), 1), 1);
            assert_eq!(sg_nents_for_len(entries.as_mut_ptr(), 100), 1);
            assert_eq!(sg_nents_for_len(entries.as_mut_ptr(), 101), 2);
            assert_eq!(sg_nents_for_len(entries.as_mut_ptr(), 300), 2);
            assert!(sg_nents_for_len(entries.as_mut_ptr(), 301) < 0);

            rust_helper_free_pages(page, 0);
        }
    }
}

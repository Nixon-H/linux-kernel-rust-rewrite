// SPDX-License-Identifier: GPL-2.0-only
//! Page acquisition and extraction machinery for the genuine
//! `lib/iov_iter.c` Rust port.

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong, c_void};

use super::iov_iter_core::{iov_iter_advance, iov_iter_alignment, iov_iter_revert};
use super::iov_iter_machine::*;

#[inline(always)]
fn xa_state_init(xa: *mut bindings::xarray, index: c_ulong) -> bindings::xa_state {
    bindings::xa_state {
        xa,
        xa_index: index,
        xa_shift: 0,
        xa_sibs: 0,
        xa_offset: 0,
        xa_pad: 0,
        xa_node: XAS_RESTART as *mut bindings::xa_node,
        xa_alloc: core::ptr::null_mut(),
        xa_update: None,
        xa_lru: core::ptr::null_mut(),
    }
}

/// Exact oracle-local want_pages_array helper. Allocates the page-pointer
/// array with kvmalloc when the caller did not supply one.
#[no_mangle]
pub unsafe extern "C" fn want_pages_array(
    res: *mut *mut *mut bindings::page,
    size: usize,
    start: usize,
    maxpages: c_uint,
) -> c_int {
    unsafe {
        let mut count = div_round_up(size.wrapping_add(start), PAGE_SIZE) as c_uint;
        if count > maxpages {
            count = maxpages;
        }
        if (*res).is_null() {
            let bytes = size_mul(core::mem::size_of::<*mut bindings::page>(), count as usize);
            *res = bindings::__kvmalloc_node_noprof(
                bytes,
                1,
                GFP_KERNEL,
                NUMA_NO_NODE,
            ) as *mut *mut bindings::page;
            if (*res).is_null() {
                return 0;
            }
        }
        count as c_int
    }
}

/// Exact oracle-local first_iovec_segment helper.
///
/// # Safety
///
/// Must be called on a non-empty UBUF/IOVEC iterator as upstream requires.
#[no_mangle]
pub unsafe extern "C" fn first_iovec_segment(
    i: *const bindings::iov_iter,
    size: *mut usize,
) -> c_ulong {
    unsafe {
        if iter_is_ubuf(i) {
            return (iter_ubuf(i) as usize).wrapping_add((*i).iov_offset) as c_ulong;
        }
        let mut skip = (*i).iov_offset;
        let mut k = 0usize;
        while (k as c_ulong) < iter_nr_segs(i) {
            let iov = iter_iov(i).add(k);
            let len = ((*iov).iov_len as usize).wrapping_sub(skip);
            if len == 0 {
                k = k.wrapping_add(1);
                skip = 0;
                continue;
            }
            if *size > len {
                *size = len;
            }
            return (((*iov).iov_base as usize).wrapping_add(skip)) as c_ulong;
        }
        bug();
    }
}

unsafe fn first_bvec_segment(
    i: *const bindings::iov_iter,
    size: *mut usize,
    start: *mut usize,
) -> *mut bindings::page {
    unsafe {
        let bvec = iter_bvec(i);
        let mut skip = (*i).iov_offset;
        let len = ((*bvec).bv_len as usize).wrapping_sub(skip);
        if *size > len {
            *size = len;
        }
        skip = skip.wrapping_add((*bvec).bv_offset as usize);
        let page = (*bvec).bv_page.add(skip / PAGE_SIZE);
        *start = skip % PAGE_SIZE;
        page
    }
}

unsafe fn iter_folioq_get_pages_impl(
    iter: *mut bindings::iov_iter,
    ppages: *mut *mut *mut bindings::page,
    maxsize: usize,
    maxpages: c_uint,
    start_offset: *mut usize,
) -> c_long {
    unsafe {
        let mut folioq = iter_folioq(iter);
        let mut slot = iter_folioq_slot(iter) as c_uint;
        let mut extracted = 0usize;
        let mut count = iter_count(iter);
        let mut iov_offset = (*iter).iov_offset;
        if slot >= folioq_nr_slots(folioq) {
            folioq = folioq_next(folioq);
            slot = 0;
            if warn_on(iov_offset != 0) {
                return -EIO;
            }
        }
        let maxpages = want_pages_array(
            ppages,
            maxsize,
            iov_offset & PAGE_MASK,
            maxpages,
        ) as c_uint;
        if maxpages == 0 {
            return -ENOMEM;
        }
        *start_offset = iov_offset & PAGE_MASK;
        let mut pages = *ppages;
        let mut pages_left = maxpages;
        loop {
            let folio = folioq_folio(folioq, slot);
            let offset = iov_offset;
            let fsize = folioq_folio_size(folioq, slot);
            let mut part = PAGE_SIZE.wrapping_sub(offset % PAGE_SIZE);
            if offset < fsize {
                part = min_usize(
                    part,
                    min_usize(maxsize.wrapping_sub(extracted), fsize.wrapping_sub(offset)),
                );
                count = count.wrapping_sub(part);
                iov_offset = iov_offset.wrapping_add(part);
                extracted = extracted.wrapping_add(part);
                let page = folio_page(folio, offset / PAGE_SIZE);
                core::ptr::write(pages, page);
                get_page(page);
                pages = pages.add(1);
                pages_left = pages_left.wrapping_sub(1);
            }
            if pages_left == 0 || extracted >= maxsize {
                break;
            }
            if iov_offset >= fsize {
                iov_offset = 0;
                slot = slot.wrapping_add(1);
                if slot == folioq_nr_slots(folioq) && !folioq_next(folioq).is_null() {
                    folioq = folioq_next(folioq);
                    slot = 0;
                }
            }
        }
        set_iter_count(iter, count);
        (*iter).iov_offset = iov_offset;
        set_iter_folioq(iter, folioq);
        set_iter_folioq_slot(iter, slot as u8);
        extracted as c_long
    }
}

unsafe fn iter_xarray_populate_pages_impl(
    pages: *mut *mut bindings::page,
    xa: *mut bindings::xarray,
    index: c_ulong,
    nr_pages: c_uint,
) -> c_long {
    unsafe {
        let mut xas = xa_state_init(xa, index);
        let mut ret = 0u32;
        __rcu_read_lock();
        let mut folio = bindings::xas_load(&mut xas) as *mut bindings::folio;
        while !folio.is_null() {
            if xas_retry(&mut xas, folio.cast::<c_void>()) {
                folio = xas_next(&mut xas) as *mut bindings::folio;
                continue;
            }
            if folio != xas_reload(&mut xas) as *mut bindings::folio {
                xas_reset(&mut xas);
                folio = xas_next(&mut xas) as *mut bindings::folio;
                continue;
            }
            let page = folio_file_page(folio, xas.xa_index);
            core::ptr::write(pages.add(ret as usize), page);
            folio_get(folio);
            ret = ret.wrapping_add(1);
            if ret == nr_pages {
                break;
            }
            folio = xas_next(&mut xas) as *mut bindings::folio;
        }
        __rcu_read_unlock();
        ret as c_long
    }
}

unsafe fn iter_xarray_get_pages_impl(
    i: *mut bindings::iov_iter,
    pages: *mut *mut *mut bindings::page,
    maxsize: usize,
    maxpages: c_uint,
    start_offset: *mut usize,
) -> c_long {
    unsafe {
        let pos = (iter_xarray_start(i) as usize).wrapping_add((*i).iov_offset);
        let index = ((pos as i64) >> PAGE_SHIFT) as c_ulong;
        let offset = pos & PAGE_MASK;
        *start_offset = offset;
        let count = want_pages_array(pages, maxsize, offset, maxpages) as c_uint;
        if count == 0 {
            return -ENOMEM;
        }
        let nr = iter_xarray_populate_pages_impl(*pages, iter_xarray(i), index, count);
        if nr == 0 {
            return 0;
        }
        let capacity = (nr as usize)
            .wrapping_mul(PAGE_SIZE)
            .wrapping_sub(offset);
        let amount = min_usize(capacity, maxsize);
        (*i).iov_offset = (*i).iov_offset.wrapping_add(amount);
        set_iter_count(i, iter_count(i).wrapping_sub(amount));
        amount as c_long
    }
}

/// Exact oracle-local __iov_iter_get_pages_alloc implementation.
///
/// # Safety
///
/// Upstream iterator/page-array contract. `pages` is a pointer to either a
/// caller-supplied array pointer or NULL for allocation.
#[no_mangle]
pub unsafe extern "C" fn __iov_iter_get_pages_alloc(
    i: *mut bindings::iov_iter,
    pages: *mut *mut *mut bindings::page,
    maxsize: usize,
    maxpages: c_uint,
    start: *mut usize,
) -> c_long {
    unsafe {
        let mut amount = maxsize;
        if amount > iter_count(i) {
            amount = iter_count(i);
        }
        if amount == 0 {
            return 0;
        }
        if amount > MAX_RW_COUNT {
            amount = MAX_RW_COUNT;
        }

        if user_backed_iter(i) {
            let mut gup_flags = 0u32;
            if !(*i).data_source {
                gup_flags |= FOLL_WRITE;
            }
            if (*i).nofault {
                gup_flags |= FOLL_NOFAULT;
            }
            let addr_full = first_iovec_segment(i, &mut amount) as usize;
            *start = addr_full % PAGE_SIZE;
            let addr = addr_full & !PAGE_MASK;
            let n = want_pages_array(pages, amount, *start, maxpages) as c_uint;
            if n == 0 {
                return -ENOMEM;
            }
            let res = bindings::get_user_pages_fast(
                addr as c_ulong,
                n as c_int,
                gup_flags,
                *pages,
            );
            if res <= 0 {
                return res as c_long;
            }
            let capacity = (res as usize)
                .wrapping_mul(PAGE_SIZE)
                .wrapping_sub(*start);
            amount = min_usize(amount, capacity);
            iov_iter_advance(i, amount);
            return amount as c_long;
        }

        if iov_iter_is_bvec(i) {
            let first = first_bvec_segment(i, &mut amount, start);
            let n = want_pages_array(pages, amount, *start, maxpages) as c_uint;
            if n == 0 {
                return -ENOMEM;
            }
            let p = *pages;
            let mut k = 0usize;
            while k < n as usize {
                let page = first.add(k);
                let folio = page_folio(page);
                core::ptr::write(p.add(k), page);
                if !folio_test_slab(folio) {
                    folio_get(folio);
                }
                k = k.wrapping_add(1);
            }
            let capacity = (n as usize).wrapping_mul(PAGE_SIZE).wrapping_sub(*start);
            amount = min_usize(amount, capacity);
            set_iter_count(i, iter_count(i).wrapping_sub(amount));
            (*i).iov_offset = (*i).iov_offset.wrapping_add(amount);
            if (*i).iov_offset == (*iter_bvec(i)).bv_len as usize {
                (*i).iov_offset = 0;
                set_iter_bvec(i, iter_bvec(i).add(1));
                set_iter_nr_segs(i, iter_nr_segs(i).wrapping_sub(1));
            }
            return amount as c_long;
        }

        if iov_iter_is_folioq(i) {
            return iter_folioq_get_pages_impl(i, pages, amount, maxpages, start);
        }
        if iov_iter_is_xarray(i) {
            return iter_xarray_get_pages_impl(i, pages, amount, maxpages, start);
        }
    }
    -EFAULT
}

/// Get referenced pages from an iterator into a caller-supplied array.
///
/// # Safety
///
/// Upstream `iov_iter_get_pages2` contract.
#[no_mangle]
pub unsafe extern "C" fn iov_iter_get_pages2(
    i: *mut bindings::iov_iter,
    pages: *mut *mut bindings::page,
    maxsize: usize,
    maxpages: c_uint,
    start: *mut usize,
) -> c_long {
    if maxpages == 0 {
        return 0;
    }
    if pages.is_null() {
        unsafe { bug() }
    }
    unsafe {
        let mut pp = pages;
        __iov_iter_get_pages_alloc(i, &mut pp, maxsize, maxpages, start)
    }
}

/// Get referenced pages from an iterator, allocating the page array.
///
/// # Safety
///
/// Upstream `iov_iter_get_pages_alloc2` contract.
#[no_mangle]
pub unsafe extern "C" fn iov_iter_get_pages_alloc2(
    i: *mut bindings::iov_iter,
    pages: *mut *mut *mut bindings::page,
    maxsize: usize,
    start: *mut usize,
) -> c_long {
    unsafe {
        *pages = core::ptr::null_mut();
        let len = __iov_iter_get_pages_alloc(i, pages, maxsize, c_uint::MAX, start);
        if len <= 0 {
            bindings::kvfree((*pages).cast::<c_void>());
            *pages = core::ptr::null_mut();
        }
        len
    }
}

// ---------------------------------------------------------------------------
// Extraction implementations. These list/pin pages without taking refs except
// where the upstream type-specific contract says otherwise.
// ---------------------------------------------------------------------------

unsafe fn iov_iter_extract_folioq_pages_impl(
    i: *mut bindings::iov_iter,
    pages: *mut *mut *mut bindings::page,
    maxsize: usize,
    maxpages: c_uint,
    _extraction_flags: c_uint,
    offset0: *mut usize,
) -> c_long {
    unsafe {
        let mut folioq = iter_folioq(i);
        let mut slot = iter_folioq_slot(i) as usize;
        let mut nr = 0usize;
        let mut extracted = 0usize;
        if slot >= folioq_nr_slots(folioq) as usize {
            folioq = folioq_next(folioq);
            slot = 0;
            if warn_on((*i).iov_offset != 0) {
                return -EIO;
            }
        }
        let first_offset = (*i).iov_offset & PAGE_MASK;
        *offset0 = first_offset;
        let maxpages = want_pages_array(pages, maxsize, first_offset, maxpages) as c_uint;
        if maxpages == 0 {
            return -ENOMEM;
        }
        let p = *pages;
        loop {
            let folio = folioq_folio(folioq, slot as c_uint);
            let offset = (*i).iov_offset;
            let fsize = folioq_folio_size(folioq, slot as c_uint);
            let mut part = PAGE_SIZE.wrapping_sub(offset % PAGE_SIZE);
            if offset < fsize {
                part = min_usize(
                    part,
                    min_usize(maxsize.wrapping_sub(extracted), fsize.wrapping_sub(offset)),
                );
                set_iter_count(i, iter_count(i).wrapping_sub(part));
                (*i).iov_offset = (*i).iov_offset.wrapping_add(part);
                extracted = extracted.wrapping_add(part);
                core::ptr::write(p.add(nr), folio_page(folio, offset / PAGE_SIZE));
                nr = nr.wrapping_add(1);
            }
            if nr >= maxpages as usize || extracted >= maxsize {
                break;
            }
            if (*i).iov_offset >= fsize {
                (*i).iov_offset = 0;
                slot = slot.wrapping_add(1);
                if slot == folioq_nr_slots(folioq) as usize && !folioq_next(folioq).is_null() {
                    folioq = folioq_next(folioq);
                    slot = 0;
                }
            }
        }
        set_iter_folioq(i, folioq);
        set_iter_folioq_slot(i, slot as u8);
        extracted as c_long
    }
}

unsafe fn iov_iter_extract_xarray_pages_impl(
    i: *mut bindings::iov_iter,
    pages: *mut *mut *mut bindings::page,
    maxsize: usize,
    maxpages: c_uint,
    _extraction_flags: c_uint,
    offset0: *mut usize,
) -> c_long {
    unsafe {
        let pos = (iter_xarray_start(i) as usize).wrapping_add((*i).iov_offset);
        let will_alloc = (*pages).is_null();
        let mut xas = xa_state_init(iter_xarray(i), (pos / PAGE_SIZE) as c_ulong);
        let offset = pos & PAGE_MASK;
        *offset0 = offset;
        let maxpages = want_pages_array(pages, maxsize, offset, maxpages) as c_uint;
        if maxpages == 0 {
            return -ENOMEM;
        }
        let p = *pages;
        let mut nr = 0usize;
        __rcu_read_lock();
        let mut folio = bindings::xas_load(&mut xas) as *mut bindings::folio;
        while !folio.is_null() {
            if xas_retry(&mut xas, folio.cast::<c_void>()) {
                folio = xas_next(&mut xas) as *mut bindings::folio;
                continue;
            }
            if folio != xas_reload(&mut xas) as *mut bindings::folio {
                xas_reset(&mut xas);
                folio = xas_next(&mut xas) as *mut bindings::folio;
                continue;
            }
            core::ptr::write(p.add(nr), folio_file_page(folio, xas.xa_index));
            nr = nr.wrapping_add(1);
            if nr == maxpages as usize {
                break;
            }
            folio = xas_next(&mut xas) as *mut bindings::folio;
        }
        __rcu_read_unlock();
        if nr == 0 {
            if will_alloc {
                bindings::kvfree((*pages).cast::<c_void>());
                *pages = core::ptr::null_mut();
            }
            return 0;
        }
        let capacity = nr.wrapping_mul(PAGE_SIZE).wrapping_sub(offset);
        let amount = min_usize(capacity, maxsize);
        iov_iter_advance(i, amount);
        amount as c_long
    }
}

#[inline(always)]
unsafe fn bvec_iter_bvec_impl(
    bvecs: *const bindings::bio_vec,
    iter: &bindings::bvec_iter,
) -> bindings::bio_vec {
    unsafe {
        let base = bvecs.add(iter.bi_idx as usize);
        let mp_len = min_usize(
            ((*base).bv_len).wrapping_sub(iter.bi_offset) as usize,
            iter.bi_size as usize,
        ) as c_uint;
        let mp_offset = (*base).bv_offset.wrapping_add(iter.bi_offset);
        let page_idx = (mp_offset as usize) / PAGE_SIZE;
        let offset = (mp_offset as usize) % PAGE_SIZE;
        let len = min_usize(mp_len as usize, PAGE_SIZE.wrapping_sub(offset)) as c_uint;
        bindings::bio_vec {
            bv_page: (*base).bv_page.add(page_idx),
            bv_len: len,
            bv_offset: offset as c_uint,
        }
    }
}

#[inline(always)]
unsafe fn bvec_iter_advance_single_impl(
    bv: *const bindings::bio_vec,
    iter: &mut bindings::bvec_iter,
    bytes: c_uint,
) {
    unsafe {
        let mut done = iter.bi_offset.wrapping_add(bytes);
        if done == (*bv.add(iter.bi_idx as usize)).bv_len {
            done = 0;
            iter.bi_idx = iter.bi_idx.wrapping_add(1);
        }
        iter.bi_offset = done;
        iter.bi_size = iter.bi_size.wrapping_sub(bytes);
    }
}

unsafe fn iov_iter_extract_bvec_pages_impl(
    i: *mut bindings::iov_iter,
    pages: *mut *mut *mut bindings::page,
    maxsize: usize,
    maxpages: c_uint,
    _extraction_flags: c_uint,
    offset0: *mut usize,
) -> c_long {
    unsafe {
        let mut skip = (*i).iov_offset;
        let mut size = 0usize;
        let mut k = 0usize;
        if iter_nr_segs(i) == 0 {
            return 0;
        }
        if (*i).iov_offset == (*iter_bvec(i)).bv_len as usize {
            (*i).iov_offset = 0;
            set_iter_nr_segs(i, iter_nr_segs(i).wrapping_sub(1));
            set_iter_bvec(i, iter_bvec(i).add(1));
            skip = 0;
        }
        let mut bi = bindings::bvec_iter {
            bi_sector: 0,
            bi_size: maxsize as c_uint,
            bi_idx: 0,
            bi_offset: skip as c_uint,
        };
        let maxpages = want_pages_array(pages, maxsize, skip, maxpages) as c_uint;
        if maxpages == 0 {
            return -ENOMEM;
        }
        while bi.bi_size != 0 && (bi.bi_idx as c_ulong) < iter_nr_segs(i) {
            let bv = bvec_iter_bvec_impl(iter_bvec(i), &bi);
            if k != 0 {
                if bv.bv_offset != 0 {
                    break;
                }
            } else {
                *offset0 = bv.bv_offset as usize;
            }
            core::ptr::write((*pages).add(k), bv.bv_page);
            k = k.wrapping_add(1);
            size = size.wrapping_add(bv.bv_len as usize);
            if k >= maxpages as usize {
                break;
            }
            if (bv.bv_offset as usize).wrapping_add(bv.bv_len as usize) != PAGE_SIZE {
                break;
            }
            bvec_iter_advance_single_impl(iter_bvec(i), &mut bi, bv.bv_len);
        }
        iov_iter_advance(i, size);
        size as c_long
    }
}

unsafe fn iov_iter_extract_kvec_pages_impl(
    i: *mut bindings::iov_iter,
    pages: *mut *mut *mut bindings::page,
    maxsize: usize,
    maxpages: c_uint,
    _extraction_flags: c_uint,
    offset0: *mut usize,
) -> c_long {
    unsafe {
        let mut skip = (*i).iov_offset;
        let mut size;
        loop {
            if iter_nr_segs(i) == 0 {
                return 0;
            }
            size = min_usize(
                maxsize,
                (*iter_kvec(i)).iov_len.wrapping_sub(skip),
            );
            if size != 0 {
                break;
            }
            (*i).iov_offset = 0;
            set_iter_nr_segs(i, iter_nr_segs(i).wrapping_sub(1));
            set_iter_kvec(i, iter_kvec(i).add(1));
            skip = 0;
        }
        let mut kaddr = ((*iter_kvec(i)).iov_base as usize).wrapping_add(skip);
        let offset = kaddr & PAGE_MASK;
        *offset0 = offset;
        let maxpages = want_pages_array(pages, size, offset, maxpages) as c_uint;
        if maxpages == 0 {
            return -ENOMEM;
        }
        let p = *pages;
        kaddr = kaddr.wrapping_sub(offset);
        let mut len = offset.wrapping_add(size);
        let mut k = 0usize;
        while k < maxpages as usize {
            let seg = min_usize(len, PAGE_SIZE);
            let page = if bindings::is_vmalloc_or_module_addr(kaddr as *const c_void) != 0 {
                bindings::vmalloc_to_page(kaddr as *const c_void)
            } else {
                virt_to_page(kaddr as *const c_void)
            };
            core::ptr::write(p.add(k), page);
            len = len.wrapping_sub(seg);
            kaddr = kaddr.wrapping_add(PAGE_SIZE);
            k = k.wrapping_add(1);
        }
        size = min_usize(
            size,
            (maxpages as usize).wrapping_mul(PAGE_SIZE).wrapping_sub(offset),
        );
        iov_iter_advance(i, size);
        size as c_long
    }
}

unsafe fn iov_iter_extract_user_pages_impl(
    i: *mut bindings::iov_iter,
    pages: *mut *mut *mut bindings::page,
    maxsize: usize,
    maxpages: c_uint,
    extraction_flags: c_uint,
    offset0: *mut usize,
) -> c_long {
    unsafe {
        let mut amount = maxsize;
        let mut gup_flags = 0u32;
        if (*i).data_source == (ITER_DEST != 0) {
            gup_flags |= FOLL_WRITE;
        }
        if extraction_flags & ITER_ALLOW_P2PDMA != 0 {
            gup_flags |= FOLL_PCI_P2PDMA;
        }
        if (*i).nofault {
            gup_flags |= FOLL_NOFAULT;
        }
        let will_alloc = (*pages).is_null();
        let addr_full = first_iovec_segment(i, &mut amount) as usize;
        let offset = addr_full % PAGE_SIZE;
        *offset0 = offset;
        let addr = addr_full & !PAGE_MASK;
        let maxpages = want_pages_array(pages, amount, offset, maxpages) as c_uint;
        if maxpages == 0 {
            return -ENOMEM;
        }
        let res = bindings::pin_user_pages_fast(
            addr as c_ulong,
            maxpages as c_int,
            gup_flags,
            *pages,
        );
        if res <= 0 {
            if will_alloc {
                bindings::kvfree((*pages).cast::<c_void>());
                *pages = core::ptr::null_mut();
            }
            return res as c_long;
        }
        let capacity = (res as usize).wrapping_mul(PAGE_SIZE).wrapping_sub(offset);
        amount = min_usize(amount, capacity);
        iov_iter_advance(i, amount);
        amount as c_long
    }
}

/// Extract contiguous pages from an iterator.
///
/// # Safety
///
/// Upstream `iov_iter_extract_pages` iterator/page-array/lifetime contract.
#[no_mangle]
pub unsafe extern "C" fn iov_iter_extract_pages(
    i: *mut bindings::iov_iter,
    pages: *mut *mut *mut bindings::page,
    maxsize: usize,
    maxpages: c_uint,
    extraction_flags: c_uint,
    offset0: *mut usize,
) -> c_long {
    unsafe {
        let amount = min_usize(min_usize(maxsize, iter_count(i)), MAX_RW_COUNT);
        if amount == 0 {
            return 0;
        }
        if user_backed_iter(i) {
            return iov_iter_extract_user_pages_impl(
                i,
                pages,
                amount,
                maxpages,
                extraction_flags,
                offset0,
            );
        }
        if iov_iter_is_kvec(i) {
            return iov_iter_extract_kvec_pages_impl(
                i,
                pages,
                amount,
                maxpages,
                extraction_flags,
                offset0,
            );
        }
        if iov_iter_is_bvec(i) {
            return iov_iter_extract_bvec_pages_impl(
                i,
                pages,
                amount,
                maxpages,
                extraction_flags,
                offset0,
            );
        }
        if iov_iter_is_folioq(i) {
            return iov_iter_extract_folioq_pages_impl(
                i,
                pages,
                amount,
                maxpages,
                extraction_flags,
                offset0,
            );
        }
        if iov_iter_is_xarray(i) {
            return iov_iter_extract_xarray_pages_impl(
                i,
                pages,
                amount,
                maxpages,
                extraction_flags,
                offset0,
            );
        }
    }
    -EFAULT
}

unsafe fn get_contig_folio_len_impl(
    pages: *mut *mut bindings::page,
    num_pages: *mut c_uint,
    left: usize,
    offset: usize,
) -> c_uint {
    unsafe {
        let first = core::ptr::read(pages);
        let folio = page_folio(first);
        let mut contig_sz = min_usize(PAGE_SIZE.wrapping_sub(offset), left);
        let folio_offset = PAGE_SIZE
            .wrapping_mul(folio_page_idx(folio, first))
            .wrapping_add(offset);
        let len = min_usize(folio_size(folio).wrapping_sub(folio_offset), left);
        let mut remaining = left.wrapping_sub(contig_sz);
        let max_pages = div_round_up(offset.wrapping_add(len), PAGE_SIZE) as c_uint;
        let mut i = 1u32;
        while i < max_pages {
            let next = min_usize(PAGE_SIZE, remaining);
            let cur = core::ptr::read(pages.add(i as usize));
            let prev = core::ptr::read(pages.add((i - 1) as usize));
            if page_folio(cur) != folio || cur != prev.add(1) {
                break;
            }
            contig_sz = contig_sz.wrapping_add(next);
            remaining = remaining.wrapping_sub(next);
            i = i.wrapping_add(1);
        }
        *num_pages = i;
        contig_sz as c_uint
    }
}

/// CONFIG_ZONE_DEVICE is inactive in this oracle configuration, making this
/// header inline constant true.
#[inline(always)]
fn zone_device_pages_have_same_pgmap(
    _a: *const bindings::page,
    _b: *const bindings::page,
) -> bool {
    true
}

#[inline(always)]
unsafe fn bvec_set_page_impl(
    bv: *mut bindings::bio_vec,
    page: *mut bindings::page,
    len: c_uint,
    offset: c_uint,
) {
    unsafe {
        (*bv).bv_page = page;
        (*bv).bv_len = len;
        (*bv).bv_offset = offset;
    }
}

/// Extract physically contiguous same-folio ranges as bvecs.
///
/// # Safety
///
/// Upstream `iov_iter_extract_bvecs` contract including the temporary page
/// array overlay in the caller's bvec storage.
#[no_mangle]
pub unsafe extern "C" fn iov_iter_extract_bvecs(
    iter: *mut bindings::iov_iter,
    bv: *mut bindings::bio_vec,
    max_size: usize,
    nr_vecs: *mut u16,
    max_vecs: u16,
    mem_align_mask: c_uint,
    extraction_flags: c_uint,
) -> c_long {
    unsafe {
        let entries_left = max_vecs.wrapping_sub(*nr_vecs);
        let mut i = 0u16;
        // The UBUF/IOVEC anonymous member and KVEC have the same base/len
        // layout as the first iovec entry; iter_iov_addr() deliberately reads
        // through that common layout. iter_iov_len() special-cases UBUF.
        if iter_is_ubuf(iter) || iter_is_iovec(iter) || iov_iter_is_kvec(iter) {
            let start = if iter_is_ubuf(iter) {
                (iter_ubuf(iter) as usize).wrapping_add((*iter).iov_offset)
            } else {
                let v = iter_iov(iter);
                ((*v).iov_base as usize).wrapping_add((*iter).iov_offset)
            };
            let len = if iter_is_ubuf(iter) {
                iter_count(iter)
            } else {
                ((*iter_iov(iter)).iov_len as usize).wrapping_sub((*iter).iov_offset)
            };
            if (((start | len) as usize) as c_uint & mem_align_mask) != 0 {
                return -EINVAL;
            }
        } else if ((iov_iter_alignment(iter) as usize) as c_uint & mem_align_mask) != 0 {
            return -EINVAL;
        }

        // PAGE_PTRS_PER_BVEC is exactly 2. Moving the temporary page-pointer
        // array up by entries_left page slots uses the upper half of the
        // caller's remaining bvec storage without overwriting bvecs as they
        // are emitted from the beginning.
        let mut pages = (bv.add(*nr_vecs as usize) as *mut *mut bindings::page)
            .add(entries_left as usize);
        let mut offset = 0usize;
        let size = iov_iter_extract_pages(
            iter,
            &mut pages,
            max_size,
            entries_left as c_uint,
            extraction_flags,
            &mut offset,
        );
        if size <= 0 {
            return if size != 0 { size } else { -EFAULT };
        }

        let nr_pages = div_round_up(offset.wrapping_add(size as usize), PAGE_SIZE) as u16;
        let mut left = size as usize;
        while left > 0 {
            // Preserve the source's control-flow shape and short-circuit
            // order; the helper is constant true with CONFIG_ZONE_DEVICE off.
            if *nr_vecs > 0
                && !zone_device_pages_have_same_pgmap(
                    (*bv.add((*nr_vecs - 1) as usize)).bv_page,
                    core::ptr::read(pages.add(i as usize)) as *const bindings::page,
                )
            {
                break;
            }
            let mut nr_to_add = 0u32;
            let len = get_contig_folio_len_impl(
                pages.add(i as usize),
                &mut nr_to_add,
                left,
                offset,
            );
            bvec_set_page_impl(
                bv.add(*nr_vecs as usize),
                core::ptr::read(pages.add(i as usize)),
                len,
                offset as c_uint,
            );
            i = i.wrapping_add(nr_to_add as u16);
            *nr_vecs = (*nr_vecs).wrapping_add(1);
            offset = 0;
            left = left.wrapping_sub(len as usize);
        }

        iov_iter_revert(iter, left);
        if user_backed_iter(iter) {
            while i < nr_pages {
                bindings::unpin_user_page(core::ptr::read(pages.add(i as usize)));
                i = i.wrapping_add(1);
            }
        }
        (size as usize).wrapping_sub(left) as c_long
    }
}

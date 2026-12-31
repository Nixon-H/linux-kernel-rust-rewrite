// SPDX-License-Identifier: GPL-2.0-only
//! Iteration engines and copy/zero transfer operations for the genuine
//! `lib/iov_iter.c` Rust port.

use kernel::bindings;
use kernel::ffi::{c_uint, c_ulong, c_void};

use super::iov_iter_machine::*;

/// Upstream iov_step_f shape. User and kernel addresses are both machine
/// pointers at this layer; the step implementation imposes the access class.
type IovStep = unsafe fn(*mut c_void, usize, usize, *mut c_void, *mut c_void) -> usize;

#[inline(always)]
unsafe fn ptr_add(ptr: *mut c_void, n: usize) -> *mut c_void {
    (ptr as usize).wrapping_add(n) as *mut c_void
}

#[inline(always)]
unsafe fn const_ptr_add(ptr: *const c_void, n: usize) -> *const c_void {
    (ptr as usize).wrapping_add(n) as *const c_void
}

// ---------------------------------------------------------------------------
// Step functions.
// ---------------------------------------------------------------------------

unsafe fn copy_to_user_iter(
    iter_to: *mut c_void,
    progress: usize,
    len: usize,
    from: *mut c_void,
    _priv2: *mut c_void,
) -> usize {
    unsafe {
        if __access_ok(iter_to as *const c_void, len as c_ulong) {
            let src = ptr_add(from, progress);
            return raw_copy_to_user(iter_to, src, len);
        }
    }
    len
}

unsafe fn copy_to_user_iter_nofault(
    iter_to: *mut c_void,
    progress: usize,
    len: usize,
    from: *mut c_void,
    _priv2: *mut c_void,
) -> usize {
    unsafe {
        let src = ptr_add(from, progress);
        let res = bindings::copy_to_user_nofault(iter_to, src, len);
        if res < 0 { len } else { res as usize }
    }
}

unsafe fn copy_from_user_iter(
    iter_from: *mut c_void,
    progress: usize,
    len: usize,
    to: *mut c_void,
    _priv2: *mut c_void,
) -> usize {
    unsafe {
        // x86 can_do_masked_user_access() is constant true in this config.
        let src = mask_user_address(iter_from as *const c_void) as *mut c_void;
        let dst = ptr_add(to, progress);
        raw_copy_from_user(dst, src, len)
    }
}

unsafe fn copy_to_user_iter_mc(
    iter_to: *mut c_void,
    progress: usize,
    len: usize,
    from: *mut c_void,
    _priv2: *mut c_void,
) -> usize {
    unsafe {
        if __access_ok(iter_to as *const c_void, len as c_ulong) {
            let src = ptr_add(from, progress);
            return bindings::copy_mc_to_user(iter_to, src, len as c_uint) as usize;
        }
    }
    len
}

unsafe fn memcpy_to_iter_mc(
    iter_to: *mut c_void,
    progress: usize,
    len: usize,
    from: *mut c_void,
    _priv2: *mut c_void,
) -> usize {
    unsafe { bindings::copy_mc_to_kernel(iter_to, const_ptr_add(from, progress), len as c_uint) as usize }
}

unsafe fn memcpy_to_iter(
    iter_to: *mut c_void,
    progress: usize,
    len: usize,
    from: *mut c_void,
    _priv2: *mut c_void,
) -> usize {
    unsafe {
        rep_movsb(iter_to, const_ptr_add(from, progress), len);
    }
    0
}

unsafe fn memcpy_from_iter(
    iter_from: *mut c_void,
    progress: usize,
    len: usize,
    to: *mut c_void,
    _priv2: *mut c_void,
) -> usize {
    unsafe {
        rep_movsb(ptr_add(to, progress), iter_from, len);
    }
    0
}

unsafe fn copy_from_user_iter_nocache(
    iter_from: *mut c_void,
    progress: usize,
    len: usize,
    to: *mut c_void,
    _priv2: *mut c_void,
) -> usize {
    unsafe {
        let src = mask_user_address(iter_from as *const c_void);
        let dst = ptr_add(to, progress);
        stac();
        let ret = bindings::copy_to_nontemporal(dst, src, (len as u32) as usize);
        clac();
        // The upstream x86 inline helper's return type is int: EAX is
        // sign-extended by the caller even though the extern's own prototype
        // uses size_t. Preserve that exact truncation discipline.
        (ret as u32 as i32 as i64) as usize
    }
}

unsafe fn copy_from_user_iter_flushcache(
    iter_from: *mut c_void,
    progress: usize,
    len: usize,
    to: *mut c_void,
    _priv2: *mut c_void,
) -> usize {
    unsafe { bindings::copy_user_flushcache(ptr_add(to, progress), iter_from, len) }
}

unsafe fn memcpy_from_iter_flushcache(
    iter_from: *mut c_void,
    progress: usize,
    len: usize,
    to: *mut c_void,
    _priv2: *mut c_void,
) -> usize {
    unsafe {
        bindings::__memcpy_flushcache(ptr_add(to, progress), iter_from, len);
    }
    0
}

unsafe fn zero_to_user_iter(
    iter_to: *mut c_void,
    _progress: usize,
    len: usize,
    _priv: *mut c_void,
    _priv2: *mut c_void,
) -> usize {
    unsafe { clear_user(iter_to, len) }
}

unsafe fn zero_to_iter(
    iter_to: *mut c_void,
    _progress: usize,
    len: usize,
    _priv: *mut c_void,
    _priv2: *mut c_void,
) -> usize {
    unsafe {
        rep_stosb(iter_to, 0, len);
    }
    0
}

// ---------------------------------------------------------------------------
// Type-specific iteration engines from include/linux/iov_iter.h.
// ---------------------------------------------------------------------------

unsafe fn iterate_ubuf(
    iter: *mut bindings::iov_iter,
    len: usize,
    private: *mut c_void,
    priv2: *mut c_void,
    step: IovStep,
) -> usize {
    unsafe {
        let base = ptr_add(iter_ubuf(iter), (*iter).iov_offset);
        let remain = step(base, 0, len, private, priv2);
        let progress = len.wrapping_sub(remain);
        (*iter).iov_offset = (*iter).iov_offset.wrapping_add(progress);
        set_iter_count(iter, iter_count(iter).wrapping_sub(progress));
        progress
    }
}

unsafe fn iterate_iovec(
    iter: *mut bindings::iov_iter,
    mut len: usize,
    private: *mut c_void,
    priv2: *mut c_void,
    step: IovStep,
) -> usize {
    unsafe {
        let start = iter_iov(iter);
        let mut p = start;
        let mut progress = 0usize;
        let mut skip = (*iter).iov_offset;
        loop {
            let part = min_usize(len, ((*p).iov_len as usize).wrapping_sub(skip));
            if part != 0 {
                let base = ptr_add((*p).iov_base, skip);
                let remain = step(base, progress, part, private, priv2);
                let consumed = part.wrapping_sub(remain);
                progress = progress.wrapping_add(consumed);
                skip = skip.wrapping_add(consumed);
                len = len.wrapping_sub(consumed);
                if skip < (*p).iov_len as usize {
                    break;
                }
            }
            p = p.add(1);
            skip = 0;
            if len == 0 {
                break;
            }
        }
        let advanced = udiv64(
            (p as usize).wrapping_sub(start as usize),
            core::mem::size_of::<bindings::iovec>(),
        );
        set_iter_nr_segs(iter, iter_nr_segs(iter).wrapping_sub(advanced as c_ulong));
        set_iter_iov(iter, p);
        (*iter).iov_offset = skip;
        set_iter_count(iter, iter_count(iter).wrapping_sub(progress));
        progress
    }
}

unsafe fn iterate_kvec(
    iter: *mut bindings::iov_iter,
    mut len: usize,
    private: *mut c_void,
    priv2: *mut c_void,
    step: IovStep,
) -> usize {
    unsafe {
        let start = iter_kvec(iter);
        let mut p = start;
        let mut progress = 0usize;
        let mut skip = (*iter).iov_offset;
        loop {
            let part = min_usize(len, (*p).iov_len.wrapping_sub(skip));
            if part != 0 {
                let base = ptr_add((*p).iov_base, skip);
                let remain = step(base, progress, part, private, priv2);
                let consumed = part.wrapping_sub(remain);
                progress = progress.wrapping_add(consumed);
                skip = skip.wrapping_add(consumed);
                len = len.wrapping_sub(consumed);
                if skip < (*p).iov_len {
                    break;
                }
            }
            p = p.add(1);
            skip = 0;
            if len == 0 {
                break;
            }
        }
        let advanced = udiv64(
            (p as usize).wrapping_sub(start as usize),
            core::mem::size_of::<bindings::kvec>(),
        );
        set_iter_nr_segs(iter, iter_nr_segs(iter).wrapping_sub(advanced as c_ulong));
        set_iter_kvec(iter, p);
        (*iter).iov_offset = skip;
        set_iter_count(iter, iter_count(iter).wrapping_sub(progress));
        progress
    }
}

unsafe fn iterate_bvec(
    iter: *mut bindings::iov_iter,
    mut len: usize,
    private: *mut c_void,
    priv2: *mut c_void,
    step: IovStep,
) -> usize {
    unsafe {
        let start = iter_bvec(iter);
        let mut p = start;
        let mut progress = 0usize;
        let mut skip = (*iter).iov_offset;
        loop {
            let offset = ((*p).bv_offset as usize).wrapping_add(skip);
            let page = (*p).bv_page.add(offset / PAGE_SIZE);
            let kaddr = kmap_local_page(page);
            let part = min3_usize(
                len,
                ((*p).bv_len as usize).wrapping_sub(skip),
                PAGE_SIZE.wrapping_sub(offset % PAGE_SIZE),
            );
            let base = ptr_add(kaddr, offset % PAGE_SIZE);
            let remain = step(base, progress, part, private, priv2);
            kunmap_local(kaddr);
            let consumed = part.wrapping_sub(remain);
            len = len.wrapping_sub(consumed);
            progress = progress.wrapping_add(consumed);
            skip = skip.wrapping_add(consumed);
            if skip >= (*p).bv_len as usize {
                skip = 0;
                p = p.add(1);
            }
            if remain != 0 || len == 0 {
                break;
            }
        }
        let advanced = udiv64(
            (p as usize).wrapping_sub(start as usize),
            core::mem::size_of::<bindings::bio_vec>(),
        );
        set_iter_nr_segs(iter, iter_nr_segs(iter).wrapping_sub(advanced as c_ulong));
        set_iter_bvec(iter, p);
        (*iter).iov_offset = skip;
        set_iter_count(iter, iter_count(iter).wrapping_sub(progress));
        progress
    }
}

unsafe fn iterate_folioq(
    iter: *mut bindings::iov_iter,
    mut len: usize,
    private: *mut c_void,
    priv2: *mut c_void,
    step: IovStep,
) -> usize {
    unsafe {
        let mut folioq = iter_folioq(iter);
        let mut slot = iter_folioq_slot(iter) as c_uint;
        let mut progress = 0usize;
        let mut skip = (*iter).iov_offset;
        if slot == folioq_nr_slots(folioq) {
            folioq = folioq_next(folioq);
            slot = 0;
        }
        loop {
            let folio = folioq_folio(folioq, slot);
            let mut remain = 0usize;
            if folio.is_null() {
                break;
            }
            let fsize = folioq_folio_size(folioq, slot);
            if skip < fsize {
                let base = kmap_local_folio(folio, skip);
                let part = min_usize(len, PAGE_SIZE.wrapping_sub(skip % PAGE_SIZE));
                remain = step(base, progress, part, private, priv2);
                kunmap_local(base);
                let consumed = part.wrapping_sub(remain);
                len = len.wrapping_sub(consumed);
                progress = progress.wrapping_add(consumed);
                skip = skip.wrapping_add(consumed);
            }
            if skip >= fsize {
                skip = 0;
                slot = slot.wrapping_add(1);
                if slot == folioq_nr_slots(folioq) && !folioq_next(folioq).is_null() {
                    folioq = folioq_next(folioq);
                    slot = 0;
                }
            }
            if remain != 0 || len == 0 {
                break;
            }
        }
        set_iter_folioq_slot(iter, slot as u8);
        set_iter_folioq(iter, folioq);
        (*iter).iov_offset = skip;
        set_iter_count(iter, iter_count(iter).wrapping_sub(progress));
        progress
    }
}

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

unsafe fn iterate_xarray_impl(
    iter: *mut bindings::iov_iter,
    mut len: usize,
    private: *mut c_void,
    priv2: *mut c_void,
    step: IovStep,
) -> usize {
    unsafe {
        let mut progress = 0usize;
        let start = (iter_xarray_start(iter) as usize).wrapping_add((*iter).iov_offset);
        let index = (start / PAGE_SIZE) as c_ulong;
        let mut xas = xa_state_init(iter_xarray(iter), index);
        __rcu_read_lock();
        let mut folio = bindings::xas_find(&mut xas, c_ulong::MAX) as *mut bindings::folio;
        'walk: while !folio.is_null() {
            if xas_retry(&mut xas, folio.cast::<c_void>()) {
                folio = xas_next_entry(&mut xas, c_ulong::MAX) as *mut bindings::folio;
                continue;
            }
            if warn_on(xa_is_value(folio as usize)) {
                break;
            }
            // CONFIG_HUGETLB_PAGE is inactive, so folio_test_hugetlb() is
            // constant false in the oracle configuration.
            let pos = start.wrapping_add(progress) as i64;
            let mut offset = offset_in_folio(folio, pos);
            let mut flen = min_usize(folio_size(folio).wrapping_sub(offset), len);
            while flen != 0 {
                let base = kmap_local_folio(folio, offset);
                let part = min_usize(flen, PAGE_SIZE.wrapping_sub(offset % PAGE_SIZE));
                let remain = step(base, progress, part, private, priv2);
                kunmap_local(base);
                let consumed = part.wrapping_sub(remain);
                progress = progress.wrapping_add(consumed);
                len = len.wrapping_sub(consumed);
                if remain != 0 || len == 0 {
                    break 'walk;
                }
                flen = flen.wrapping_sub(consumed);
                offset = offset.wrapping_add(consumed);
            }
            folio = xas_next_entry(&mut xas, c_ulong::MAX) as *mut bindings::folio;
        }
        __rcu_read_unlock();
        (*iter).iov_offset = (*iter).iov_offset.wrapping_add(progress);
        set_iter_count(iter, iter_count(iter).wrapping_sub(progress));
        progress
    }
}

unsafe fn iterate_discard(
    iter: *mut bindings::iov_iter,
    len: usize,
    _priv: *mut c_void,
    _priv2: *mut c_void,
    _step: IovStep,
) -> usize {
    unsafe {
        set_iter_count(iter, iter_count(iter).wrapping_sub(len));
    }
    len
}

/// iterate_and_advance2 for all iterator types.
pub(crate) unsafe fn iterate_and_advance2_impl(
    iter: *mut bindings::iov_iter,
    len: usize,
    private: *mut c_void,
    priv2: *mut c_void,
    ustep: IovStep,
    step: IovStep,
) -> usize {
    unsafe {
        let mut amount = len;
        if iter_count(iter) < amount {
            amount = iter_count(iter);
        }
        if amount == 0 {
            return 0;
        }
        if iter_is_ubuf(iter) {
            return iterate_ubuf(iter, amount, private, priv2, ustep);
        }
        if iter_is_iovec(iter) {
            return iterate_iovec(iter, amount, private, priv2, ustep);
        }
        if iov_iter_is_bvec(iter) {
            return iterate_bvec(iter, amount, private, priv2, step);
        }
        if iov_iter_is_kvec(iter) {
            return iterate_kvec(iter, amount, private, priv2, step);
        }
        if iov_iter_is_folioq(iter) {
            return iterate_folioq(iter, amount, private, priv2, step);
        }
        if iov_iter_is_xarray(iter) {
            return iterate_xarray_impl(iter, amount, private, priv2, step);
        }
        iterate_discard(iter, amount, private, priv2, step)
    }
}

#[inline(always)]
pub(crate) unsafe fn iterate_and_advance_impl(
    iter: *mut bindings::iov_iter,
    len: usize,
    private: *mut c_void,
    ustep: IovStep,
    step: IovStep,
) -> usize {
    unsafe { iterate_and_advance2_impl(iter, len, private, core::ptr::null_mut(), ustep, step) }
}

// ---------------------------------------------------------------------------
// Exported copy/zero APIs.
// ---------------------------------------------------------------------------

/// Copy kernel memory into an iterator.
///
/// # Safety
///
/// Upstream `_copy_to_iter` memory and iterator-direction contract.
#[no_mangle]
pub unsafe extern "C" fn _copy_to_iter(
    addr: *const c_void,
    bytes: usize,
    i: *mut bindings::iov_iter,
) -> usize {
    unsafe {
        if warn_on((*i).data_source) {
            return 0;
        }
        iterate_and_advance_impl(
            i,
            bytes,
            addr as *mut c_void,
            copy_to_user_iter,
            memcpy_to_iter,
        )
    }
}

/// Copy into an iterator with machine-check tolerant source copies.
///
/// # Safety
///
/// Upstream `_copy_mc_to_iter` contract.
#[no_mangle]
pub unsafe extern "C" fn _copy_mc_to_iter(
    addr: *const c_void,
    bytes: usize,
    i: *mut bindings::iov_iter,
) -> usize {
    unsafe {
        if warn_on((*i).data_source) {
            return 0;
        }
        iterate_and_advance_impl(
            i,
            bytes,
            addr as *mut c_void,
            copy_to_user_iter_mc,
            memcpy_to_iter_mc,
        )
    }
}

#[inline(always)]
pub(crate) unsafe fn copy_from_iter_impl(
    addr: *mut c_void,
    bytes: usize,
    i: *mut bindings::iov_iter,
) -> usize {
    unsafe { iterate_and_advance_impl(i, bytes, addr, copy_from_user_iter, memcpy_from_iter) }
}

/// Copy out of an iterator into kernel memory.
///
/// # Safety
///
/// Upstream `_copy_from_iter` memory and iterator-direction contract.
#[no_mangle]
pub unsafe extern "C" fn _copy_from_iter(
    addr: *mut c_void,
    bytes: usize,
    i: *mut bindings::iov_iter,
) -> usize {
    unsafe {
        if warn_on(!(*i).data_source) {
            return 0;
        }
        copy_from_iter_impl(addr, bytes, i)
    }
}

/// Copy out of an iterator using the nontemporal user-copy path.
///
/// # Safety
///
/// Upstream `_copy_from_iter_nocache` contract.
#[no_mangle]
pub unsafe extern "C" fn _copy_from_iter_nocache(
    addr: *mut c_void,
    bytes: usize,
    i: *mut bindings::iov_iter,
) -> usize {
    unsafe {
        if warn_on(!(*i).data_source) {
            return 0;
        }
        iterate_and_advance_impl(
            i,
            bytes,
            addr,
            copy_from_user_iter_nocache,
            memcpy_from_iter,
        )
    }
}

/// Copy out of an iterator while flushing destination memory through cache.
///
/// # Safety
///
/// Upstream `_copy_from_iter_flushcache` contract.
#[no_mangle]
pub unsafe extern "C" fn _copy_from_iter_flushcache(
    addr: *mut c_void,
    bytes: usize,
    i: *mut bindings::iov_iter,
) -> usize {
    unsafe {
        if warn_on(!(*i).data_source) {
            return 0;
        }
        iterate_and_advance_impl(
            i,
            bytes,
            addr,
            copy_from_user_iter_flushcache,
            memcpy_from_iter_flushcache,
        )
    }
}

/// Copy page contents into an iterator.
///
/// # Safety
///
/// The page range and iterator contract are upstream's.
#[no_mangle]
pub unsafe extern "C" fn copy_page_to_iter(
    page: *mut bindings::page,
    offset: usize,
    bytes: usize,
    i: *mut bindings::iov_iter,
) -> usize {
    unsafe {
        let mut res = 0usize;
        let mut left = bytes;
        if !page_copy_sane(page, offset, bytes) {
            return 0;
        }
        if warn_on((*i).data_source) {
            return 0;
        }
        let mut p = page.add(offset / PAGE_SIZE);
        let mut off = offset % PAGE_SIZE;
        loop {
            let kaddr = kmap_local_page(p);
            let n0 = min_usize(left, PAGE_SIZE.wrapping_sub(off));
            let n = _copy_to_iter(ptr_add(kaddr, off), n0, i);
            kunmap_local(kaddr);
            res = res.wrapping_add(n);
            left = left.wrapping_sub(n);
            if left == 0 || n == 0 {
                break;
            }
            off = off.wrapping_add(n);
            if off == PAGE_SIZE {
                p = p.add(1);
                off = 0;
            }
        }
        res
    }
}

/// Copy page contents into an iterator without user-memory faults.
///
/// # Safety
///
/// The page range and iterator contract are upstream's.
#[no_mangle]
pub unsafe extern "C" fn copy_page_to_iter_nofault(
    page: *mut bindings::page,
    offset: c_uint,
    bytes: usize,
    i: *mut bindings::iov_iter,
) -> usize {
    unsafe {
        let mut res = 0usize;
        let mut left = bytes;
        if !page_copy_sane(page, offset as usize, bytes) {
            return 0;
        }
        if warn_on((*i).data_source) {
            return 0;
        }
        let mut p = page.add((offset as usize) / PAGE_SIZE);
        let mut off = (offset as usize) % PAGE_SIZE;
        loop {
            let kaddr = kmap_local_page(p);
            let n0 = min_usize(left, PAGE_SIZE.wrapping_sub(off));
            let n = iterate_and_advance_impl(
                i,
                n0,
                ptr_add(kaddr, off),
                copy_to_user_iter_nofault,
                memcpy_to_iter,
            );
            kunmap_local(kaddr);
            res = res.wrapping_add(n);
            left = left.wrapping_sub(n);
            if left == 0 || n == 0 {
                break;
            }
            off = off.wrapping_add(n);
            if off == PAGE_SIZE {
                p = p.add(1);
                off = 0;
            }
        }
        res
    }
}

/// Copy iterator contents into page memory.
///
/// # Safety
///
/// The page range and iterator contract are upstream's.
#[no_mangle]
pub unsafe extern "C" fn copy_page_from_iter(
    page: *mut bindings::page,
    offset: usize,
    bytes: usize,
    i: *mut bindings::iov_iter,
) -> usize {
    unsafe {
        let mut res = 0usize;
        let mut left = bytes;
        if !page_copy_sane(page, offset, bytes) {
            return 0;
        }
        let mut p = page.add(offset / PAGE_SIZE);
        let mut off = offset % PAGE_SIZE;
        loop {
            let kaddr = kmap_local_page(p);
            let n0 = min_usize(left, PAGE_SIZE.wrapping_sub(off));
            let n = _copy_from_iter(ptr_add(kaddr, off), n0, i);
            kunmap_local(kaddr);
            res = res.wrapping_add(n);
            left = left.wrapping_sub(n);
            if left == 0 || n == 0 {
                break;
            }
            off = off.wrapping_add(n);
            if off == PAGE_SIZE {
                p = p.add(1);
                off = 0;
            }
        }
        res
    }
}

/// Zero bytes into an iterator.
///
/// # Safety
///
/// Upstream `iov_iter_zero` iterator contract.
#[no_mangle]
pub unsafe extern "C" fn iov_iter_zero(bytes: usize, i: *mut bindings::iov_iter) -> usize {
    unsafe {
        iterate_and_advance_impl(
            i,
            bytes,
            core::ptr::null_mut(),
            zero_to_user_iter,
            zero_to_iter,
        )
    }
}

/// Copy from an iterator into a folio with page faults disabled around each
/// per-page segment.
///
/// # Safety
///
/// Upstream `copy_folio_from_iter_atomic` contract.
#[no_mangle]
pub unsafe extern "C" fn copy_folio_from_iter_atomic(
    folio: *mut bindings::folio,
    offset: usize,
    bytes: usize,
    i: *mut bindings::iov_iter,
) -> usize {
    unsafe {
        if !page_copy_sane(folio.cast::<bindings::page>(), offset, bytes) {
            return 0;
        }
        if warn_on(!(*i).data_source) {
            return 0;
        }
        let mut copied = 0usize;
        let mut off = offset;
        loop {
            let to = kmap_local_folio(folio, off);
            let mut n = bytes.wrapping_sub(copied);
            // CONFIG_HIGHMEM and CONFIG_DEBUG_KMAP_LOCAL_FORCE_MAP are both
            // inactive, so folio_test_partial_kmap() is constant false.
            pagefault_disable();
            n = copy_from_iter_impl(to, n, i);
            pagefault_enable();
            kunmap_local(to);
            copied = copied.wrapping_add(n);
            off = off.wrapping_add(n);
            if copied == bytes || n == 0 {
                break;
            }
        }
        copied
    }
}

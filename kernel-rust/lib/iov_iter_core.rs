// SPDX-License-Identifier: GPL-2.0-only
//! Iterator state, navigation, alignment, duplication, and accounting logic
//! for the genuine `lib/iov_iter.c` Rust port.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};

use super::iov_iter_machine::*;

#[inline(always)]
unsafe fn iov_base(iov: *const bindings::iovec) -> *mut c_void {
    unsafe { (*iov).iov_base }
}

#[inline(always)]
unsafe fn iov_len(iov: *const bindings::iovec) -> usize {
    unsafe { (*iov).iov_len as usize }
}

/// fault_in_iov_iter_readable — fault in user-backed iterator contents.
///
/// # Safety
///
/// `i` must be valid iterator storage. User addresses are handled only by the
/// upstream fault-in externs.
#[no_mangle]
pub unsafe extern "C" fn fault_in_iov_iter_readable(
    i: *const bindings::iov_iter,
    size: usize,
) -> usize {
    unsafe {
        if iter_is_ubuf(i) {
            let mut n = min_usize(size, iter_count(i));
            let addr = (iter_ubuf(i) as usize).wrapping_add((*i).iov_offset) as *const u8;
            n = n.wrapping_sub(bindings::fault_in_readable(addr, n));
            return size.wrapping_sub(n);
        }
        if iter_is_iovec(i) {
            let mut count = min_usize(size, iter_count(i));
            let mut size_left = size.wrapping_sub(count);
            let mut p = iter_iov(i);
            let mut skip = (*i).iov_offset;
            while count != 0 {
                let len = min_usize(count, iov_len(p).wrapping_sub(skip));
                if len != 0 {
                    let addr = (iov_base(p) as usize).wrapping_add(skip) as *const u8;
                    let ret = bindings::fault_in_readable(addr, len);
                    count = count.wrapping_sub(len.wrapping_sub(ret));
                    if ret != 0 {
                        break;
                    }
                }
                p = p.add(1);
                skip = 0;
            }
            size_left = size_left.wrapping_add(count);
            return size_left;
        }
    }
    0
}

/// fault_in_iov_iter_writeable — safe-write fault-in for user-backed iters.
///
/// # Safety
///
/// Same upstream iterator contract as `fault_in_iov_iter_readable`.
#[no_mangle]
pub unsafe extern "C" fn fault_in_iov_iter_writeable(
    i: *const bindings::iov_iter,
    size: usize,
) -> usize {
    unsafe {
        if iter_is_ubuf(i) {
            let mut n = min_usize(size, iter_count(i));
            let addr = (iter_ubuf(i) as usize).wrapping_add((*i).iov_offset) as *const u8;
            n = n.wrapping_sub(bindings::fault_in_safe_writeable(addr, n));
            return size.wrapping_sub(n);
        }
        if iter_is_iovec(i) {
            let mut count = min_usize(size, iter_count(i));
            let mut size_left = size.wrapping_sub(count);
            let mut p = iter_iov(i);
            let mut skip = (*i).iov_offset;
            while count != 0 {
                let len = min_usize(count, iov_len(p).wrapping_sub(skip));
                if len != 0 {
                    let addr = (iov_base(p) as usize).wrapping_add(skip) as *const u8;
                    let ret = bindings::fault_in_safe_writeable(addr, len);
                    count = count.wrapping_sub(len.wrapping_sub(ret));
                    if ret != 0 {
                        break;
                    }
                }
                p = p.add(1);
                skip = 0;
            }
            size_left = size_left.wrapping_add(count);
            return size_left;
        }
    }
    0
}

/// Initialize an ITER_IOVEC iterator.
///
/// # Safety
///
/// `i` must be writable iterator storage and `iov` must satisfy the upstream
/// segment-array contract.
#[no_mangle]
pub unsafe extern "C" fn iov_iter_init(
    i: *mut bindings::iov_iter,
    direction: c_uint,
    iov: *const bindings::iovec,
    nr_segs: c_ulong,
    count: usize,
) {
    unsafe {
        zero_iter_storage(i);
        (*i).iter_type = ITER_IOVEC;
        (*i).data_source = direction != 0;
        set_iter_iov(i, iov);
        set_iter_count(i, count);
        set_iter_nr_segs(i, nr_segs);
    }
}

/// Initialize an ITER_KVEC iterator.
///
/// # Safety
///
/// `i` must be writable iterator storage and `kvec` must satisfy the upstream
/// segment-array contract.
#[no_mangle]
pub unsafe extern "C" fn iov_iter_kvec(
    i: *mut bindings::iov_iter,
    direction: c_uint,
    kvec: *const bindings::kvec,
    nr_segs: c_ulong,
    count: usize,
) {
    unsafe {
        zero_iter_storage(i);
        (*i).iter_type = ITER_KVEC;
        (*i).data_source = direction != 0;
        set_iter_kvec(i, kvec);
        set_iter_count(i, count);
        set_iter_nr_segs(i, nr_segs);
    }
}

/// Initialize an ITER_BVEC iterator.
///
/// # Safety
///
/// `i` must be writable iterator storage and `bvec` valid for `nr_segs`.
#[no_mangle]
pub unsafe extern "C" fn iov_iter_bvec(
    i: *mut bindings::iov_iter,
    direction: c_uint,
    bvec: *const bindings::bio_vec,
    nr_segs: c_ulong,
    count: usize,
) {
    unsafe {
        zero_iter_storage(i);
        (*i).iter_type = ITER_BVEC;
        (*i).data_source = direction != 0;
        set_iter_bvec(i, bvec);
        set_iter_count(i, count);
        set_iter_nr_segs(i, nr_segs);
    }
}

/// Initialize an ITER_FOLIOQ iterator.
///
/// # Safety
///
/// The folio queue and slot/offset range must satisfy upstream's contract.
#[no_mangle]
pub unsafe extern "C" fn iov_iter_folio_queue(
    i: *mut bindings::iov_iter,
    direction: c_uint,
    folioq: *const bindings::folio_queue,
    first_slot: c_uint,
    offset: c_uint,
    count: usize,
) {
    if direction & !1 != 0 {
        unsafe { bug() }
    }
    unsafe {
        zero_iter_storage(i);
        (*i).iter_type = ITER_FOLIOQ;
        (*i).data_source = direction != 0;
        (*i).iov_offset = offset as usize;
        set_iter_folioq(i, folioq);
        set_iter_count(i, count);
        set_iter_folioq_slot(i, first_slot as u8);
    }
}

/// Initialize an ITER_XARRAY iterator.
///
/// # Safety
///
/// The xarray and page retention contract is upstream's caller contract.
#[no_mangle]
pub unsafe extern "C" fn iov_iter_xarray(
    i: *mut bindings::iov_iter,
    direction: c_uint,
    xarray: *mut bindings::xarray,
    start: i64,
    count: usize,
) {
    if direction & !1 != 0 {
        unsafe { bug() }
    }
    unsafe {
        zero_iter_storage(i);
        (*i).iter_type = ITER_XARRAY;
        (*i).data_source = direction != 0;
        set_iter_xarray(i, xarray);
        set_iter_xarray_start(i, start);
        set_iter_count(i, count);
    }
}

/// Initialize an ITER_DISCARD iterator.
///
/// # Safety
///
/// `i` must be writable iterator storage.
#[no_mangle]
pub unsafe extern "C" fn iov_iter_discard(
    i: *mut bindings::iov_iter,
    direction: c_uint,
    count: usize,
) {
    if direction != READ {
        unsafe { bug() }
    }
    unsafe {
        zero_iter_storage(i);
        (*i).iter_type = ITER_DISCARD;
        (*i).data_source = false;
        set_iter_count(i, count);
    }
}

#[inline(always)]
fn min_int(a: c_int, b: c_int) -> c_int {
    if a < b { a } else { b }
}

#[inline(always)]
unsafe fn ptr_diff_elems(new: *const c_void, old: *const c_void, elem: usize) -> usize {
    udiv64(
        (new as usize).wrapping_sub(old as usize),
        elem,
    )
}

unsafe fn iov_iter_iovec_advance_impl(i: *mut bindings::iov_iter, mut size: usize) {
    unsafe {
        if iter_count(i) == 0 {
            return;
        }
        set_iter_count(i, iter_count(i).wrapping_sub(size));
        size = size.wrapping_add((*i).iov_offset);
        let start = iter_iov(i);
        let mut p = start;
        let end = start.wrapping_add(iter_nr_segs(i) as usize);
        while (p as usize) < (end as usize) {
            if size < iov_len(p) {
                break;
            }
            size = size.wrapping_sub(iov_len(p));
            p = p.add(1);
        }
        (*i).iov_offset = size;
        let advanced = ptr_diff_elems(p.cast::<c_void>(), start.cast::<c_void>(), 16);
        set_iter_nr_segs(i, iter_nr_segs(i).wrapping_sub(advanced as c_ulong));
        set_iter_iov(i, p);
    }
}

unsafe fn iov_iter_bvec_advance_impl(i: *mut bindings::iov_iter, mut size: usize) {
    unsafe {
        if iter_count(i) == 0 {
            return;
        }
        set_iter_count(i, iter_count(i).wrapping_sub(size));
        size = size.wrapping_add((*i).iov_offset);
        let start = iter_bvec(i);
        let mut p = start;
        let end = start.wrapping_add(iter_nr_segs(i) as usize);
        while (p as usize) < (end as usize) {
            if size < (*p).bv_len as usize {
                break;
            }
            size = size.wrapping_sub((*p).bv_len as usize);
            p = p.add(1);
        }
        (*i).iov_offset = size;
        let advanced = ptr_diff_elems(p.cast::<c_void>(), start.cast::<c_void>(), 16);
        set_iter_nr_segs(i, iter_nr_segs(i).wrapping_sub(advanced as c_ulong));
        set_iter_bvec(i, p);
    }
}

unsafe fn iov_iter_folioq_advance_impl(i: *mut bindings::iov_iter, mut size: usize) {
    unsafe {
        let mut folioq = iter_folioq(i);
        let mut slot = iter_folioq_slot(i) as c_uint;
        if iter_count(i) == 0 {
            return;
        }
        set_iter_count(i, iter_count(i).wrapping_sub(size));
        if slot >= folioq_nr_slots(folioq) {
            folioq = folioq_next(folioq);
            slot = 0;
        }
        size = size.wrapping_add((*i).iov_offset);
        loop {
            let fsize = folioq_folio_size(folioq, slot);
            if size < fsize {
                break;
            }
            size = size.wrapping_sub(fsize);
            slot = slot.wrapping_add(1);
            if slot >= folioq_nr_slots(folioq) && !folioq_next(folioq).is_null() {
                folioq = folioq_next(folioq);
                slot = 0;
            }
            if size == 0 {
                break;
            }
        }
        (*i).iov_offset = size;
        set_iter_folioq_slot(i, slot as u8);
        set_iter_folioq(i, folioq);
    }
}

/// Advance an iterator by up to `size` bytes.
///
/// # Safety
///
/// `i` must be valid mutable iterator storage.
#[no_mangle]
pub unsafe extern "C" fn iov_iter_advance(i: *mut bindings::iov_iter, size: usize) {
    unsafe {
        let mut amount = size;
        if iter_count(i) < amount {
            amount = iter_count(i);
        }
        if iter_is_ubuf(i) || iov_iter_is_xarray(i) {
            (*i).iov_offset = (*i).iov_offset.wrapping_add(amount);
            set_iter_count(i, iter_count(i).wrapping_sub(amount));
        } else if iter_is_iovec(i) || iov_iter_is_kvec(i) {
            iov_iter_iovec_advance_impl(i, amount);
        } else if iov_iter_is_bvec(i) {
            iov_iter_bvec_advance_impl(i, amount);
        } else if iov_iter_is_folioq(i) {
            iov_iter_folioq_advance_impl(i, amount);
        } else if iov_iter_is_discard(i) {
            set_iter_count(i, iter_count(i).wrapping_sub(amount));
        }
    }
}

unsafe fn iov_iter_folioq_revert_impl(i: *mut bindings::iov_iter, mut unroll: usize) {
    unsafe {
        let mut folioq = iter_folioq(i);
        let mut slot = iter_folioq_slot(i) as c_uint;
        loop {
            if slot == 0 {
                folioq = folioq_prev(folioq);
                slot = folioq_nr_slots(folioq);
            }
            slot = slot.wrapping_sub(1);
            let fsize = folioq_folio_size(folioq, slot);
            if unroll <= fsize {
                (*i).iov_offset = fsize.wrapping_sub(unroll);
                break;
            }
            unroll = unroll.wrapping_sub(fsize);
        }
        set_iter_folioq_slot(i, slot as u8);
        set_iter_folioq(i, folioq);
    }
}

/// Revert an iterator by `unroll` bytes.
///
/// # Safety
///
/// The caller must satisfy upstream's rewind-range contract.
#[no_mangle]
pub unsafe extern "C" fn iov_iter_revert(i: *mut bindings::iov_iter, unroll: usize) {
    if unroll == 0 {
        return;
    }
    if warn_on(unroll > MAX_RW_COUNT) {
        return;
    }
    unsafe {
        set_iter_count(i, iter_count(i).wrapping_add(unroll));
        if iov_iter_is_discard(i) {
            return;
        }
        let mut left = unroll;
        if left <= (*i).iov_offset {
            (*i).iov_offset = (*i).iov_offset.wrapping_sub(left);
            return;
        }
        left = left.wrapping_sub((*i).iov_offset);
        if iov_iter_is_xarray(i) || iter_is_ubuf(i) {
            bug();
        } else if iov_iter_is_bvec(i) {
            let mut bvec = iter_bvec(i);
            loop {
                bvec = bvec.sub(1);
                let n = (*bvec).bv_len as usize;
                set_iter_nr_segs(i, iter_nr_segs(i).wrapping_add(1));
                if left <= n {
                    set_iter_bvec(i, bvec);
                    (*i).iov_offset = n.wrapping_sub(left);
                    return;
                }
                left = left.wrapping_sub(n);
            }
        } else if iov_iter_is_folioq(i) {
            (*i).iov_offset = 0;
            iov_iter_folioq_revert_impl(i, left);
        } else {
            let mut iov = iter_iov(i);
            loop {
                iov = iov.sub(1);
                let n = iov_len(iov);
                set_iter_nr_segs(i, iter_nr_segs(i).wrapping_add(1));
                if left <= n {
                    set_iter_iov(i, iov);
                    (*i).iov_offset = n.wrapping_sub(left);
                    return;
                }
                left = left.wrapping_sub(n);
            }
        }
    }
}

/// Return the count of just the current segment.
///
/// # Safety
///
/// `i` must be valid iterator storage.
#[no_mangle]
pub unsafe extern "C" fn iov_iter_single_seg_count(i: *const bindings::iov_iter) -> usize {
    unsafe {
        if iter_nr_segs(i) > 1 {
            if iter_is_iovec(i) || iov_iter_is_kvec(i) {
                return min_usize(
                    iter_count(i),
                    iov_len(iter_iov(i)).wrapping_sub((*i).iov_offset),
                );
            }
            if iov_iter_is_bvec(i) {
                return min_usize(
                    iter_count(i),
                    ((*iter_bvec(i)).bv_len as usize).wrapping_sub((*i).iov_offset),
                );
            }
        }
        if iov_iter_is_folioq(i) {
            return if iter_count(i) == 0 {
                0
            } else {
                min_usize(
                    folioq_folio_size(iter_folioq(i), iter_folioq_slot(i) as c_uint),
                    iter_count(i),
                )
            };
        }
        iter_count(i)
    }
}

unsafe fn iov_iter_alignment_iovec_impl(i: *const bindings::iov_iter) -> c_ulong {
    unsafe {
        let mut iov = iter_iov(i);
        let mut res = 0usize;
        let mut size = iter_count(i);
        let mut skip = (*i).iov_offset;
        loop {
            let mut len = iov_len(iov).wrapping_sub(skip);
            if len != 0 {
                res |= (iov_base(iov) as usize).wrapping_add(skip);
                if len > size {
                    len = size;
                }
                res |= len;
                size = size.wrapping_sub(len);
            }
            iov = iov.add(1);
            skip = 0;
            if size == 0 {
                break;
            }
        }
        res as c_ulong
    }
}

unsafe fn iov_iter_alignment_bvec_impl(i: *const bindings::iov_iter) -> c_ulong {
    unsafe {
        let mut bvec = iter_bvec(i);
        let mut res = 0u32;
        let mut size = iter_count(i);
        let mut skip = (*i).iov_offset as u32;
        loop {
            let mut len = ((*bvec).bv_len).wrapping_sub(skip) as usize;
            res |= ((*bvec).bv_offset.wrapping_add(skip)) as u32;
            if len > size {
                len = size;
            }
            res |= len as u32;
            bvec = bvec.add(1);
            size = size.wrapping_sub(len);
            skip = 0;
            if size == 0 {
                break;
            }
        }
        res as c_ulong
    }
}

/// Calculate the combined memory/length alignment of an iterator.
///
/// # Safety
///
/// `i` must be valid iterator storage.
#[no_mangle]
pub unsafe extern "C" fn iov_iter_alignment(i: *const bindings::iov_iter) -> c_ulong {
    unsafe {
        if iter_is_ubuf(i) {
            let size = iter_count(i);
            if size != 0 {
                return (((iter_ubuf(i) as usize).wrapping_add((*i).iov_offset)) | size) as c_ulong;
            }
            return 0;
        }
        if iter_count(i) == 0 {
            return 0;
        }
        if iter_is_iovec(i) || iov_iter_is_kvec(i) {
            return iov_iter_alignment_iovec_impl(i);
        }
        if iov_iter_is_bvec(i) {
            return iov_iter_alignment_bvec_impl(i);
        }
        if iov_iter_is_folioq(i) {
            return ((*i).iov_offset | iter_count(i)) as c_ulong;
        }
        if iov_iter_is_xarray(i) {
            let pos = (iter_xarray_start(i) as usize).wrapping_add((*i).iov_offset);
            return (pos | iter_count(i)) as c_ulong;
        }
    }
    0
}

/// Calculate gap alignment for an ITER_IOVEC iterator.
///
/// # Safety
///
/// `i` must be valid iterator storage.
#[no_mangle]
pub unsafe extern "C" fn iov_iter_gap_alignment(i: *const bindings::iov_iter) -> c_ulong {
    unsafe {
        let mut res = 0usize;
        let mut v = 0usize;
        let mut size = iter_count(i);
        if iter_is_ubuf(i) {
            return 0;
        }
        if warn_on(!iter_is_iovec(i)) {
            return 0xffff_ffffu32 as c_ulong;
        }
        let nr = iter_nr_segs(i);
        let mut k = 0usize;
        while (k as c_ulong) < nr {
            let iov = iter_iov(i).add(k);
            let len = iov_len(iov);
            if len != 0 {
                let base = iov_base(iov) as usize;
                if v != 0 {
                    res |= base | v;
                }
                v = base.wrapping_add(len);
                if size <= len {
                    break;
                }
                size = size.wrapping_sub(len);
            }
            k = k.wrapping_add(1);
        }
        res as c_ulong
    }
}

unsafe fn iov_npages_impl(i: *const bindings::iov_iter, maxpages: c_int) -> c_int {
    unsafe {
        let mut skip = (*i).iov_offset;
        let mut size = iter_count(i);
        let mut p = iter_iov(i);
        let mut npages = 0i32;
        while size != 0 {
            let addr = (iov_base(p) as usize).wrapping_add(skip);
            let offs = offset_in_page_addr(addr) as c_uint;
            let len = min_usize(iov_len(p).wrapping_sub(skip), size);
            if len != 0 {
                size = size.wrapping_sub(len);
                let add = div_round_up((offs as usize).wrapping_add(len), PAGE_SIZE) as i32;
                npages = npages.wrapping_add(add);
                if npages > maxpages {
                    return maxpages;
                }
            }
            skip = 0;
            p = p.add(1);
        }
        npages
    }
}

unsafe fn bvec_npages_impl(i: *const bindings::iov_iter, maxpages: c_int) -> c_int {
    unsafe {
        let mut skip = (*i).iov_offset;
        let mut size = iter_count(i);
        let mut p = iter_bvec(i);
        let mut npages = 0i32;
        while size != 0 {
            let offs = ((*p).bv_offset as usize).wrapping_add(skip) % PAGE_SIZE;
            let len = min_usize(((*p).bv_len as usize).wrapping_sub(skip), size);
            size = size.wrapping_sub(len);
            let add = div_round_up(offs.wrapping_add(len), PAGE_SIZE) as i32;
            npages = npages.wrapping_add(add);
            if npages > maxpages {
                return maxpages;
            }
            skip = 0;
            p = p.add(1);
        }
        npages
    }
}

/// Count pages spanned by an iterator.
///
/// # Safety
///
/// `i` must be valid iterator storage.
#[no_mangle]
pub unsafe extern "C" fn iov_iter_npages(i: *const bindings::iov_iter, maxpages: c_int) -> c_int {
    unsafe {
        if iter_count(i) == 0 {
            return 0;
        }
        if iter_is_ubuf(i) {
            let addr = (iter_ubuf(i) as usize).wrapping_add((*i).iov_offset);
            let offs = offset_in_page_addr(addr);
            let npages = div_round_up(offs.wrapping_add(iter_count(i)), PAGE_SIZE) as c_int;
            return min_int(npages, maxpages);
        }
        if iter_is_iovec(i) || iov_iter_is_kvec(i) {
            return iov_npages_impl(i, maxpages);
        }
        if iov_iter_is_bvec(i) {
            return bvec_npages_impl(i, maxpages);
        }
        if iov_iter_is_folioq(i) {
            let offset = (*i).iov_offset % PAGE_SIZE;
            let npages = div_round_up(offset.wrapping_add(iter_count(i)), PAGE_SIZE) as c_int;
            return min_int(npages, maxpages);
        }
        if iov_iter_is_xarray(i) {
            let pos = (iter_xarray_start(i) as usize).wrapping_add((*i).iov_offset);
            let offset = pos % PAGE_SIZE;
            let npages = div_round_up(offset.wrapping_add(iter_count(i)), PAGE_SIZE) as c_int;
            return min_int(npages, maxpages);
        }
    }
    0
}

/// Duplicate a bvec/iovec/kvec-backed iterator's segment array.
///
/// # Safety
///
/// Both objects must be valid iterator storage; `old` is read exactly once as
/// upstream does.
#[no_mangle]
pub unsafe extern "C" fn dup_iter(
    new: *mut bindings::iov_iter,
    old: *const bindings::iov_iter,
    flags: bindings::gfp_t,
) -> *const c_void {
    unsafe {
        rep_movsb(
            new.cast::<c_void>(),
            old.cast::<c_void>(),
            core::mem::size_of::<bindings::iov_iter>(),
        );
        if iov_iter_is_bvec(new) {
            let p = bindings::kmemdup_array(
                iter_bvec(new).cast::<c_void>(),
                iter_nr_segs(new) as usize,
                core::mem::size_of::<bindings::bio_vec>(),
                flags,
            ) as *const bindings::bio_vec;
            set_iter_bvec(new, p);
            return p.cast::<c_void>();
        }
        if iov_iter_is_kvec(new) || iter_is_iovec(new) {
            let p = bindings::kmemdup_array(
                iter_iov(new).cast::<c_void>(),
                iter_nr_segs(new) as usize,
                core::mem::size_of::<bindings::iovec>(),
                flags,
            ) as *const bindings::iovec;
            set_iter_iov(new, p);
            return p.cast::<c_void>();
        }
    }
    core::ptr::null()
}

/// Restore iterator position from iov_iter_state.
///
/// # Safety
///
/// `i` and `state` must be valid storage and the state must belong to this
/// iterator type under upstream's contract.
#[no_mangle]
pub unsafe extern "C" fn iov_iter_restore(
    i: *mut bindings::iov_iter,
    state: *mut bindings::iov_iter_state,
) {
    unsafe {
        let bad_nonvec = !iov_iter_is_bvec(i) && !iter_is_iovec(i) && !iter_is_ubuf(i);
        if warn_on(bad_nonvec) && !iov_iter_is_kvec(i) {
            return;
        }
        (*i).iov_offset = (*state).iov_offset;
        set_iter_count(i, (*state).count);
        if iter_is_ubuf(i) {
            return;
        }
        let diff = (*state).nr_segs.wrapping_sub(iter_nr_segs(i)) as usize;
        if iov_iter_is_bvec(i) {
            set_iter_bvec(i, iter_bvec(i).wrapping_sub(diff));
        } else {
            set_iter_iov(i, iter_iov(i).wrapping_sub(diff));
        }
        set_iter_nr_segs(i, (*state).nr_segs);
    }
}

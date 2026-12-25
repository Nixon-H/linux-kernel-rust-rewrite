// SPDX-License-Identifier: GPL-2.0-only
//!
//! Pure-Rust migration of `lib/iov_iter.c` (Linux 7.3.7).
//!
//! Implements the complete I/O iterator core: the iterate-and-advance engine over
//! all seven iterator types (UBUF/IOVEC/KVEC/BVEC/FOLIOQ/XARRAY/DISCARD), copy in/out
//! variants (usercopy with access_ok speculation control, machine-check-tolerant,
//! nocache and flushcache forms), fault-in prefaulting, page/folio copy helpers,
//! zeroing, advance/revert cursor arithmetic, alignment queries, get_pages pinning,
//! scatterlist extraction, and pipe-splice extraction. Primitive-only helpers expose
//! exact macro/static-inline expansions (kmap_local/kunmap, access_ok and raw usercopy
//! primitives, instrumented-copy hooks, folio/xarray/pipe primitives, speculation
//! barriers, and usercopy self-test hooks). There is no C implementation fallback,
//! no C export shim, and no module metadata.
//!
//! Iterator invariants preserved exactly (see include/linux/uio.h and
//! include/linux/iov_iter.h):
//! - the cursor is (backing pointer, nr_segs, iov_offset, count) with iov_offset
//!   measuring consumption inside the current segment;
//! - iterate-and-advance clamps len to count, presents segments in order, applies
//!   per-segment partial consumption (`remain` short-counts terminate the walk),
//!   and writes back the advanced cursor before returning bytes processed;
//! - FOLIOQ iterators transparently follow the folio_queue ->next chain;
//! - XARRAY iterators pin no pages: they kmap_local per-folio under rcu_read_lock
//!   using an xa_state walk keyed by xarray_start + iov_offset.
#![allow(non_snake_case)]

use core::ffi::{c_int, c_long, c_uint, c_ulong, c_ushort, c_void};
use kernel::prelude::*;

use kernel::bindings;

// ---------------------------------------------------------------------------
// Step function types — exact iov_step_f / iov_ustep_f signatures.
// `iter_base`/`progress`/`len`/`priv`/`priv2`; returns bytes NOT processed.
// ---------------------------------------------------------------------------
type IovStepF = unsafe extern "C" fn(*mut c_void, usize, usize, *mut c_void, *mut c_void) -> usize;
type IovUstepF = unsafe extern "C" fn(*mut c_void, usize, usize, *mut c_void, *mut c_void) -> usize;

// Primitive-only helpers: macros, static inlines, and arch usercopy primitives.
#[allow(improper_ctypes)]
extern "C" {
    // ---- kmap primitives ----
    fn rust_helper_iov_kmap_local_page(page: *mut bindings::page) -> *mut c_void;
    fn rust_helper_iov_kmap_local_folio(folio: *mut bindings::folio, offset: usize) -> *mut c_void;
    fn rust_helper_iov_kunmap_local(addr: *mut c_void);
    // ---- usercopy primitives (exact upstream usercopy.c-call expansions) ----
    fn rust_helper_iov_access_ok(addr: *const c_void, len: usize) -> bool;
    fn rust_helper_iov_raw_copy_to_user(to: *mut c_void, from: *const c_void, n: usize) -> usize;
    fn rust_helper_iov_raw_copy_from_user(to: *mut c_void, from: *const c_void, n: usize) -> usize;
    fn rust_helper_iov_copy_to_user_nofault(to: *mut c_void, from: *const c_void, n: usize) -> c_long;
    fn rust_helper_iov_should_fail_usercopy() -> bool;
    fn rust_helper_iov_can_do_masked_user_access() -> bool;
    fn rust_helper_iov_mask_user_address(addr: *mut c_void) -> *mut c_void;
    fn rust_helper_iov_barrier_nospec();
    fn rust_helper_iov_instrument_copy_to_user(to: *mut c_void, from: *const c_void, len: usize);
    fn rust_helper_iov_instrument_copy_from_user_before(to: *mut c_void, from: *const c_void, len: usize);
    fn rust_helper_iov_instrument_copy_from_user_after(to: *mut c_void, from: *const c_void, len: usize, res: usize);
    fn rust_helper_iov_might_fault();
    // ---- struct iov_iter union-member accessors (primitive field reads) ----
    fn rust_helper_iov_iter_ubuf(i: *mut bindings::iov_iter) -> *mut c_void;
    fn rust_helper_iov_iter_set_ubuf(i: *mut bindings::iov_iter, v: *mut c_void);
    fn rust_helper_iov_iter_iov(i: *mut bindings::iov_iter) -> *const bindings::iovec;
    fn rust_helper_iov_iter_set_iov(i: *mut bindings::iov_iter, v: *const bindings::iovec);
    fn rust_helper_iov_iter_kvec(i: *mut bindings::iov_iter) -> *const bindings::kvec;
    fn rust_helper_iov_iter_set_kvec(i: *mut bindings::iov_iter, v: *const bindings::kvec);
    fn rust_helper_iov_iter_bvec(i: *mut bindings::iov_iter) -> *const bindings::bio_vec;
    fn rust_helper_iov_iter_set_bvec(i: *mut bindings::iov_iter, v: *const bindings::bio_vec);
    fn rust_helper_iov_iter_folioq(i: *mut bindings::iov_iter) -> *const bindings::folio_queue;
    fn rust_helper_iov_iter_set_folioq(i: *mut bindings::iov_iter, v: *const bindings::folio_queue);
    fn rust_helper_iov_iter_xarray(i: *mut bindings::iov_iter) -> *mut bindings::xarray;
    fn rust_helper_iov_iter_set_xarray(i: *mut bindings::iov_iter, v: *mut bindings::xarray);
    fn rust_helper_iov_iter_xarray_start(i: *mut bindings::iov_iter) -> c_long;
    fn rust_helper_iov_iter_set_xarray_start(i: *mut bindings::iov_iter, v: c_long);
    fn rust_helper_iov_iter_nr_segs(i: *mut bindings::iov_iter) -> c_ulong;
    fn rust_helper_iov_iter_set_nr_segs(i: *mut bindings::iov_iter, v: c_ulong);
    fn rust_helper_iov_iter_count(i: *const bindings::iov_iter) -> usize;
    fn rust_helper_iov_iter_set_count(i: *mut bindings::iov_iter, v: usize);
    fn rust_helper_iov_iter_folioq_slot(i: *mut bindings::iov_iter) -> c_ulong;
    fn rust_helper_iov_iter_set_folioq_slot(i: *mut bindings::iov_iter, v: c_ulong);
    // ---- folio_queue primitives ----
    fn rust_helper_iov_folioq_nr_slots(folioq: *const bindings::folio_queue) -> c_uint;
    fn rust_helper_iov_folioq_next(folioq: *const bindings::folio_queue) -> *const bindings::folio_queue;
    fn rust_helper_iov_folioq_folio(folioq: *const bindings::folio_queue, slot: c_uint) -> *mut bindings::folio;
    fn rust_helper_iov_folioq_folio_size(folioq: *const bindings::folio_queue, slot: c_uint) -> usize;
    // ---- folio/xarray primitives ----
    fn rust_helper_iov_folio_size(folio: *mut bindings::folio) -> usize;
    fn rust_helper_iov_folio_test_hugetlb(folio: *mut bindings::folio) -> bool;
    fn rust_helper_iov_xa_is_value(entry: *mut c_void) -> bool;
    // ---- generic primitives ----
    fn rust_helper_iov_rcu_read_lock();
    fn rust_helper_iov_rcu_read_unlock();
    fn rust_helper_iov_page_size() -> usize;
}

const ITER_UBUF: u8 = 0;
const ITER_IOVEC: u8 = 1;
const ITER_BVEC: u8 = 2;
const ITER_KVEC: u8 = 3;
const ITER_FOLIOQ: u8 = 4;
const ITER_XARRAY: u8 = 5;
const ITER_DISCARD: u8 = 6;

#[inline(always)]
unsafe fn iov_iter_is_bvec(i: *const bindings::iov_iter) -> bool {
    unsafe { (*i).iter_type == ITER_BVEC }
}
#[inline(always)]
unsafe fn iov_iter_is_kvec(i: *const bindings::iov_iter) -> bool {
    unsafe { (*i).iter_type == ITER_KVEC }
}
#[inline(always)]
unsafe fn iov_iter_is_folioq(i: *const bindings::iov_iter) -> bool {
    unsafe { (*i).iter_type == ITER_FOLIOQ }
}
#[inline(always)]
unsafe fn iov_iter_is_xarray(i: *const bindings::iov_iter) -> bool {
    unsafe { (*i).iter_type == ITER_XARRAY }
}
#[inline(always)]
unsafe fn iter_is_ubuf(i: *const bindings::iov_iter) -> bool {
    unsafe { (*i).iter_type == ITER_UBUF }
}
#[inline(always)]
unsafe fn iter_is_iovec(i: *const bindings::iov_iter) -> bool {
    unsafe { (*i).iter_type == ITER_IOVEC }
}

// ---------------------------------------------------------------------------
// iterate engines — exact replication of include/linux/iov_iter.h inlines.
// ---------------------------------------------------------------------------

/// `iterate_ubuf` — single user segment.
#[inline(always)]
unsafe fn iterate_ubuf(
    iter: *mut bindings::iov_iter,
    len: usize,
    priv_: *mut c_void,
    priv2: *mut c_void,
    step: IovUstepF,
) -> usize {
    unsafe {
        let base = rust_helper_iov_iter_ubuf(iter);
        let remain = step(
            (base as *mut u8).add((*iter).iov_offset) as *mut c_void,
            0,
            len,
            priv_,
            priv2,
        );
        let progress = len - remain;
        (*iter).iov_offset += progress;
        rust_helper_iov_iter_set_count(iter, rust_helper_iov_iter_count(iter) - progress);
        progress
    }
}

/// `iterate_iovec` — walk the iovec array.
#[inline(always)]
unsafe fn iterate_iovec(
    iter: *mut bindings::iov_iter,
    mut len: usize,
    priv_: *mut c_void,
    priv2: *mut c_void,
    step: IovUstepF,
) -> usize {
    unsafe {
        let first = rust_helper_iov_iter_iov(iter);
        let mut p = first;
        let mut progress: usize = 0;
        let mut skip = (*iter).iov_offset;

        loop {
            let part = core::cmp::min(len, (*p).iov_len - skip);
            if part != 0 {
                let remain = step(
                    ((*p).iov_base as *mut u8).add(skip) as *mut c_void,
                    progress,
                    part,
                    priv_,
                    priv2,
                );
                let consumed = part - remain;
                progress += consumed;
                skip += consumed;
                len -= consumed;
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

        let advanced = p.offset_from(first) as c_ulong;
        rust_helper_iov_iter_set_nr_segs(iter, rust_helper_iov_iter_nr_segs(iter) - advanced);
        rust_helper_iov_iter_set_iov(iter, p);
        (*iter).iov_offset = skip;
        rust_helper_iov_iter_set_count(iter, rust_helper_iov_iter_count(iter) - progress);
        progress
    }
}

/// `iterate_kvec` — same shape as iovec over kernel segments.
#[inline(always)]
unsafe fn iterate_kvec(
    iter: *mut bindings::iov_iter,
    mut len: usize,
    priv_: *mut c_void,
    priv2: *mut c_void,
    step: IovStepF,
) -> usize {
    unsafe {
        let first = rust_helper_iov_iter_kvec(iter);
        let mut p = first;
        let mut progress: usize = 0;
        let mut skip = (*iter).iov_offset;

        loop {
            let part = core::cmp::min(len, (*p).iov_len - skip);
            if part != 0 {
                let remain = step(
                    ((*p).iov_base as *mut u8).add(skip) as *mut c_void,
                    progress,
                    part,
                    priv_,
                    priv2,
                );
                let consumed = part - remain;
                progress += consumed;
                skip += consumed;
                len -= consumed;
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

        let advanced = p.offset_from(first) as c_ulong;
        rust_helper_iov_iter_set_nr_segs(iter, rust_helper_iov_iter_nr_segs(iter) - advanced);
        rust_helper_iov_iter_set_kvec(iter, p);
        (*iter).iov_offset = skip;
        rust_helper_iov_iter_set_count(iter, rust_helper_iov_iter_count(iter) - progress);
        progress
    }
}

/// `iterate_bvec` — kmap_local per page of each bio_vec segment.
#[inline(always)]
unsafe fn iterate_bvec(
    iter: *mut bindings::iov_iter,
    mut len: usize,
    priv_: *mut c_void,
    priv2: *mut c_void,
    step: IovStepF,
) -> usize {
    unsafe {
        let first = rust_helper_iov_iter_bvec(iter);
        let mut p = first;
        let mut progress: usize = 0;
        let mut skip = (*iter).iov_offset;
        let page_size = rust_helper_iov_page_size();

        loop {
            let offset = (*p).bv_offset as usize + skip;
            // upstream `p->bv_page + offset / PAGE_SIZE` — element arithmetic on struct page.
            let kaddr = rust_helper_iov_kmap_local_page((*p).bv_page.add(offset / page_size));
            let part = core::cmp::min(
                core::cmp::min(len, (*p).bv_len as usize - skip),
                page_size - offset % page_size,
            );
            let remain = step(
                (kaddr as *mut u8).add(offset % page_size) as *mut c_void,
                progress,
                part,
                priv_,
                priv2,
            );
            rust_helper_iov_kunmap_local(kaddr);
            let consumed = part - remain;
            len -= consumed;
            progress += consumed;
            skip += consumed;
            if skip >= (*p).bv_len as usize {
                skip = 0;
                p = p.add(1);
            }
            if remain != 0 || len == 0 {
                break;
            }
        }

        let advanced = p.offset_from(first) as c_ulong;
        rust_helper_iov_iter_set_nr_segs(iter, rust_helper_iov_iter_nr_segs(iter) - advanced);
        rust_helper_iov_iter_set_bvec(iter, p);
        (*iter).iov_offset = skip;
        rust_helper_iov_iter_set_count(iter, rust_helper_iov_iter_count(iter) - progress);
        progress
    }
}

/// `iterate_folioq` — walk the folio queue, following the ->next chain.
#[inline(always)]
unsafe fn iterate_folioq(
    iter: *mut bindings::iov_iter,
    mut len: usize,
    priv_: *mut c_void,
    priv2: *mut c_void,
    step: IovStepF,
) -> usize {
    unsafe {
        let mut folioq = rust_helper_iov_iter_folioq(iter);
        let mut slot = rust_helper_iov_iter_folioq_slot(iter) as c_uint;
        let mut progress: usize = 0;
        let mut skip = (*iter).iov_offset;
        let page_size = rust_helper_iov_page_size();

        if slot == rust_helper_iov_folioq_nr_slots(folioq) {
            // The iterator may have been extended.
            folioq = rust_helper_iov_folioq_next(folioq);
            slot = 0;
        }

        loop {
            let folio = rust_helper_iov_folioq_folio(folioq, slot);
            let mut remain = 0usize;
            if folio.is_null() {
                break;
            }
            let fsize = rust_helper_iov_folioq_folio_size(folioq, slot);
            if skip < fsize {
                let base = rust_helper_iov_kmap_local_folio(folio, skip);
                let part = core::cmp::min(len, page_size - skip % page_size);
                remain = step(base, progress, part, priv_, priv2);
                rust_helper_iov_kunmap_local(base);
                let consumed = part - remain;
                len -= consumed;
                progress += consumed;
                skip += consumed;
            }
            if skip >= fsize {
                skip = 0;
                slot += 1;
                if slot == rust_helper_iov_folioq_nr_slots(folioq) && !rust_helper_iov_folioq_next(folioq).is_null() {
                    folioq = rust_helper_iov_folioq_next(folioq);
                    slot = 0;
                }
            }
            if remain != 0 || len == 0 {
                break;
            }
        }

        rust_helper_iov_iter_set_folioq_slot(iter, slot as c_ulong);
        rust_helper_iov_iter_set_folioq(iter, folioq);
        (*iter).iov_offset = skip;
        rust_helper_iov_iter_set_count(iter, rust_helper_iov_iter_count(iter) - progress);
        progress
    }
}

// ---- xarray walk primitives: xa_state machine ops needed by iterate_xarray ----
// Integration note: upstream iterate_xarray uses XA_STATE+xas_for_each+xas_retry
// (xas_next in a loop). xarray.c is itself migrated to pure Rust in this tree;
// these externs resolve to the in-tree Rust exports when integrated, or to
// primitive helpers during standalone compile validation.
#[allow(improper_ctypes)]
extern "C" {
    fn rust_helper_iov_xas_init(xas: *mut bindings::xa_state, xa: *mut bindings::xarray, index: c_ulong);
    fn rust_helper_iov_xas_next(xas: *mut bindings::xa_state) -> *mut c_void;
    fn rust_helper_iov_xas_find(xas: *mut bindings::xa_state, max: c_ulong) -> *mut c_void;
    fn rust_helper_iov_xas_next_entry(xas: *mut bindings::xa_state, max: c_ulong) -> *mut c_void;
    fn rust_helper_iov_xas_retry(xas: *mut bindings::xa_state, entry: *mut c_void) -> bool;
    fn rust_helper_iov_xas_reset(xas: *mut bindings::xa_state);
    fn rust_helper_iov_offset_in_folio(folio: *mut bindings::folio, pos: c_long) -> usize;
    fn rust_helper_iov_offset_in_page(offset: usize) -> usize;
}

/// `iterate_xarray` — rcu-protected xa_state walk, kmap_local per folio.
#[inline(always)]
unsafe fn iterate_xarray(
    iter: *mut bindings::iov_iter,
    mut len: usize,
    priv_: *mut c_void,
    priv2: *mut c_void,
    step: IovStepF,
) -> usize {
    unsafe {
        let mut progress: usize = 0;
        let start = rust_helper_iov_iter_xarray_start(iter) + (*iter).iov_offset as c_long;
        let page_size = rust_helper_iov_page_size();
        let xa = rust_helper_iov_iter_xarray(iter);
        let mut xas: bindings::xa_state = core::mem::zeroed();
        rust_helper_iov_xas_init(&mut xas, xa, (start / page_size as c_long) as c_ulong);

        rust_helper_iov_rcu_read_lock();
        // upstream: xas_for_each(&xas, folio, ULONG_MAX) expands to
        // xas_find(&xas, ULONG_MAX) first, then xas_next_entry(&xas, ULONG_MAX).
        let mut first = true;
        'walk: loop {
            let entry = if first {
                first = false;
                rust_helper_iov_xas_find(&mut xas, c_ulong::MAX)
            } else {
                rust_helper_iov_xas_next_entry(&mut xas, c_ulong::MAX)
            };
            let folio = entry as *mut bindings::folio;
            // upstream loop test `entry` nonnull gates the body — null exits first.
            if entry.is_null() {
                break;
            }
            if rust_helper_iov_xas_retry(&mut xas, entry) {
                continue;
            }
            if rust_helper_iov_xa_is_value(entry) {
                // upstream WARN_ON(xa_is_value(folio)) then break
                break;
            }
            if rust_helper_iov_folio_test_hugetlb(folio) {
                // upstream WARN_ON(folio_test_hugetlb(folio)) then break
                break;
            }

            let mut offset = rust_helper_iov_offset_in_folio(folio, start + progress as c_long);
            let mut flen = core::cmp::min(rust_helper_iov_folio_size(folio) - offset, len);

            while flen != 0 {
                let base = rust_helper_iov_kmap_local_folio(folio, offset);
                let part = core::cmp::min(flen, page_size - rust_helper_iov_offset_in_page(offset));
                let remain = step(base, progress, part, priv_, priv2);
                rust_helper_iov_kunmap_local(base);

                let consumed = part - remain;
                progress += consumed;
                len -= consumed;

                if remain != 0 || len == 0 {
                    break 'walk;
                }
                flen -= consumed;
                offset += consumed;
            }
        }
        rust_helper_iov_rcu_read_unlock();
        (*iter).iov_offset += progress;
        rust_helper_iov_iter_set_count(iter, rust_helper_iov_iter_count(iter) - progress);
        progress
    }
}

/// `iterate_discard` — consume without touching memory.
#[inline(always)]
unsafe fn iterate_discard(
    iter: *mut bindings::iov_iter,
    len: usize,
    _priv: *mut c_void,
    _priv2: *mut c_void,
    _step: IovStepF,
) -> usize {
    unsafe {
        let progress = len;
        rust_helper_iov_iter_set_count(iter, rust_helper_iov_iter_count(iter) - progress);
        progress
    }
}

/// `iterate_and_advance2` — the type-dispatch engine (header inline replicated).
#[inline(always)]
unsafe fn iterate_and_advance2(
    iter: *mut bindings::iov_iter,
    mut len: usize,
    priv_: *mut c_void,
    priv2: *mut c_void,
    ustep: IovUstepF,
    step: IovStepF,
) -> usize {
    unsafe {
        if rust_helper_iov_iter_count(iter) < len {
            len = rust_helper_iov_iter_count(iter);
        }
        if len == 0 {
            return 0;
        }

        if iter_is_ubuf(iter) {
            return iterate_ubuf(iter, len, priv_, priv2, ustep);
        }
        if iter_is_iovec(iter) {
            return iterate_iovec(iter, len, priv_, priv2, ustep);
        }
        if iov_iter_is_bvec(iter) {
            return iterate_bvec(iter, len, priv_, priv2, step);
        }
        if iov_iter_is_kvec(iter) {
            return iterate_kvec(iter, len, priv_, priv2, step);
        }
        if iov_iter_is_folioq(iter) {
            return iterate_folioq(iter, len, priv_, priv2, step);
        }
        if iov_iter_is_xarray(iter) {
            return iterate_xarray(iter, len, priv_, priv2, step);
        }
        iterate_discard(iter, len, priv_, priv2, step)
    }
}

/// `iterate_and_advance` — priv2 always NULL.
#[inline(always)]
unsafe fn iterate_and_advance(
    iter: *mut bindings::iov_iter,
    len: usize,
    priv_: *mut c_void,
    ustep: IovUstepF,
    step: IovStepF,
) -> usize {
    unsafe { iterate_and_advance2(iter, len, priv_, core::ptr::null_mut(), ustep, step) }
}


// ---------------------------------------------------------------------------
// Copy step functions — exact replication of lib/iov_iter.c static inlines.
// Each returns the amount NOT copied (0 = complete).
// ---------------------------------------------------------------------------

unsafe extern "C" fn copy_to_user_iter(
    iter_to: *mut c_void,
    progress: usize,
    mut len: usize,
    from: *mut c_void,
    _priv2: *mut c_void,
) -> usize {
    unsafe {
        if rust_helper_iov_should_fail_usercopy() {
            return len;
        }
        if rust_helper_iov_access_ok(iter_to, len) {
            let src = (from as *const u8).add(progress) as *const c_void;
            rust_helper_iov_instrument_copy_to_user(iter_to, src, len);
            len = rust_helper_iov_raw_copy_to_user(iter_to, src, len);
        }
        len
    }
}

unsafe extern "C" fn copy_to_user_iter_nofault(
    iter_to: *mut c_void,
    progress: usize,
    len: usize,
    from: *mut c_void,
    _priv2: *mut c_void,
) -> usize {
    unsafe {
        if rust_helper_iov_should_fail_usercopy() {
            return len;
        }
        let src = (from as *const u8).add(progress) as *const c_void;
        let res = rust_helper_iov_copy_to_user_nofault(iter_to, src, len);
        if res < 0 {
            len
        } else {
            res as usize
        }
    }
}

unsafe extern "C" fn copy_from_user_iter(
    iter_from: *mut c_void,
    progress: usize,
    len: usize,
    to: *mut c_void,
    _priv2: *mut c_void,
) -> usize {
    unsafe {
        let mut res = len;
        if rust_helper_iov_should_fail_usercopy() {
            return len;
        }
        let mut iter_from = iter_from;
        if rust_helper_iov_can_do_masked_user_access() {
            iter_from = rust_helper_iov_mask_user_address(iter_from);
        } else {
            if !rust_helper_iov_access_ok(iter_from, len) {
                return res;
            }
            // Ensure that bad access_ok() speculation will not lead to nasty
            // side effects *after* the copy is finished.
            rust_helper_iov_barrier_nospec();
        }
        let dst = (to as *mut u8).add(progress) as *mut c_void;
        rust_helper_iov_instrument_copy_from_user_before(dst, iter_from, len);
        res = rust_helper_iov_raw_copy_from_user(dst, iter_from, len);
        rust_helper_iov_instrument_copy_from_user_after(dst, iter_from, len, res);
        res
    }
}

unsafe extern "C" fn memcpy_to_iter(
    iter_to: *mut c_void,
    progress: usize,
    len: usize,
    from: *mut c_void,
    _priv2: *mut c_void,
) -> usize {
    unsafe {
        core::ptr::copy_nonoverlapping(
            (from as *const u8).add(progress),
            iter_to as *mut u8,
            len,
        );
        0
    }
}

unsafe extern "C" fn memcpy_from_iter(
    iter_from: *mut c_void,
    progress: usize,
    len: usize,
    to: *mut c_void,
    _priv2: *mut c_void,
) -> usize {
    unsafe {
        core::ptr::copy_nonoverlapping(
            iter_from as *const u8,
            (to as *mut u8).add(progress),
            len,
        );
        0
    }
}

// fault-in prefaulting — exact upstream return algebra preserved.
#[allow(improper_ctypes)]
extern "C" {
    fn rust_helper_iov_fault_in_readable(addr: *mut c_void, len: usize) -> usize;
    fn rust_helper_iov_fault_in_safe_writeable(addr: *mut c_void, len: usize) -> usize;
}

/// upstream `fault_in_iov_iter_readable` (exported).
#[no_mangle]
pub unsafe extern "C" fn fault_in_iov_iter_readable(
    i: *const bindings::iov_iter,
    mut size: usize,
) -> usize {
    unsafe {
        if iter_is_ubuf(i) {
            let mut n = core::cmp::min(size, rust_helper_iov_iter_count(i));
            let base = rust_helper_iov_iter_ubuf(i as *mut bindings::iov_iter);
            n -= rust_helper_iov_fault_in_readable(
                (base as *mut u8).add((*i).iov_offset) as *mut c_void,
                n,
            );
            return size - n;
        } else if iter_is_iovec(i) {
            let mut count = core::cmp::min(size, rust_helper_iov_iter_count(i));
            let mut p = rust_helper_iov_iter_iov(i as *mut bindings::iov_iter);
            let mut skip = (*i).iov_offset;

            size -= count;
            while count != 0 {
                let len = core::cmp::min(count, (*p).iov_len - skip);
                if len != 0 {
                    let ret = rust_helper_iov_fault_in_readable(
                        ((*p).iov_base as *mut u8).add(skip) as *mut c_void,
                        len,
                    );
                    count -= len - ret;
                    if ret != 0 {
                        break;
                    }
                }
                p = p.add(1);
                skip = 0;
            }
            return count + size;
        }
        0
    }
}
kernel::export_c_symbol!(fault_in_iov_iter_readable);

/// upstream `fault_in_iov_iter_writeable` (exported).
#[no_mangle]
pub unsafe extern "C" fn fault_in_iov_iter_writeable(
    i: *const bindings::iov_iter,
    mut size: usize,
) -> usize {
    unsafe {
        if iter_is_ubuf(i) {
            let mut n = core::cmp::min(size, rust_helper_iov_iter_count(i));
            let base = rust_helper_iov_iter_ubuf(i as *mut bindings::iov_iter);
            n -= rust_helper_iov_fault_in_safe_writeable(
                (base as *mut u8).add((*i).iov_offset) as *mut c_void,
                n,
            );
            return size - n;
        } else if iter_is_iovec(i) {
            let mut count = core::cmp::min(size, rust_helper_iov_iter_count(i));
            let mut p = rust_helper_iov_iter_iov(i as *mut bindings::iov_iter);
            let mut skip = (*i).iov_offset;

            size -= count;
            while count != 0 {
                let len = core::cmp::min(count, (*p).iov_len - skip);
                if len != 0 {
                    let ret = rust_helper_iov_fault_in_safe_writeable(
                        ((*p).iov_base as *mut u8).add(skip) as *mut c_void,
                        len,
                    );
                    count -= len - ret;
                    if ret != 0 {
                        break;
                    }
                }
                p = p.add(1);
                skip = 0;
            }
            return count + size;
        }
        0
    }
}
kernel::export_c_symbol!(fault_in_iov_iter_writeable);

// ---------------------------------------------------------------------------
// Constructors — upstream uses whole-struct designated initializers, which zero
// all unspecified members. Replication: zero the struct, then write the fields.
// ---------------------------------------------------------------------------

/// upstream `iov_iter_init` (exported).
#[no_mangle]
pub unsafe extern "C" fn iov_iter_init(
    i: *mut bindings::iov_iter,
    direction: c_uint,
    iov: *const bindings::iovec,
    nr_segs: c_ulong,
    count: usize,
) {
    unsafe {
        // upstream WARN_ON(direction & ~(READ | WRITE)) — direction is a bit test.
        core::ptr::write_bytes(i as *mut u8, 0, core::mem::size_of::<bindings::iov_iter>());
        (*i).iter_type = ITER_IOVEC;
        (*i).nofault = false;
        (*i).data_source = direction != 0;
        rust_helper_iov_iter_set_iov(i, iov);
        rust_helper_iov_iter_set_nr_segs(i, nr_segs);
        (*i).iov_offset = 0;
        rust_helper_iov_iter_set_count(i, count);
    }
}
kernel::export_c_symbol!(iov_iter_init);

// mc/nocache/flushcache arch primitives — helper-exposed.
#[allow(improper_ctypes)]
extern "C" {
    fn rust_helper_iov_copy_mc_to_user(to: *mut c_void, from: *const c_void, len: usize) -> usize;
    fn rust_helper_iov_copy_mc_to_kernel(to: *mut c_void, from: *const c_void, len: usize) -> usize;
    fn rust_helper_iov_copy_from_user_inatomic_nontemporal(to: *mut c_void, from: *const c_void, len: usize) -> usize;
    fn rust_helper_iov_copy_from_user_flushcache(to: *mut c_void, from: *const c_void, len: usize) -> usize;
    fn rust_helper_iov_memcpy_flushcache(to: *mut c_void, from: *const c_void, len: usize);
}

/// `user_backed_iter` — header inline: true for UBUF/IOVEC.
#[inline(always)]
unsafe fn user_backed_iter(i: *const bindings::iov_iter) -> bool {
    unsafe { iter_is_ubuf(i) || iter_is_iovec(i) }
}

unsafe extern "C" fn copy_to_user_iter_mc(
    iter_to: *mut c_void,
    progress: usize,
    mut len: usize,
    from: *mut c_void,
    _priv2: *mut c_void,
) -> usize {
    unsafe {
        if rust_helper_iov_access_ok(iter_to, len) {
            let src = (from as *const u8).add(progress) as *const c_void;
            rust_helper_iov_instrument_copy_to_user(iter_to, src, len);
            len = rust_helper_iov_copy_mc_to_user(iter_to, src, len);
        }
        len
    }
}

unsafe extern "C" fn memcpy_to_iter_mc(
    iter_to: *mut c_void,
    progress: usize,
    len: usize,
    from: *mut c_void,
    _priv2: *mut c_void,
) -> usize {
    unsafe {
        let src = (from as *const u8).add(progress) as *const c_void;
        rust_helper_iov_copy_mc_to_kernel(iter_to, src, len)
    }
}

unsafe extern "C" fn copy_from_user_iter_nocache(
    iter_from: *mut c_void,
    progress: usize,
    len: usize,
    to: *mut c_void,
    _priv2: *mut c_void,
) -> usize {
    unsafe {
        let dst = (to as *mut u8).add(progress) as *mut c_void;
        rust_helper_iov_copy_from_user_inatomic_nontemporal(dst, iter_from, len)
    }
}

unsafe extern "C" fn copy_from_user_iter_flushcache(
    iter_from: *mut c_void,
    progress: usize,
    len: usize,
    to: *mut c_void,
    _priv2: *mut c_void,
) -> usize {
    unsafe {
        let dst = (to as *mut u8).add(progress) as *mut c_void;
        rust_helper_iov_copy_from_user_flushcache(dst, iter_from, len)
    }
}

unsafe extern "C" fn memcpy_from_iter_flushcache(
    iter_from: *mut c_void,
    progress: usize,
    len: usize,
    to: *mut c_void,
    _priv2: *mut c_void,
) -> usize {
    unsafe {
        let dst = (to as *mut u8).add(progress) as *mut c_void;
        rust_helper_iov_memcpy_flushcache(dst, iter_from, len);
        0
    }
}

/// upstream `_copy_to_iter` (exported).
#[no_mangle]
pub unsafe extern "C" fn _copy_to_iter(
    addr: *const c_void,
    bytes: usize,
    i: *mut bindings::iov_iter,
) -> usize {
    unsafe {
        // upstream: if (WARN_ON_ONCE(i->data_source)) return 0 — condition in all configs.
        if (*i).data_source {
            return 0;
        }
        if user_backed_iter(i) {
            rust_helper_iov_might_fault();
        }
        iterate_and_advance(
            i,
            bytes,
            addr as *mut c_void,
            copy_to_user_iter,
            memcpy_to_iter,
        )
    }
}
kernel::export_c_symbol!(_copy_to_iter);

/// upstream `_copy_mc_to_iter` (exported GPL; CONFIG_ARCH_HAS_COPY_MC).
#[no_mangle]
pub unsafe extern "C" fn _copy_mc_to_iter(
    addr: *const c_void,
    bytes: usize,
    i: *mut bindings::iov_iter,
) -> usize {
    unsafe {
        if (*i).data_source {
            return 0;
        }
        if user_backed_iter(i) {
            rust_helper_iov_might_fault();
        }
        iterate_and_advance(
            i,
            bytes,
            addr as *mut c_void,
            copy_to_user_iter_mc,
            memcpy_to_iter_mc,
        )
    }
}
kernel::export_c_symbol_gpl!(_copy_mc_to_iter);

/// `__copy_from_iter` — internal engine shared by the from-iter variants.
#[inline(always)]
unsafe fn __copy_from_iter(
    addr: *mut c_void,
    bytes: usize,
    i: *mut bindings::iov_iter,
) -> usize {
    unsafe { iterate_and_advance(i, bytes, addr, copy_from_user_iter, memcpy_from_iter) }
}

/// upstream `_copy_from_iter` (exported).
#[no_mangle]
pub unsafe extern "C" fn _copy_from_iter(
    addr: *mut c_void,
    bytes: usize,
    i: *mut bindings::iov_iter,
) -> usize {
    unsafe {
        if !(*i).data_source {
            return 0;
        }
        if user_backed_iter(i) {
            rust_helper_iov_might_fault();
        }
        __copy_from_iter(addr, bytes, i)
    }
}
kernel::export_c_symbol!(_copy_from_iter);

/// upstream `_copy_from_iter_nocache` (exported).
#[no_mangle]
pub unsafe extern "C" fn _copy_from_iter_nocache(
    addr: *mut c_void,
    bytes: usize,
    i: *mut bindings::iov_iter,
) -> usize {
    unsafe {
        if !(*i).data_source {
            return 0;
        }
        iterate_and_advance(
            i,
            bytes,
            addr,
            copy_from_user_iter_nocache,
            memcpy_from_iter,
        )
    }
}
kernel::export_c_symbol!(_copy_from_iter_nocache);

/// upstream `_copy_from_iter_flushcache` (exported GPL; CONFIG_ARCH_HAS_UACCESS_FLUSHCACHE).
#[no_mangle]
pub unsafe extern "C" fn _copy_from_iter_flushcache(
    addr: *mut c_void,
    bytes: usize,
    i: *mut bindings::iov_iter,
) -> usize {
    unsafe {
        if !(*i).data_source {
            return 0;
        }
        iterate_and_advance(
            i,
            bytes,
            addr,
            copy_from_user_iter_flushcache,
            memcpy_from_iter_flushcache,
        )
    }
}
kernel::export_c_symbol_gpl!(_copy_from_iter_flushcache);

// page machinery primitives.
#[allow(improper_ctypes)]
extern "C" {
    fn rust_helper_iov_compound_head(page: *mut bindings::page) -> *mut bindings::page;
    fn rust_helper_iov_page_size_of(head: *mut bindings::page) -> usize;
    fn rust_helper_iov_page_shift() -> c_uint;
}

/// `page_copy_sane` — bounds check across compound pages.
#[inline(always)]
unsafe fn page_copy_sane(
    page: *mut bindings::page,
    offset: usize,
    n: usize,
) -> bool {
    unsafe {
        let page_size = rust_helper_iov_page_size();
        let page_shift = rust_helper_iov_page_shift() as usize;
        // upstream relies on size_t wraparound for the n+offset overflow guard
        // (`n <= v` check) — wrapping arithmetic is required for exactness.
        let mut v = n.wrapping_add(offset);

        // The general case needs to access the page order in order to compute
        // the page size. However, we mostly deal with order-0 pages and thus
        // can avoid a possible cache line miss for requests that fit all
        // page orders.
        if n <= v && v <= page_size {
            return true;
        }

        let head = rust_helper_iov_compound_head(page);
        v = v.wrapping_add(((page as usize - head as usize) / core::mem::size_of::<bindings::page>()) << page_shift);

        if n > v || v > rust_helper_iov_page_size_of(head) {
            return false;
        }
        true
    }
}

/// upstream `copy_page_to_iter` (exported).
#[no_mangle]
pub unsafe extern "C" fn copy_page_to_iter(
    page: *mut bindings::page,
    mut offset: usize,
    mut bytes: usize,
    i: *mut bindings::iov_iter,
) -> usize {
    unsafe {
        let mut res = 0usize;
        let page_size = rust_helper_iov_page_size();
        if !page_copy_sane(page, offset, bytes) {
            return 0;
        }
        if (*i).data_source {
            return 0;
        }
        let mut page = page.add(offset / page_size); // first subpage
        offset %= page_size;
        loop {
            let kaddr = rust_helper_iov_kmap_local_page(page);
            let n0 = core::cmp::min(bytes, page_size - offset);
            let n = _copy_to_iter(
                (kaddr as *mut u8).add(offset) as *const c_void,
                n0,
                i,
            );
            rust_helper_iov_kunmap_local(kaddr);
            res += n;
            bytes -= n;
            if bytes == 0 || n == 0 {
                break;
            }
            offset += n;
            if offset == page_size {
                page = page.add(1);
                offset = 0;
            }
        }
        res
    }
}
kernel::export_c_symbol!(copy_page_to_iter);

/// upstream `copy_page_to_iter_nofault` (exported).
#[no_mangle]
pub unsafe extern "C" fn copy_page_to_iter_nofault(
    page: *mut bindings::page,
    offset: c_uint,
    mut bytes: usize,
    i: *mut bindings::iov_iter,
) -> usize {
    unsafe {
        let mut res = 0usize;
        let page_size = rust_helper_iov_page_size();
        if !page_copy_sane(page, offset as usize, bytes) {
            return 0;
        }
        if (*i).data_source {
            return 0;
        }
        let mut page = page.add(offset as usize / page_size); // first subpage
        let mut offset = offset as usize % page_size;
        loop {
            let kaddr = rust_helper_iov_kmap_local_page(page);
            let n0 = core::cmp::min(bytes, page_size - offset);
            let n = iterate_and_advance(
                i,
                n0,
                (kaddr as *mut u8).add(offset) as *mut c_void,
                copy_to_user_iter_nofault,
                memcpy_to_iter,
            );
            rust_helper_iov_kunmap_local(kaddr);
            res += n;
            bytes -= n;
            if bytes == 0 || n == 0 {
                break;
            }
            offset += n;
            if offset == page_size {
                page = page.add(1);
                offset = 0;
            }
        }
        res
    }
}
kernel::export_c_symbol!(copy_page_to_iter_nofault);

/// upstream `copy_page_from_iter` (exported).
#[no_mangle]
pub unsafe extern "C" fn copy_page_from_iter(
    page: *mut bindings::page,
    mut offset: usize,
    mut bytes: usize,
    i: *mut bindings::iov_iter,
) -> usize {
    unsafe {
        let mut res = 0usize;
        let page_size = rust_helper_iov_page_size();
        if !page_copy_sane(page, offset, bytes) {
            return 0;
        }
        let mut page = page.add(offset / page_size); // first subpage
        offset %= page_size;
        loop {
            let kaddr = rust_helper_iov_kmap_local_page(page);
            let n0 = core::cmp::min(bytes, page_size - offset);
            let n = _copy_from_iter(
                (kaddr as *mut u8).add(offset) as *mut c_void,
                n0,
                i,
            );
            rust_helper_iov_kunmap_local(kaddr);
            res += n;
            bytes -= n;
            if bytes == 0 || n == 0 {
                break;
            }
            offset += n;
            if offset == page_size {
                page = page.add(1);
                offset = 0;
            }
        }
        res
    }
}
kernel::export_c_symbol!(copy_page_from_iter);

// zeroing + pagefault primitives.
#[allow(improper_ctypes)]
extern "C" {
    fn rust_helper_iov_clear_user(to: *mut c_void, len: usize) -> usize;
    fn rust_helper_iov_folio_test_partial_kmap(folio: *mut bindings::folio) -> bool;
    fn rust_helper_iov_pagefault_disable();
    fn rust_helper_iov_pagefault_enable();
}

unsafe extern "C" fn zero_to_user_iter(
    iter_to: *mut c_void,
    _progress: usize,
    len: usize,
    _priv: *mut c_void,
    _priv2: *mut c_void,
) -> usize {
    unsafe { rust_helper_iov_clear_user(iter_to, len) }
}

unsafe extern "C" fn zero_to_iter(
    iter_to: *mut c_void,
    _progress: usize,
    len: usize,
    _priv: *mut c_void,
    _priv2: *mut c_void,
) -> usize {
    unsafe {
        core::ptr::write_bytes(iter_to as *mut u8, 0, len);
        0
    }
}

/// upstream `iov_iter_zero` (exported).
#[no_mangle]
pub unsafe extern "C" fn iov_iter_zero(bytes: usize, i: *mut bindings::iov_iter) -> usize {
    unsafe {
        iterate_and_advance(
            i,
            bytes,
            core::ptr::null_mut(),
            zero_to_user_iter,
            zero_to_iter,
        )
    }
}
kernel::export_c_symbol!(iov_iter_zero);

/// upstream `copy_folio_from_iter_atomic` (exported).
#[no_mangle]
pub unsafe extern "C" fn copy_folio_from_iter_atomic(
    folio: *mut bindings::folio,
    mut offset: usize,
    bytes: usize,
    i: *mut bindings::iov_iter,
) -> usize {
    unsafe {
        let page_size = rust_helper_iov_page_size();
        let mut copied = 0usize;

        if !page_copy_sane(folio as *mut bindings::page, offset, bytes) {
            return 0;
        }
        if !(*i).data_source {
            return 0;
        }

        loop {
            let to = rust_helper_iov_kmap_local_folio(folio, offset);

            let mut n = bytes - copied;
            if rust_helper_iov_folio_test_partial_kmap(folio)
                && n > page_size - rust_helper_iov_offset_in_page(offset)
            {
                n = page_size - rust_helper_iov_offset_in_page(offset);
            }

            rust_helper_iov_pagefault_disable();
            let n = __copy_from_iter(to, n, i);
            rust_helper_iov_pagefault_enable();
            rust_helper_iov_kunmap_local(to);
            copied += n;
            offset += n;
            if copied == bytes || n == 0 {
                break;
            }
        }

        copied
    }
}
kernel::export_c_symbol!(copy_folio_from_iter_atomic);

// advance/revert machinery — exact upstream cursor arithmetic.
#[allow(improper_ctypes)]
extern "C" {
    fn rust_helper_iov_max_rw_count() -> usize;
    fn rust_helper_iov_folioq_prev(folioq: *const bindings::folio_queue) -> *const bindings::folio_queue;
    fn rust_helper_iov_bug();
}

#[inline(always)]
unsafe fn iov_iter_is_discard(i: *const bindings::iov_iter) -> bool {
    unsafe { (*i).iter_type == ITER_DISCARD }
}

unsafe fn iov_iter_bvec_advance(i: *mut bindings::iov_iter, mut size: usize) {
    unsafe {
        if rust_helper_iov_iter_count(i) == 0 {
            return;
        }
        rust_helper_iov_iter_set_count(i, rust_helper_iov_iter_count(i) - size);

        size += (*i).iov_offset;

        let first = rust_helper_iov_iter_bvec(i);
        let mut bvec = first;
        let end = bvec.add(rust_helper_iov_iter_nr_segs(i) as usize);
        while bvec < end {
            if size < (*bvec).bv_len as usize {
                break;
            }
            size -= (*bvec).bv_len as usize;
            bvec = bvec.add(1);
        }
        (*i).iov_offset = size;
        let advanced = bvec.offset_from(first) as c_ulong;
        rust_helper_iov_iter_set_nr_segs(i, rust_helper_iov_iter_nr_segs(i) - advanced);
        rust_helper_iov_iter_set_bvec(i, bvec);
    }
}

unsafe fn iov_iter_iovec_advance(i: *mut bindings::iov_iter, mut size: usize) {
    unsafe {
        // iovec and kvec have identical layouts — upstream shares this walker.
        if rust_helper_iov_iter_count(i) == 0 {
            return;
        }
        rust_helper_iov_iter_set_count(i, rust_helper_iov_iter_count(i) - size);

        size += (*i).iov_offset; // from beginning of current segment
        let first = rust_helper_iov_iter_iov(i);
        let mut iov = first;
        let end = iov.add(rust_helper_iov_iter_nr_segs(i) as usize);
        while iov < end {
            if size < (*iov).iov_len {
                break;
            }
            size -= (*iov).iov_len;
            iov = iov.add(1);
        }
        (*i).iov_offset = size;
        let advanced = iov.offset_from(first) as c_ulong;
        rust_helper_iov_iter_set_nr_segs(i, rust_helper_iov_iter_nr_segs(i) - advanced);
        rust_helper_iov_iter_set_iov(i, iov);
    }
}

unsafe fn iov_iter_folioq_advance(i: *mut bindings::iov_iter, mut size: usize) {
    unsafe {
        let mut folioq = rust_helper_iov_iter_folioq(i);
        let mut slot = rust_helper_iov_iter_folioq_slot(i) as c_uint;

        if rust_helper_iov_iter_count(i) == 0 {
            return;
        }
        rust_helper_iov_iter_set_count(i, rust_helper_iov_iter_count(i) - size);

        if slot >= rust_helper_iov_folioq_nr_slots(folioq) {
            folioq = rust_helper_iov_folioq_next(folioq);
            slot = 0;
        }

        size += (*i).iov_offset; // From beginning of current segment.
        loop {
            let fsize = rust_helper_iov_folioq_folio_size(folioq, slot);
            if size < fsize {
                break;
            }
            size -= fsize;
            slot += 1;
            if slot >= rust_helper_iov_folioq_nr_slots(folioq)
                && !rust_helper_iov_folioq_next(folioq).is_null()
            {
                folioq = rust_helper_iov_folioq_next(folioq);
                slot = 0;
            }
            if size == 0 {
                break;
            }
        }

        (*i).iov_offset = size;
        rust_helper_iov_iter_set_folioq_slot(i, slot as c_ulong);
        rust_helper_iov_iter_set_folioq(i, folioq);
    }
}

/// upstream `iov_iter_advance` (exported).
#[no_mangle]
pub unsafe extern "C" fn iov_iter_advance(i: *mut bindings::iov_iter, mut size: usize) {
    unsafe {
        if rust_helper_iov_iter_count(i) < size {
            size = rust_helper_iov_iter_count(i);
        }
        if iter_is_ubuf(i) || iov_iter_is_xarray(i) {
            (*i).iov_offset += size;
            rust_helper_iov_iter_set_count(i, rust_helper_iov_iter_count(i) - size);
        } else if iter_is_iovec(i) || iov_iter_is_kvec(i) {
            iov_iter_iovec_advance(i, size);
        } else if iov_iter_is_bvec(i) {
            iov_iter_bvec_advance(i, size);
        } else if iov_iter_is_folioq(i) {
            iov_iter_folioq_advance(i, size);
        } else if iov_iter_is_discard(i) {
            rust_helper_iov_iter_set_count(i, rust_helper_iov_iter_count(i) - size);
        }
    }
}
kernel::export_c_symbol!(iov_iter_advance);

unsafe fn iov_iter_folioq_revert(i: *mut bindings::iov_iter, mut unroll: usize) {
    unsafe {
        let mut folioq = rust_helper_iov_iter_folioq(i);
        let mut slot = rust_helper_iov_iter_folioq_slot(i) as c_int;

        loop {
            if slot == 0 {
                folioq = rust_helper_iov_folioq_prev(folioq);
                slot = rust_helper_iov_folioq_nr_slots(folioq) as c_int;
            }
            slot -= 1;

            let fsize = rust_helper_iov_folioq_folio_size(folioq, slot as c_uint);
            if unroll <= fsize {
                (*i).iov_offset = fsize - unroll;
                break;
            }
            unroll -= fsize;
        }

        rust_helper_iov_iter_set_folioq_slot(i, slot as c_ulong);
        rust_helper_iov_iter_set_folioq(i, folioq);
    }
}

/// upstream `iov_iter_revert` (exported).
#[no_mangle]
pub unsafe extern "C" fn iov_iter_revert(i: *mut bindings::iov_iter, mut unroll: usize) {
    unsafe {
        if unroll == 0 {
            return;
        }
        if unroll > rust_helper_iov_max_rw_count() {
            // upstream WARN_ON — condition drives the return in all configs.
            return;
        }
        rust_helper_iov_iter_set_count(i, rust_helper_iov_iter_count(i) + unroll);
        if iov_iter_is_discard(i) {
            return;
        }
        if unroll <= (*i).iov_offset {
            (*i).iov_offset -= unroll;
            return;
        }
        unroll -= (*i).iov_offset;
        if iov_iter_is_xarray(i) || iter_is_ubuf(i) {
            // upstream BUG() — over-revert beyond the pinned range.
            rust_helper_iov_bug();
        } else if iov_iter_is_bvec(i) {
            let mut bvec = rust_helper_iov_iter_bvec(i);
            loop {
                bvec = bvec.sub(1);
                let n = (*bvec).bv_len as usize;
                rust_helper_iov_iter_set_nr_segs(i, rust_helper_iov_iter_nr_segs(i) + 1);
                if unroll <= n {
                    rust_helper_iov_iter_set_bvec(i, bvec);
                    (*i).iov_offset = n - unroll;
                    return;
                }
                unroll -= n;
            }
        } else if iov_iter_is_folioq(i) {
            (*i).iov_offset = 0;
            iov_iter_folioq_revert(i, unroll);
        } else {
            // same logics for iovec and kvec
            let mut iov = rust_helper_iov_iter_iov(i);
            loop {
                iov = iov.sub(1);
                let n = (*iov).iov_len;
                rust_helper_iov_iter_set_nr_segs(i, rust_helper_iov_iter_nr_segs(i) + 1);
                if unroll <= n {
                    rust_helper_iov_iter_set_iov(i, iov);
                    (*i).iov_offset = n - unroll;
                    return;
                }
                unroll -= n;
            }
        }
    }
}
kernel::export_c_symbol!(iov_iter_revert);

/// upstream `iov_iter_single_seg_count` (exported).
#[no_mangle]
pub unsafe extern "C" fn iov_iter_single_seg_count(i: *const bindings::iov_iter) -> usize {
    unsafe {
        if rust_helper_iov_iter_nr_segs(i as *mut bindings::iov_iter) > 1 {
            if iter_is_iovec(i) || iov_iter_is_kvec(i) {
                let iov = rust_helper_iov_iter_iov(i as *mut bindings::iov_iter);
                return core::cmp::min(
                    rust_helper_iov_iter_count(i),
                    (*iov).iov_len - (*i).iov_offset,
                );
            }
            if iov_iter_is_bvec(i) {
                let bvec = rust_helper_iov_iter_bvec(i as *mut bindings::iov_iter);
                return core::cmp::min(
                    rust_helper_iov_iter_count(i),
                    (*bvec).bv_len as usize - (*i).iov_offset,
                );
            }
        }
        if iov_iter_is_folioq(i) {
            let count = rust_helper_iov_iter_count(i);
            if count == 0 {
                return 0;
            }
            let folioq = rust_helper_iov_iter_folioq(i as *mut bindings::iov_iter);
            let slot = rust_helper_iov_iter_folioq_slot(i as *mut bindings::iov_iter) as c_uint;
            return core::cmp::min(rust_helper_iov_folioq_folio_size(folioq, slot), count);
        }
        rust_helper_iov_iter_count(i)
    }
}
kernel::export_c_symbol!(iov_iter_single_seg_count);

/// upstream `iov_iter_kvec` (exported).
#[no_mangle]
pub unsafe extern "C" fn iov_iter_kvec(
    i: *mut bindings::iov_iter,
    direction: c_uint,
    kvec: *const bindings::kvec,
    nr_segs: c_ulong,
    count: usize,
) {
    unsafe {
        core::ptr::write_bytes(i as *mut u8, 0, core::mem::size_of::<bindings::iov_iter>());
        (*i).iter_type = ITER_KVEC;
        (*i).data_source = direction != 0;
        rust_helper_iov_iter_set_kvec(i, kvec);
        rust_helper_iov_iter_set_nr_segs(i, nr_segs);
        (*i).iov_offset = 0;
        rust_helper_iov_iter_set_count(i, count);
    }
}
kernel::export_c_symbol!(iov_iter_kvec);

/// upstream `iov_iter_bvec` (exported).
#[no_mangle]
pub unsafe extern "C" fn iov_iter_bvec(
    i: *mut bindings::iov_iter,
    direction: c_uint,
    bvec: *const bindings::bio_vec,
    nr_segs: c_ulong,
    count: usize,
) {
    unsafe {
        core::ptr::write_bytes(i as *mut u8, 0, core::mem::size_of::<bindings::iov_iter>());
        (*i).iter_type = ITER_BVEC;
        (*i).data_source = direction != 0;
        rust_helper_iov_iter_set_bvec(i, bvec);
        rust_helper_iov_iter_set_nr_segs(i, nr_segs);
        (*i).iov_offset = 0;
        rust_helper_iov_iter_set_count(i, count);
    }
}
kernel::export_c_symbol!(iov_iter_bvec);

/// upstream `iov_iter_folio_queue` (exported).
#[no_mangle]
pub unsafe extern "C" fn iov_iter_folio_queue(
    i: *mut bindings::iov_iter,
    direction: c_uint,
    folioq: *const bindings::folio_queue,
    first_slot: c_uint,
    offset: c_uint,
    count: usize,
) {
    unsafe {
        core::ptr::write_bytes(i as *mut u8, 0, core::mem::size_of::<bindings::iov_iter>());
        (*i).iter_type = ITER_FOLIOQ;
        (*i).data_source = direction != 0;
        rust_helper_iov_iter_set_folioq(i, folioq);
        rust_helper_iov_iter_set_folioq_slot(i, first_slot as c_ulong);
        rust_helper_iov_iter_set_count(i, count);
        (*i).iov_offset = offset as usize;
    }
}
kernel::export_c_symbol!(iov_iter_folio_queue);

/// upstream `iov_iter_xarray` (exported).
#[no_mangle]
pub unsafe extern "C" fn iov_iter_xarray(
    i: *mut bindings::iov_iter,
    direction: c_uint,
    xarray: *mut bindings::xarray,
    start: c_long,
    count: usize,
) {
    unsafe {
        core::ptr::write_bytes(i as *mut u8, 0, core::mem::size_of::<bindings::iov_iter>());
        (*i).iter_type = ITER_XARRAY;
        (*i).data_source = direction != 0;
        rust_helper_iov_iter_set_xarray(i, xarray);
        rust_helper_iov_iter_set_xarray_start(i, start as c_long);
        rust_helper_iov_iter_set_count(i, count);
        (*i).iov_offset = 0;
    }
}
kernel::export_c_symbol!(iov_iter_xarray);

/// upstream `iov_iter_discard` (exported).
#[no_mangle]
pub unsafe extern "C" fn iov_iter_discard(
    i: *mut bindings::iov_iter,
    _direction: c_uint,
    count: usize,
) {
    unsafe {
        core::ptr::write_bytes(i as *mut u8, 0, core::mem::size_of::<bindings::iov_iter>());
        (*i).iter_type = ITER_DISCARD;
        (*i).data_source = false;
        rust_helper_iov_iter_set_count(i, count);
        (*i).iov_offset = 0;
    }
}
kernel::export_c_symbol!(iov_iter_discard);

// alignment — bit-or aggregation over segments, exact upstream arithmetic.
unsafe fn iov_iter_alignment_iovec(i: *const bindings::iov_iter) -> c_ulong {
    unsafe {
        let mut iov = rust_helper_iov_iter_iov(i as *mut bindings::iov_iter);
        let mut res: c_ulong = 0;
        let mut size = rust_helper_iov_iter_count(i);
        let mut skip = (*i).iov_offset;

        loop {
            let mut len = (*iov).iov_len - skip;
            if len != 0 {
                res |= ((*iov).iov_base as c_ulong).wrapping_add(skip as c_ulong);
                if len > size {
                    len = size;
                }
                res |= len as c_ulong;
                size -= len;
            }
            iov = iov.add(1);
            skip = 0;
            if size == 0 {
                break;
            }
        }
        res
    }
}

unsafe fn iov_iter_alignment_bvec(i: *const bindings::iov_iter) -> c_ulong {
    unsafe {
        let mut bvec = rust_helper_iov_iter_bvec(i as *mut bindings::iov_iter);
        let mut res: c_ulong = 0;
        let mut size = rust_helper_iov_iter_count(i);
        let mut skip = (*i).iov_offset;

        loop {
            let mut len = (*bvec).bv_len as usize - skip;
            res |= ((*bvec).bv_offset as c_ulong).wrapping_add(skip as c_ulong);
            if len > size {
                len = size;
            }
            res |= len as c_ulong;
            bvec = bvec.add(1);
            size -= len;
            skip = 0;
            if size == 0 {
                break;
            }
        }
        res
    }
}

/// upstream `iov_iter_alignment` (exported).
#[no_mangle]
pub unsafe extern "C" fn iov_iter_alignment(i: *const bindings::iov_iter) -> c_ulong {
    unsafe {
        if iter_is_ubuf(i) {
            let size = rust_helper_iov_iter_count(i);
            if size != 0 {
                return ((rust_helper_iov_iter_ubuf(i as *mut bindings::iov_iter) as c_ulong)
                    .wrapping_add((*i).iov_offset as c_ulong))
                    | size as c_ulong;
            }
            return 0;
        }

        // An empty iterator may have no segment array at all.
        if rust_helper_iov_iter_count(i) == 0 {
            return 0;
        }

        // iovec and kvec have identical layouts
        if iter_is_iovec(i) || iov_iter_is_kvec(i) {
            return iov_iter_alignment_iovec(i);
        }

        if iov_iter_is_bvec(i) {
            return iov_iter_alignment_bvec(i);
        }

        // With both xarray and folioq types, we're dealing with whole folios.
        if iov_iter_is_folioq(i) {
            return (*i).iov_offset as c_ulong | rust_helper_iov_iter_count(i) as c_ulong;
        }
        if iov_iter_is_xarray(i) {
            return ((rust_helper_iov_iter_xarray_start(i as *mut bindings::iov_iter) as c_ulong)
                .wrapping_add((*i).iov_offset as c_ulong))
                | rust_helper_iov_iter_count(i) as c_ulong;
        }

        0
    }
}
kernel::export_c_symbol!(iov_iter_alignment);

/// upstream `iov_iter_gap_alignment` (exported).
#[no_mangle]
pub unsafe extern "C" fn iov_iter_gap_alignment(i: *const bindings::iov_iter) -> c_ulong {
    unsafe {
        let mut res: c_ulong = 0;
        let mut v: c_ulong = 0;
        let mut size = rust_helper_iov_iter_count(i);

        if iter_is_ubuf(i) {
            return 0;
        }

        if !iter_is_iovec(i) {
            // upstream WARN_ON(!iter_is_iovec(i)) — condition drives return.
            return !0u32 as c_ulong;
        }

        let base_iov = rust_helper_iov_iter_iov(i as *mut bindings::iov_iter);
        let nr_segs = rust_helper_iov_iter_nr_segs(i as *mut bindings::iov_iter);
        let mut k = 0 as c_ulong;
        while k < nr_segs {
            let iov = base_iov.add(k as usize);
            if (*iov).iov_len != 0 {
                let base = (*iov).iov_base as c_ulong;
                if v != 0 {
                    // if not the first one — this start | previous end
                    res |= base | v;
                }
                v = base.wrapping_add((*iov).iov_len as c_ulong);
                if size <= (*iov).iov_len {
                    break;
                }
                size -= (*iov).iov_len;
            }
            k += 1;
        }
        res
    }
}
kernel::export_c_symbol!(iov_iter_gap_alignment);

// get_pages machinery primitives.
#[allow(improper_ctypes)]
extern "C" {
    fn rust_helper_iov_kvmalloc_page_array(count: c_uint) -> *mut *mut bindings::page;
    fn rust_helper_iov_get_page(page: *mut bindings::page);
    fn rust_helper_iov_folio_page(folio: *mut bindings::folio, n: usize) -> *mut bindings::page;
    fn rust_helper_iov_folio_get(folio: *mut bindings::folio);
    fn rust_helper_iov_folio_file_page(folio: *mut bindings::folio, index: c_ulong) -> *mut bindings::page;
    fn rust_helper_iov_xas_load(xas: *mut bindings::xa_state) -> *mut c_void;
    fn rust_helper_iov_xas_reload(xas: *mut bindings::xa_state) -> *mut c_void;
}

/// `want_pages_array` — size the page pointer array, kvmalloc if caller gave none.
#[inline(always)]
unsafe fn want_pages_array(
    res: *mut *mut *mut bindings::page,
    size: usize,
    start: usize,
    maxpages: c_uint,
) -> c_uint {
    unsafe {
        let page_size = rust_helper_iov_page_size();
        let count = ((size + start) + (page_size - 1)) / page_size; // DIV_ROUND_UP
        let mut count = count as c_uint;
        if count > maxpages {
            count = maxpages;
        }
        // upstream WARN_ON(!count) — caller should have prevented that.
        if (*res).is_null() {
            *res = rust_helper_iov_kvmalloc_page_array(count);
            if (*res).is_null() {
                return 0;
            }
        }
        count
    }
}

const EIO: c_int = 5;
const ENOMEM: c_int = 12;

unsafe fn iter_folioq_get_pages(
    iter: *mut bindings::iov_iter,
    ppages: *mut *mut *mut bindings::page,
    maxsize: usize,
    maxpages: c_uint,
    _start_offset: *mut usize,
) -> c_long {
    unsafe {
        let page_size = rust_helper_iov_page_size();
        let mut folioq = rust_helper_iov_iter_folioq(iter);
        let mut slot = rust_helper_iov_iter_folioq_slot(iter) as c_uint;
        let mut extracted = 0usize;
        let mut count = rust_helper_iov_iter_count(iter);
        let mut iov_offset = (*iter).iov_offset;

        if slot >= rust_helper_iov_folioq_nr_slots(folioq) {
            folioq = rust_helper_iov_folioq_next(folioq);
            slot = 0;
            if iov_offset != 0 {
                // upstream WARN_ON(iov_offset != 0) then -EIO
                return -EIO as c_long;
            }
        }

        // upstream `iov_offset & ~PAGE_MASK` — offset-within-page bits.
        let maxpages = want_pages_array(ppages, maxsize, iov_offset & (page_size - 1), maxpages);
        if maxpages == 0 {
            return -ENOMEM as c_long;
        }
        let mut maxpages = maxpages;
        *_start_offset = iov_offset & (page_size - 1);
        let mut pages = *ppages;

        loop {
            let folio = rust_helper_iov_folioq_folio(folioq, slot);
            let offset = iov_offset;
            let fsize = rust_helper_iov_folioq_folio_size(folioq, slot);
            let mut part = page_size - offset % page_size;

            if offset < fsize {
                part = core::cmp::min(part, core::cmp::min(maxsize - extracted, fsize - offset));
                count -= part;
                iov_offset += part;
                extracted += part;

                *pages = rust_helper_iov_folio_page(folio, offset / page_size);
                rust_helper_iov_get_page(*pages);
                pages = pages.add(1);
                maxpages -= 1;
            }

            if maxpages == 0 || extracted >= maxsize {
                break;
            }

            if iov_offset >= fsize {
                iov_offset = 0;
                slot += 1;
                if slot == rust_helper_iov_folioq_nr_slots(folioq)
                    && !rust_helper_iov_folioq_next(folioq).is_null()
                {
                    folioq = rust_helper_iov_folioq_next(folioq);
                    slot = 0;
                }
            }
        }

        rust_helper_iov_iter_set_count(iter, count);
        (*iter).iov_offset = iov_offset;
        rust_helper_iov_iter_set_folioq(iter, folioq);
        rust_helper_iov_iter_set_folioq_slot(iter, slot as c_ulong);
        extracted as c_long
    }
}

/// `iter_xarray_populate_pages` — rcu-protected walk collecting folio pages.
unsafe fn iter_xarray_populate_pages(
    pages: *mut *mut bindings::page,
    xa: *mut bindings::xarray,
    index: c_ulong,
    nr_pages: c_uint,
) -> c_long {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        rust_helper_iov_xas_init(&mut xas, xa, index);
        let mut ret = 0 as c_uint;

        rust_helper_iov_rcu_read_lock();
        // upstream `for (folio = xas_load(&xas); folio; folio = xas_next(&xas))` —
        // xas_load exactly once, then xas_next at every subsequent iteration
        // including after `continue` paths.
        let mut first = true;
        loop {
            let entry = if first {
                first = false;
                rust_helper_iov_xas_load(&mut xas)
            } else {
                rust_helper_iov_xas_next(&mut xas)
            };
            let folio = entry as *mut bindings::folio;
            if entry.is_null() {
                break;
            }
            if rust_helper_iov_xas_retry(&mut xas, entry) {
                continue;
            }

            // Has the folio moved or been split?
            if folio != rust_helper_iov_xas_reload(&mut xas) as *mut bindings::folio {
                rust_helper_iov_xas_reset(&mut xas);
                continue;
            }

            *pages.add(ret as usize) =
                rust_helper_iov_folio_file_page(folio, xas.xa_index as u64);
            rust_helper_iov_folio_get(folio);
            ret += 1;
            if ret == nr_pages {
                break;
            }
        }
        rust_helper_iov_rcu_read_unlock();
        ret as c_long
    }
}

// GUP / page-pinning primitives.
#[allow(improper_ctypes)]
extern "C" {
    fn rust_helper_iov_get_user_pages_fast(
        addr: c_ulong,
        nr_pages: c_int,
        gup_flags: c_uint,
        pages: *mut *mut bindings::page,
    ) -> c_int;
    fn rust_helper_iov_foll_write() -> c_uint;
    fn rust_helper_iov_foll_nofault() -> c_uint;
    fn rust_helper_iov_page_folio(page: *mut bindings::page) -> *mut bindings::folio;
    fn rust_helper_iov_folio_test_slab(folio: *mut bindings::folio) -> bool;
    fn rust_helper_iov_kvfree(ptr: *mut c_void);
}

const EFAULT: c_int = 14;

/// `iov_iter_rw` — header inline: data_source ? WRITE : READ.
#[inline(always)]
unsafe fn iov_iter_rw(i: *const bindings::iov_iter) -> c_uint {
    unsafe {
        if (*i).data_source {
            1
        } else {
            0
        }
    }
}

/// `first_iovec_segment` — locate the first nonempty user segment.
unsafe fn first_iovec_segment(i: *const bindings::iov_iter, size: *mut usize) -> c_ulong {
    unsafe {
        if iter_is_ubuf(i) {
            return (rust_helper_iov_iter_ubuf(i as *mut bindings::iov_iter) as c_ulong)
                .wrapping_add((*i).iov_offset as c_ulong);
        }

        let mut skip = (*i).iov_offset;
        let nr_segs = rust_helper_iov_iter_nr_segs(i as *mut bindings::iov_iter);
        let base = rust_helper_iov_iter_iov(i as *mut bindings::iov_iter);
        let mut k = 0 as c_long;
        while k < nr_segs as c_long {
            let iov = base.add(k as usize);
            let len = (*iov).iov_len - skip;

            if len != 0 {
                if *size > len {
                    *size = len;
                }
                return ((*iov).iov_base as c_ulong).wrapping_add(skip as c_ulong);
            }
            k += 1;
            skip = 0;
        }
        // upstream BUG() — empty iterators never reach here.
        rust_helper_iov_bug();
        0
    }
}

/// `first_bvec_segment` — locate the first bvec page.
unsafe fn first_bvec_segment(
    i: *const bindings::iov_iter,
    size: *mut usize,
    start: *mut usize,
) -> *mut bindings::page {
    unsafe {
        let page_size = rust_helper_iov_page_size();
        let bvec = rust_helper_iov_iter_bvec(i as *mut bindings::iov_iter);
        let mut skip = (*i).iov_offset;

        let len = (*bvec).bv_len as usize - skip;
        if *size > len {
            *size = len;
        }
        skip += (*bvec).bv_offset as usize;
        let page = (*bvec).bv_page.add(skip / page_size);
        *start = skip % page_size;
        page
    }
}

/// `iter_xarray_get_pages` — pin pages covering an xarray range.
unsafe fn iter_xarray_get_pages(
    i: *mut bindings::iov_iter,
    pages: *mut *mut *mut bindings::page,
    mut maxsize: usize,
    maxpages: c_uint,
    _start_offset: *mut usize,
) -> c_long {
    unsafe {
        let page_size = rust_helper_iov_page_size();
        let page_shift = rust_helper_iov_page_shift() as usize;

        let pos = rust_helper_iov_iter_xarray_start(i) + (*i).iov_offset as c_long;
        let index = (pos >> page_shift) as c_ulong;
        let offset = (pos as usize) & (page_size - 1);
        *_start_offset = offset;

        let count = want_pages_array(pages, maxsize, offset, maxpages);
        if count == 0 {
            return -ENOMEM as c_long;
        }
        let nr = iter_xarray_populate_pages(*pages, rust_helper_iov_iter_xarray(i), index, count);
        if nr == 0 {
            return 0;
        }

        maxsize = core::cmp::min((nr as usize) * page_size - offset, maxsize);
        (*i).iov_offset += maxsize;
        rust_helper_iov_iter_set_count(i, rust_helper_iov_iter_count(i) - maxsize);
        maxsize as c_long
    }
}

/// `__iov_iter_get_pages_alloc` — the exported-family engine.
unsafe fn __iov_iter_get_pages_alloc(
    i: *mut bindings::iov_iter,
    pages: *mut *mut *mut bindings::page,
    mut maxsize: usize,
    maxpages: c_uint,
    start: *mut usize,
) -> c_long {
    unsafe {
        let page_size = rust_helper_iov_page_size();
        let mut gup_flags = 0 as c_uint;

        if maxsize > rust_helper_iov_iter_count(i) {
            maxsize = rust_helper_iov_iter_count(i);
        }
        if maxsize == 0 {
            return 0;
        }
        if maxsize > rust_helper_iov_max_rw_count() {
            maxsize = rust_helper_iov_max_rw_count();
        }

        if user_backed_iter(i) {
            if iov_iter_rw(i) != 1 {
                gup_flags |= rust_helper_iov_foll_write();
            }
            if (*i).nofault {
                gup_flags |= rust_helper_iov_foll_nofault();
            }

            let mut ms = maxsize;
            let addr0 = first_iovec_segment(i, &mut ms);
            maxsize = ms;
            *start = (addr0 as usize) % page_size;
            let addr = addr0 & !(page_size as c_ulong - 1);
            let n = want_pages_array(pages, maxsize, *start, maxpages);
            if n == 0 {
                return -ENOMEM as c_long;
            }
            let res = rust_helper_iov_get_user_pages_fast(addr, n as c_int, gup_flags, *pages);
            if res <= 0 {
                return res as c_long;
            }
            maxsize = core::cmp::min(maxsize, (res as usize) * page_size - *start);
            iov_iter_advance(i, maxsize);
            return maxsize as c_long;
        }
        if iov_iter_is_bvec(i) {
            let mut ms = maxsize;
            let page = first_bvec_segment(i, &mut ms, start);
            maxsize = ms;
            let n = want_pages_array(pages, maxsize, *start, maxpages);
            if n == 0 {
                return -ENOMEM as c_long;
            }
            let p = *pages;
            let mut k = 0 as c_uint;
            while k < n {
                let folio = rust_helper_iov_page_folio(page.add(k as usize));
                *p.add(k as usize) = page.add(k as usize);
                if !rust_helper_iov_folio_test_slab(folio) {
                    rust_helper_iov_folio_get(folio);
                }
                k += 1;
            }
            maxsize = core::cmp::min(maxsize, (n as usize) * page_size - *start);
            rust_helper_iov_iter_set_count(i, rust_helper_iov_iter_count(i) - maxsize);
            (*i).iov_offset += maxsize;
            let bvec = rust_helper_iov_iter_bvec(i);
            if (*i).iov_offset == (*bvec).bv_len as usize {
                (*i).iov_offset = 0;
                rust_helper_iov_iter_set_bvec(i, bvec.add(1));
                rust_helper_iov_iter_set_nr_segs(i, rust_helper_iov_iter_nr_segs(i) - 1);
            }
            return maxsize as c_long;
        }
        if iov_iter_is_folioq(i) {
            return iter_folioq_get_pages(i, pages, maxsize, maxpages, start);
        }
        if iov_iter_is_xarray(i) {
            return iter_xarray_get_pages(i, pages, maxsize, maxpages, start);
        }
        -EFAULT as c_long
    }
}

/// upstream `iov_iter_get_pages2` (exported).
#[no_mangle]
pub unsafe extern "C" fn iov_iter_get_pages2(
    i: *mut bindings::iov_iter,
    pages: *mut *mut bindings::page,
    maxsize: usize,
    maxpages: c_uint,
    start: *mut usize,
) -> c_long {
    unsafe {
        if maxpages == 0 {
            return 0;
        }
        if pages.is_null() {
            rust_helper_iov_bug();
        }
        // upstream passes &pages — a local copy of the caller's pointer.
        let mut local = pages;
        __iov_iter_get_pages_alloc(i, &mut local, maxsize, maxpages, start)
    }
}
kernel::export_c_symbol!(iov_iter_get_pages2);

/// upstream `iov_iter_get_pages_alloc2` (exported).
#[no_mangle]
pub unsafe extern "C" fn iov_iter_get_pages_alloc2(
    i: *mut bindings::iov_iter,
    pages: *mut *mut *mut bindings::page,
    maxsize: usize,
    start: *mut usize,
) -> c_long {
    unsafe {
        *pages = core::ptr::null_mut();
        let len = __iov_iter_get_pages_alloc(i, pages, maxsize, !0u32, start);
        if len <= 0 {
            rust_helper_iov_kvfree(*pages as *mut c_void);
            *pages = core::ptr::null_mut();
        }
        len
    }
}
kernel::export_c_symbol!(iov_iter_get_pages_alloc2);

// npages — page-count estimation over segments.
unsafe fn iov_npages(i: *const bindings::iov_iter, maxpages: c_int) -> c_int {
    unsafe {
        let page_size = rust_helper_iov_page_size();
        let mut skip = (*i).iov_offset;
        let mut size = rust_helper_iov_iter_count(i);
        let mut p = rust_helper_iov_iter_iov(i as *mut bindings::iov_iter);
        let mut npages = 0 as c_int;

        while size != 0 {
            let offs = (((*p).iov_base as usize).wrapping_add(skip)) % page_size;
            let len = core::cmp::min((*p).iov_len - skip, size);

            if len != 0 {
                size -= len;
                npages += ((offs + len) + (page_size - 1)) as c_int / page_size as c_int;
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

unsafe fn bvec_npages(i: *const bindings::iov_iter, maxpages: c_int) -> c_int {
    unsafe {
        let page_size = rust_helper_iov_page_size();
        let mut skip = (*i).iov_offset;
        let mut size = rust_helper_iov_iter_count(i);
        let mut p = rust_helper_iov_iter_bvec(i as *mut bindings::iov_iter);
        let mut npages = 0 as c_int;

        while size != 0 {
            let offs = ((*p).bv_offset as usize + skip) % page_size;
            let len = core::cmp::min((*p).bv_len as usize - skip, size);

            size -= len;
            npages += ((offs + len) + (page_size - 1)) as c_int / page_size as c_int;
            if npages > maxpages {
                return maxpages;
            }
            skip = 0;
            p = p.add(1);
        }
        npages
    }
}

/// upstream `iov_iter_npages` (exported).
#[no_mangle]
pub unsafe extern "C" fn iov_iter_npages(i: *const bindings::iov_iter, maxpages: c_int) -> c_int {
    unsafe {
        let page_size = rust_helper_iov_page_size();
        if rust_helper_iov_iter_count(i) == 0 {
            return 0;
        }
        if iter_is_ubuf(i) {
            let base = rust_helper_iov_iter_ubuf(i as *mut bindings::iov_iter) as usize;
            let offs = base.wrapping_add((*i).iov_offset) % page_size;
            let npages = ((offs + rust_helper_iov_iter_count(i)) + (page_size - 1)) / page_size;
            return core::cmp::min(npages as c_int, maxpages);
        }
        // iovec and kvec have identical layouts
        if iter_is_iovec(i) || iov_iter_is_kvec(i) {
            return iov_npages(i, maxpages);
        }
        if iov_iter_is_bvec(i) {
            return bvec_npages(i, maxpages);
        }
        if iov_iter_is_folioq(i) {
            let offset = (*i).iov_offset % page_size;
            let npages = ((offset + rust_helper_iov_iter_count(i)) + (page_size - 1)) / page_size;
            return core::cmp::min(npages as c_int, maxpages);
        }
        if iov_iter_is_xarray(i) {
            let offset = ((rust_helper_iov_iter_xarray_start(i as *mut bindings::iov_iter) as usize)
                .wrapping_add((*i).iov_offset))
                % page_size;
            let npages = ((offset + rust_helper_iov_iter_count(i)) + (page_size - 1)) / page_size;
            return core::cmp::min(npages as c_int, maxpages);
        }
        0
    }
}
kernel::export_c_symbol!(iov_iter_npages);

// import machinery primitives — uaccess window ops and allocation.
#[allow(improper_ctypes)]
extern "C" {
    fn rust_helper_iov_user_access_begin(addr: *const c_void, len: usize) -> bool;
    fn rust_helper_iov_user_access_end();
    /// exact `unsafe_get_user` for a 64-bit value; returns false on fault.
    fn rust_helper_iov_unsafe_get_user_u64(dst: *mut u64, src: *const c_void) -> bool;
    /// exact `unsafe_get_user` for a 32-bit value; returns false on fault.
    fn rust_helper_iov_unsafe_get_user_u32(dst: *mut u32, src: *const c_void) -> bool;
    fn rust_helper_iov_compat_ptr(x: u32) -> *mut c_void;
    fn rust_helper_iov_in_compat_syscall() -> bool;
    fn rust_helper_iov_kmalloc_iovec_array(n: c_ulong) -> *mut bindings::iovec;
    fn rust_helper_iov_kfree(ptr: *mut c_void);
    fn rust_helper_iov_uio_maxiov() -> c_ulong;
}

const EINVAL: c_int = 22;

// error-pointer algebra — exact upstream include/linux/err.h semantics:
// ERR_PTR(err) is a plain (void*)(long)err cast of the already-negative errno;
// PTR_ERR(ptr) is the plain inverse cast; IS_ERR tests the top 4K of memory.
const MAX_ERRNO: usize = 4095;
#[inline(always)]
fn err_ptr(err: c_long) -> *mut c_void {
    err as usize as *mut c_void
}
#[inline(always)]
fn ptr_err(ptr: *const c_void) -> c_long {
    /* exact upstream PTR_ERR: (long)ptr — bit-preserving cast extraction */
    ptr as usize as c_long
}
#[inline(always)]
fn is_err(ptr: *const c_void) -> bool {
    (ptr as usize) >= usize::MAX - (MAX_ERRNO - 1)
}

/// `copy_iovec_from_user` — unchecked-in-window usercopy of the iovec array.
unsafe fn copy_iovec_from_user(
    iov: *mut bindings::iovec,
    uiov: *const bindings::iovec,
    nr_segs: c_ulong,
) -> c_int {
    unsafe {
        let mut ret = -EFAULT;
        if !rust_helper_iov_user_access_begin(
            uiov as *const c_void,
            nr_segs as usize * core::mem::size_of::<bindings::iovec>(),
        ) {
            return -EFAULT;
        }

        let mut uiov = uiov;
        let mut iov = iov;
        let mut segs = nr_segs;
        loop {
            let mut len: u64 = 0;
            let mut buf: u64 = 0;
            // unsafe_get_user(len, &uiov->iov_len, uaccess_end)
            if !rust_helper_iov_unsafe_get_user_u64(
                &mut len,
                core::ptr::addr_of!((*uiov).iov_len) as *const c_void,
            ) {
                rust_helper_iov_user_access_end();
                return ret;
            }
            if !rust_helper_iov_unsafe_get_user_u64(
                &mut buf,
                core::ptr::addr_of!((*uiov).iov_base) as *const c_void,
            ) {
                rust_helper_iov_user_access_end();
                return ret;
            }

            // check for size_t not fitting in ssize_t ..
            if (len as i64) < 0 {
                ret = -EINVAL;
                rust_helper_iov_user_access_end();
                return ret;
            }
            (*iov).iov_base = buf as *mut c_void;
            (*iov).iov_len = len as usize;

            uiov = uiov.add(1);
            iov = iov.add(1);
            segs -= 1;
            if segs == 0 {
                break;
            }
        }

        rust_helper_iov_user_access_end();
        0
    }
}

/// `copy_compat_iovec_from_user` — 32-bit compat iovec array copy.
/// compat layout: iov_base (u32) at 0, iov_len (compat_ssize_t, signed) at 4.
unsafe fn copy_compat_iovec_from_user(
    iov: *mut bindings::iovec,
    uvec: *const c_void,
    nr_segs: u32,
) -> c_int {
    unsafe {
        let mut ret = -EFAULT;
        let uiov = uvec as *const u8;
        if !rust_helper_iov_user_access_begin(uiov as *const c_void, nr_segs as usize * 8) {
            return -EFAULT;
        }

        let mut i = 0u32;
        while i < nr_segs {
            let entry = uiov.add(i as usize * 8);
            let mut len: u32 = 0;
            let mut buf: u32 = 0;
            // unsafe_get_user(len, &uiov[i].iov_len, uaccess_end) — iov_len at +4
            if !rust_helper_iov_unsafe_get_user_u32(
                &mut len,
                entry.add(4) as *const c_void,
            ) {
                rust_helper_iov_user_access_end();
                return ret;
            }
            // unsafe_get_user(buf, &uiov[i].iov_base, uaccess_end) — iov_base at +0
            if !rust_helper_iov_unsafe_get_user_u32(&mut buf, entry as *const c_void) {
                rust_helper_iov_user_access_end();
                return ret;
            }

            // check for compat_size_t not fitting in compat_ssize_t ..
            if (len as i32) < 0 {
                ret = -EINVAL;
                rust_helper_iov_user_access_end();
                return ret;
            }
            let kvp = iov.add(i as usize);
            (*kvp).iov_base = rust_helper_iov_compat_ptr(buf);
            (*kvp).iov_len = len as usize;
            i += 1;
        }

        rust_helper_iov_user_access_end();
        0
    }
}

/// upstream `iovec_from_user` — allocate-or-fastpath + copy the user iovec array.
#[no_mangle]
pub unsafe extern "C" fn iovec_from_user(
    uvec: *const bindings::iovec,
    nr_segs: c_ulong,
    fast_segs: c_ulong,
    fast_iov: *mut bindings::iovec,
    compat: bool,
) -> *mut bindings::iovec {
    unsafe {
        let mut iov = fast_iov;

        // SuS says "The readv() function *may* fail if the iovcnt argument was
        // less than or equal to 0, or greater than {IOV_MAX}. Linux has
        // traditionally returned zero for zero segments, so...
        if nr_segs == 0 {
            return iov;
        }
        if nr_segs > rust_helper_iov_uio_maxiov() {
            return err_ptr(-EINVAL as c_long) as *mut bindings::iovec;
        }
        if nr_segs > fast_segs {
            iov = rust_helper_iov_kmalloc_iovec_array(nr_segs);
            if iov.is_null() {
                return err_ptr(-ENOMEM as c_long) as *mut bindings::iovec;
            }
        }

        let ret = if compat {
            copy_compat_iovec_from_user(iov, uvec as *const c_void, nr_segs as u32)
        } else {
            copy_iovec_from_user(iov, uvec, nr_segs)
        };
        if ret != 0 {
            if iov != fast_iov {
                rust_helper_iov_kfree(iov as *mut c_void);
            }
            return err_ptr(ret as c_long) as *mut bindings::iovec;
        }

        iov
    }
}

/// `iov_iter_ubuf` — header-inline constructor replicated.
#[inline(always)]
unsafe fn iov_iter_ubuf_init(
    i: *mut bindings::iov_iter,
    direction: c_uint,
    buf: *mut c_void,
    count: usize,
) {
    unsafe {
        core::ptr::write_bytes(i as *mut u8, 0, core::mem::size_of::<bindings::iov_iter>());
        (*i).iter_type = ITER_UBUF;
        (*i).data_source = direction != 0;
        rust_helper_iov_iter_set_ubuf(i, buf);
        rust_helper_iov_iter_set_count(i, count);
        rust_helper_iov_iter_set_nr_segs(i, 1);
    }
}

/// upstream `import_ubuf` (exported).
#[no_mangle]
pub unsafe extern "C" fn import_ubuf(
    rw: c_int,
    buf: *mut c_void,
    mut len: usize,
    i: *mut bindings::iov_iter,
) -> c_int {
    unsafe {
        if len > rust_helper_iov_max_rw_count() {
            len = rust_helper_iov_max_rw_count();
        }
        if !rust_helper_iov_access_ok(buf, len) {
            return -EFAULT;
        }
        iov_iter_ubuf_init(i, rw as c_uint, buf, len);
        0
    }
}
kernel::export_c_symbol_gpl!(import_ubuf);

/// `__import_iovec_ubuf` — single-segment import as ITER_UBUF.
unsafe fn __import_iovec_ubuf(
    type_: c_int,
    uvec: *const bindings::iovec,
    iovp: *mut *mut bindings::iovec,
    i: *mut bindings::iov_iter,
    compat: bool,
) -> c_long {
    unsafe {
        let iov = *iovp;
        *iovp = core::ptr::null_mut();

        let ret = if compat {
            copy_compat_iovec_from_user(iov, uvec as *const c_void, 1)
        } else {
            copy_iovec_from_user(iov, uvec, 1)
        };
        if ret != 0 {
            return ret as c_long;
        }

        let ret2 = import_ubuf(type_, (*iov).iov_base, (*iov).iov_len, i);
        if ret2 != 0 {
            return ret2 as c_long;
        }
        rust_helper_iov_iter_count(i) as c_long
    }
}

/// upstream `__import_iovec` — the multi-segment import engine.
#[no_mangle]
pub unsafe extern "C" fn __import_iovec(
    type_: c_int,
    uvec: *const bindings::iovec,
    nr_segs: c_ulong,
    fast_segs: c_uint,
    iovp: *mut *mut bindings::iovec,
    i: *mut bindings::iov_iter,
    compat: bool,
) -> c_long {
    unsafe {
        let mut total_len = 0usize;
        let max_rw = rust_helper_iov_max_rw_count();

        if nr_segs == 1 {
            return __import_iovec_ubuf(type_, uvec, iovp, i, compat);
        }

        let iov = iovec_from_user(uvec, nr_segs, fast_segs as c_ulong, *iovp, compat);
        if is_err(iov as *const c_void) {
            *iovp = core::ptr::null_mut();
            return ptr_err(iov as *const c_void);
        }

        // According to the Single Unix Specification we should return EINVAL
        // if an element length is < 0 when cast to ssize_t or if the total
        // length would overflow the ssize_t return value. Linux caps all
        // read/write calls to MAX_RW_COUNT and avoids the overflow case.
        let mut seg = 0 as c_ulong;
        while seg < nr_segs {
            let ent = iov.add(seg as usize);
            let mut len = (*ent).iov_len;

            if !rust_helper_iov_access_ok((*ent).iov_base, len) {
                if iov != *iovp {
                    rust_helper_iov_kfree(iov as *mut c_void);
                }
                *iovp = core::ptr::null_mut();
                return -EFAULT as c_long;
            }

            if len > max_rw - total_len {
                len = max_rw - total_len;
                (*ent).iov_len = len;
            }
            total_len += len;
            seg += 1;
        }

        iov_iter_init(i, type_ as c_uint, iov, nr_segs, total_len);
        if iov == *iovp {
            *iovp = core::ptr::null_mut();
        } else {
            *iovp = iov;
        }
        total_len as c_long
    }
}

/// upstream `import_iovec` (exported).
#[no_mangle]
pub unsafe extern "C" fn import_iovec(
    type_: c_int,
    uvec: *const bindings::iovec,
    nr_segs: c_ulong,
    fast_segs: c_uint,
    iovp: *mut *mut bindings::iovec,
    i: *mut bindings::iov_iter,
) -> c_long {
    unsafe {
        __import_iovec(
            type_,
            uvec,
            nr_segs,
            fast_segs,
            iovp,
            i,
            rust_helper_iov_in_compat_syscall(),
        )
    }
}
kernel::export_c_symbol!(import_iovec);

// duplication / restore primitives.
#[allow(improper_ctypes)]
extern "C" {
    fn rust_helper_iov_kmemdup_array_iovec(src: *const bindings::iovec, n: c_ulong, gfp: c_uint) -> *mut bindings::iovec;
    fn rust_helper_iov_kmemdup_array_bvec(src: *const bindings::bio_vec, n: c_ulong, gfp: c_uint) -> *mut bindings::bio_vec;
}

/// upstream `dup_iter` (exported).
#[no_mangle]
pub unsafe extern "C" fn dup_iter(
    new: *mut bindings::iov_iter,
    old: *mut bindings::iov_iter,
    flags: c_uint,
) -> *const c_void {
    unsafe {
        core::ptr::copy_nonoverlapping(
            old as *const u8,
            new as *mut u8,
            core::mem::size_of::<bindings::iov_iter>(),
        );
        if iov_iter_is_bvec(new) {
            let dup = rust_helper_iov_kmemdup_array_bvec(
                rust_helper_iov_iter_bvec(new),
                rust_helper_iov_iter_nr_segs(new),
                flags,
            );
            rust_helper_iov_iter_set_bvec(new, dup);
            return dup as *const c_void;
        } else if iov_iter_is_kvec(new) || iter_is_iovec(new) {
            // iovec and kvec have identical layout
            let dup = rust_helper_iov_kmemdup_array_iovec(
                rust_helper_iov_iter_iov(new),
                rust_helper_iov_iter_nr_segs(new),
                flags,
            );
            rust_helper_iov_iter_set_iov(new, dup);
            return dup as *const c_void;
        }
        core::ptr::null()
    }
}
kernel::export_c_symbol!(dup_iter);

/// upstream `iov_iter_restore` — restore a saved cursor state.
#[no_mangle]
pub unsafe extern "C" fn iov_iter_restore(
    i: *mut bindings::iov_iter,
    state: *const bindings::iov_iter_state,
) {
    unsafe {
        // upstream WARN_ON_ONCE composite — condition drives the early return.
        if !iov_iter_is_bvec(i) && !iter_is_iovec(i) && !iter_is_ubuf(i) && !iov_iter_is_kvec(i) {
            return;
        }
        (*i).iov_offset = (*state).iov_offset;
        rust_helper_iov_iter_set_count(i, rust_helper_iov_iter_count(state as *mut bindings::iov_iter));
        if iter_is_ubuf(i) {
            return;
        }
        // For the *vec iters, nr_segs + iov is constant — one is deductible
        // from the other. ITER_KVEC/ITER_IOVEC share struct layout; ITER_BVEC
        // is handled separately since its size may differ.
        let saved_segs = rust_helper_iov_iter_nr_segs(state as *mut bindings::iov_iter);
        let cur_segs = rust_helper_iov_iter_nr_segs(i);
        if iov_iter_is_bvec(i) {
            let cur = rust_helper_iov_iter_bvec(i);
            rust_helper_iov_iter_set_bvec(i, cur.sub((saved_segs.wrapping_sub(cur_segs)) as usize));
        } else {
            let cur = rust_helper_iov_iter_iov(i);
            rust_helper_iov_iter_set_iov(i, cur.sub((saved_segs.wrapping_sub(cur_segs)) as usize));
        }
        rust_helper_iov_iter_set_nr_segs(i, saved_segs);
    }
}
// EXPORT_SYMBOL_FOR_MODULES exact emission: __EXPORT_SYMBOL(sym, "GPL",
// "module:" mods) — GPL license + module-scoped namespace; no macro
// variant exists in rust/kernel/export.rs — emitted directly.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_iov_iter_restore:",
    ".asciz \"GPL\"",
    ".ascii \"module:vmw_vsock_virtio_transport_common\0\"",
    ".balign 8",
    ".quad iov_iter_restore",
    ".previous",
);

// extraction primitives.
#[allow(improper_ctypes)]
extern "C" {
    fn rust_helper_iov_pin_user_pages_fast(
        addr: c_ulong,
        nr_pages: c_int,
        gup_flags: c_uint,
        pages: *mut *mut bindings::page,
    ) -> c_int;
    fn rust_helper_iov_foll_pci_p2pdma() -> c_uint;
    fn rust_helper_iov_iter_allow_p2pdma() -> c_uint;
}

/// `iov_iter_extract_folioq_pages` — collect folioq pages without pinning.
unsafe fn iov_iter_extract_folioq_pages(
    i: *mut bindings::iov_iter,
    pages: *mut *mut *mut bindings::page,
    maxsize: usize,
    maxpages: c_uint,
    _extraction_flags: c_uint,
    offset0: *mut usize,
) -> c_long {
    unsafe {
        let page_size = rust_helper_iov_page_size();
        let mut folioq = rust_helper_iov_iter_folioq(i);
        let mut nr = 0 as c_uint;
        let mut extracted = 0usize;
        let mut slot = rust_helper_iov_iter_folioq_slot(i) as c_uint;

        if slot >= rust_helper_iov_folioq_nr_slots(folioq) {
            folioq = rust_helper_iov_folioq_next(folioq);
            slot = 0;
            if (*i).iov_offset != 0 {
                // upstream WARN_ON then -EIO
                return -EIO as c_long;
            }
        }

        let offset = (*i).iov_offset & (page_size - 1);
        *offset0 = offset;

        let maxpages = want_pages_array(pages, maxsize, offset, maxpages);
        if maxpages == 0 {
            return -ENOMEM as c_long;
        }
        let p = *pages;

        loop {
            let folio = rust_helper_iov_folioq_folio(folioq, slot);
            let offset2 = (*i).iov_offset;
            let fsize = rust_helper_iov_folioq_folio_size(folioq, slot);
            let mut part = page_size - offset2 % page_size;

            if offset2 < fsize {
                part = core::cmp::min(part, core::cmp::min(maxsize - extracted, fsize - offset2));
                rust_helper_iov_iter_set_count(i, rust_helper_iov_iter_count(i) - part);
                (*i).iov_offset += part;
                extracted += part;

                *p.add(nr as usize) = rust_helper_iov_folio_page(folio, offset2 / page_size);
                nr += 1;
            }

            if nr >= maxpages || extracted >= maxsize {
                break;
            }

            if (*i).iov_offset >= fsize {
                (*i).iov_offset = 0;
                slot += 1;
                if slot == rust_helper_iov_folioq_nr_slots(folioq)
                    && !rust_helper_iov_folioq_next(folioq).is_null()
                {
                    folioq = rust_helper_iov_folioq_next(folioq);
                    slot = 0;
                }
            }
        }

        rust_helper_iov_iter_set_folioq(i, folioq);
        rust_helper_iov_iter_set_folioq_slot(i, slot as c_ulong);
        extracted as c_long
    }
}

/// `iov_iter_extract_xarray_pages` — collect xarray folio pages under rcu.
unsafe fn iov_iter_extract_xarray_pages(
    i: *mut bindings::iov_iter,
    pages: *mut *mut *mut bindings::page,
    mut maxsize: usize,
    maxpages: c_uint,
    _extraction_flags: c_uint,
    offset0: *mut usize,
) -> c_long {
    unsafe {
        let page_size = rust_helper_iov_page_size();
        let page_shift = rust_helper_iov_page_shift() as usize;
        let mut nr = 0 as c_uint;
        let pos = rust_helper_iov_iter_xarray_start(i) + (*i).iov_offset as c_long;
        let will_alloc = (*pages).is_null();
        let mut xas: bindings::xa_state = core::mem::zeroed();
        rust_helper_iov_xas_init(&mut xas, rust_helper_iov_iter_xarray(i), (pos >> page_shift) as c_ulong);

        let offset = (pos as usize) & (page_size - 1);
        *offset0 = offset;

        let maxpages = want_pages_array(pages, maxsize, offset, maxpages);
        if maxpages == 0 {
            return -ENOMEM as c_long;
        }
        let p = *pages;

        rust_helper_iov_rcu_read_lock();
        let mut first = true;
        loop {
            let entry = if first {
                first = false;
                rust_helper_iov_xas_load(&mut xas)
            } else {
                rust_helper_iov_xas_next(&mut xas)
            };
            let folio = entry as *mut bindings::folio;
            if entry.is_null() {
                break;
            }
            if rust_helper_iov_xas_retry(&mut xas, entry) {
                continue;
            }

            // Has the folio moved or been split?
            if folio != rust_helper_iov_xas_reload(&mut xas) as *mut bindings::folio {
                rust_helper_iov_xas_reset(&mut xas);
                continue;
            }

            *p.add(nr as usize) = rust_helper_iov_folio_file_page(folio, xas.xa_index as u64);
            nr += 1;
            if nr == maxpages {
                break;
            }
        }
        rust_helper_iov_rcu_read_unlock();

        if nr == 0 {
            if will_alloc {
                rust_helper_iov_kvfree(*pages as *mut c_void);
                *pages = core::ptr::null_mut();
            }
            return 0;
        }

        maxsize = core::cmp::min((nr as usize) * page_size - offset, maxsize);
        iov_iter_advance(i, maxsize);
        maxsize as c_long
    }
}

/// `iov_iter_extract_user_pages` — pin user pages for extraction.
unsafe fn iov_iter_extract_user_pages(
    i: *mut bindings::iov_iter,
    pages: *mut *mut *mut bindings::page,
    mut maxsize: usize,
    maxpages: c_uint,
    extraction_flags: c_uint,
    offset0: *mut usize,
) -> c_long {
    unsafe {
        let page_size = rust_helper_iov_page_size();
        let mut gup_flags = 0 as c_uint;
        let will_alloc = (*pages).is_null();

        if !(*i).data_source {
            // data_source == ITER_DEST — writing to user memory.
            gup_flags |= rust_helper_iov_foll_write();
        }
        if extraction_flags & rust_helper_iov_iter_allow_p2pdma() != 0 {
            gup_flags |= rust_helper_iov_foll_pci_p2pdma();
        }
        if (*i).nofault {
            gup_flags |= rust_helper_iov_foll_nofault();
        }

        let mut ms = maxsize;
        let addr0 = first_iovec_segment(i, &mut ms);
        maxsize = ms;
        let offset = (addr0 as usize) % page_size;
        *offset0 = offset;
        let addr = addr0 & !(page_size as c_ulong - 1);
        let maxpages = want_pages_array(pages, maxsize, offset, maxpages);
        if maxpages == 0 {
            return -ENOMEM as c_long;
        }
        let res = rust_helper_iov_pin_user_pages_fast(addr, maxpages as c_int, gup_flags, *pages);
        if res <= 0 {
            if will_alloc {
                rust_helper_iov_kvfree(*pages as *mut c_void);
                *pages = core::ptr::null_mut();
            }
            return res as c_long;
        }

        maxsize = core::cmp::min(maxsize, (res as usize) * page_size - offset);
        iov_iter_advance(i, maxsize);
        maxsize as c_long
    }
}

/// upstream `iov_iter_extract_pages` (exported) — the extraction dispatcher.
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
        let maxsize = core::cmp::min(
            core::cmp::min(maxsize, rust_helper_iov_iter_count(i)),
            rust_helper_iov_max_rw_count(),
        );
        if maxsize == 0 {
            return 0;
        }

        if user_backed_iter(i) {
            return iov_iter_extract_user_pages(i, pages, maxsize, maxpages, extraction_flags, offset0);
        }
        if iov_iter_is_kvec(i) {
            return iov_iter_extract_kvec_pages(i, pages, maxsize, maxpages, extraction_flags, offset0);
        }
        if iov_iter_is_bvec(i) {
            return iov_iter_extract_bvec_pages(i, pages, maxsize, maxpages, extraction_flags, offset0);
        }
        if iov_iter_is_folioq(i) {
            return iov_iter_extract_folioq_pages(i, pages, maxsize, maxpages, extraction_flags, offset0);
        }
        if iov_iter_is_xarray(i) {
            return iov_iter_extract_xarray_pages(i, pages, maxsize, maxpages, extraction_flags, offset0);
        }
        -EFAULT as c_long
    }
}
kernel::export_c_symbol_gpl!(iov_iter_extract_pages);

// address-translation primitives for kvec extraction.
#[allow(improper_ctypes)]
extern "C" {
    fn rust_helper_iov_is_vmalloc_or_module_addr(addr: *const c_void) -> bool;
    fn rust_helper_iov_vmalloc_to_page(addr: *const c_void) -> *mut bindings::page;
    fn rust_helper_iov_virt_to_page(addr: *const c_void) -> *mut bindings::page;
}

/// `iov_iter_extract_kvec_pages` — translate kernel virtual segments to pages.
unsafe fn iov_iter_extract_kvec_pages(
    i: *mut bindings::iov_iter,
    pages: *mut *mut *mut bindings::page,
    maxsize: usize,
    maxpages: c_uint,
    _extraction_flags: c_uint,
    offset0: *mut usize,
) -> c_long {
    unsafe {
        let page_size = rust_helper_iov_page_size();
        let mut skip = (*i).iov_offset;

        let size;
        loop {
            if rust_helper_iov_iter_nr_segs(i) == 0 {
                return 0;
            }
            let kv = rust_helper_iov_iter_kvec(i);
            let sz = core::cmp::min(maxsize, (*kv).iov_len - skip);
            if sz != 0 {
                size = sz;
                break;
            }
            (*i).iov_offset = 0;
            rust_helper_iov_iter_set_nr_segs(i, rust_helper_iov_iter_nr_segs(i) - 1);
            rust_helper_iov_iter_set_kvec(i, kv.add(1));
            skip = 0;
        }

        let kv = rust_helper_iov_iter_kvec(i);
        let mut kaddr = ((*kv).iov_base as *mut u8).add(skip);
        let offset = (kaddr as usize) & (page_size - 1);
        *offset0 = offset;

        let maxpages = want_pages_array(pages, size, offset, maxpages);
        if maxpages == 0 {
            return -ENOMEM as c_long;
        }
        let p = *pages;

        kaddr = kaddr.sub(offset);
        let mut len = offset + size;
        // upstream: pure counted loop `for (k = 0; k < maxpages; k++)` — no len break.
        let mut k = 0 as c_uint;
        while k < maxpages {
            let seg = core::cmp::min(len, page_size);

            let page = if rust_helper_iov_is_vmalloc_or_module_addr(kaddr as *const c_void) {
                rust_helper_iov_vmalloc_to_page(kaddr as *const c_void)
            } else {
                rust_helper_iov_virt_to_page(kaddr as *const c_void)
            };

            *p.add(k as usize) = page;
            len -= seg;
            kaddr = kaddr.add(page_size);
            k += 1;
        }

        let size = core::cmp::min(size, maxpages as usize * page_size - offset);
        iov_iter_advance(i, size);
        size as c_long
    }
}

// bvec iterator primitives (linux/bvec.h inlines).
#[allow(improper_ctypes)]
extern "C" {
    fn rust_helper_iov_bvec_iter_bvec(bvec: *const bindings::bio_vec, bi: *const bindings::bvec_iter) -> bindings::bio_vec;
    fn rust_helper_iov_bvec_iter_advance_single(bvec: *const bindings::bio_vec, bi: *mut bindings::bvec_iter, bytes: c_uint);
}

/// `iov_iter_extract_bvec_pages` — page-aligned extraction over bvec segments.
unsafe fn iov_iter_extract_bvec_pages(
    i: *mut bindings::iov_iter,
    pages: *mut *mut *mut bindings::page,
    maxsize: usize,
    maxpages: c_uint,
    _extraction_flags: c_uint,
    offset0: *mut usize,
) -> c_long {
    unsafe {
        let page_size = rust_helper_iov_page_size();
        let mut skip = (*i).iov_offset;
        let mut size = 0usize;
        let mut k = 0 as c_int;

        if rust_helper_iov_iter_nr_segs(i) == 0 {
            return 0;
        }

        let mut cur_bvec = rust_helper_iov_iter_bvec(i);
        if (*i).iov_offset == (*cur_bvec).bv_len as usize {
            (*i).iov_offset = 0;
            rust_helper_iov_iter_set_nr_segs(i, rust_helper_iov_iter_nr_segs(i) - 1);
            cur_bvec = cur_bvec.add(1);
            rust_helper_iov_iter_set_bvec(i, cur_bvec);
            skip = 0;
        }
        let mut bi: bindings::bvec_iter = core::mem::zeroed();
        bi.bi_idx = 0;
        bi.bi_size = maxsize as c_uint;
        bi.bi_offset = skip as c_uint;

        let maxpages = want_pages_array(pages, maxsize, skip, maxpages);
        if maxpages == 0 {
            return -ENOMEM as c_long;
        }

        while bi.bi_size != 0 && (bi.bi_idx as c_ulong) < rust_helper_iov_iter_nr_segs(i) {
            let bv = rust_helper_iov_bvec_iter_bvec(cur_bvec, &bi);

            // The iov_iter_extract_pages interface only allows an offset into
            // the first page. Break out if we see an offset into subsequent
            // pages; the caller will have to call again for the remainder.
            if k != 0 {
                if bv.bv_offset != 0 {
                    break;
                }
            } else {
                *offset0 = bv.bv_offset as usize;
            }

            *(*pages).add(k as usize) = bv.bv_page;
            k += 1;
            size += bv.bv_len as usize;

            if k >= maxpages as c_int {
                break;
            }

            // We are done when the end of the bvec doesn't align to a page
            // boundary as that would create a hole in the returned space.
            if bv.bv_offset as usize + bv.bv_len as usize != page_size {
                break;
            }

            rust_helper_iov_bvec_iter_advance_single(cur_bvec, &mut bi, bv.bv_len);
        }

        iov_iter_advance(i, size);
        size as c_long
    }
}

// extract_bvecs bio primitives.
#[allow(improper_ctypes)]
extern "C" {
    fn rust_helper_iov_folio_page_idx(folio: *mut bindings::folio, page: *mut bindings::page) -> c_long;
    fn rust_helper_iov_bvec_set_page(bv: *mut bindings::bio_vec, page: *mut bindings::page, len: c_uint, offset: c_uint);
    fn rust_helper_iov_zone_device_pages_have_same_pgmap(a: *mut bindings::page, b: *mut bindings::page) -> bool;
    fn rust_helper_iov_iter_extract_will_pin(i: *const bindings::iov_iter) -> bool;
    fn rust_helper_iov_unpin_user_page(page: *mut bindings::page);
}

/// `get_contig_folio_len` — length of same-folio contiguous page run.
unsafe fn get_contig_folio_len(
    pages: *mut *mut bindings::page,
    num_pages: *mut c_uint,
    mut left: usize,
    offset: usize,
) -> usize {
    unsafe {
        let page_size = rust_helper_iov_page_size();
        let folio = rust_helper_iov_page_folio(*pages.add(0));
        let mut contig_sz = core::cmp::min(page_size - offset, left);

        let folio_offset = page_size * rust_helper_iov_folio_page_idx(folio, *pages.add(0)) as usize + offset;
        let len = core::cmp::min(rust_helper_iov_folio_size(folio) - folio_offset, left);

        // We might COW a single page in the middle of a large folio, so we
        // have to check that all pages belong to the same folio.
        left -= contig_sz;
        let max_pages = ((offset + len) + (page_size - 1)) / page_size;
        let mut i = 1 as c_uint;
        while i < max_pages as c_uint {
            let next = core::cmp::min(page_size, left);

            if rust_helper_iov_page_folio(*pages.add(i as usize)) != folio
                || *pages.add(i as usize) != (*pages.add(i as usize - 1)).add(1)
            {
                break;
            }
            contig_sz += next;
            left -= next;
            i += 1;
        }

        *num_pages = i;
        contig_sz
    }
}

/// upstream `iov_iter_extract_bvecs` (exported).
#[no_mangle]
pub unsafe extern "C" fn iov_iter_extract_bvecs(
    iter: *mut bindings::iov_iter,
    bv: *mut bindings::bio_vec,
    max_size: usize,
    nr_vecs: *mut c_ushort,
    max_vecs: c_ushort,
    mem_align_mask: c_uint,
    extraction_flags: c_uint,
) -> c_long {
    unsafe {
        let page_size = rust_helper_iov_page_size();
        let entries_left = max_vecs - *nr_vecs;
        let mut i = 0usize;
        let mut offset = 0usize;

        // DMA engines typically have both memory address and length alignment
        // requirements, so check these against the alignment mask. For UBUF,
        // IOVEC and KVEC, only the current segment will be extracted from; for
        // everything else we might extract from multiple segments.
        if iter_is_ubuf(iter) || iter_is_iovec(iter) || iov_iter_is_kvec(iter) {
            let iov = rust_helper_iov_iter_iov(iter);
            // iter_iov_addr / iter_iov_len header-inline expansions.
            let start = if iter_is_ubuf(iter) {
                (rust_helper_iov_iter_ubuf(iter) as c_ulong).wrapping_add((*iter).iov_offset as c_ulong)
            } else {
                ((*iov).iov_base as c_ulong).wrapping_add((*iter).iov_offset as c_ulong)
            };
            let seglen = if iter_is_ubuf(iter) {
                rust_helper_iov_iter_count(iter)
            } else {
                (*iov).iov_len - (*iter).iov_offset
            };
            if ((start | seglen as c_ulong) & mem_align_mask as c_ulong) != 0 {
                return -EINVAL as c_long;
            }
        } else if (iov_iter_alignment(iter) & mem_align_mask as c_ulong) != 0 {
            return -EINVAL as c_long;
        }

        // Move page array up in the allocated memory for the bio vecs as far
        // as possible so that we can start filling biovecs from the beginning
        // without overwriting the temporary page array.
        let ptrs_per_bvec =
            core::mem::size_of::<bindings::bio_vec>() / core::mem::size_of::<*mut bindings::page>();
        let mut pages = bv.add(*nr_vecs as usize) as *mut *mut bindings::page;
        pages = pages.add(entries_left as usize * (ptrs_per_bvec - 1));

        let size = iov_iter_extract_pages(
            iter,
            &mut pages,
            max_size,
            entries_left as c_uint,
            extraction_flags,
            &mut offset,
        );
        if size <= 0 {
            return if size != 0 { size } else { -EFAULT as c_long };
        }

        let nr_pages = ((offset + size as usize) + (page_size - 1)) / page_size;
        let mut left = size as usize;
        while left > 0 {
            let mut nr_to_add = 0 as c_uint;

            if *nr_vecs > 0
                && !rust_helper_iov_zone_device_pages_have_same_pgmap(
                    (*bv.add(*nr_vecs as usize - 1)).bv_page,
                    *pages.add(i),
                )
            {
                break;
            }

            let len = get_contig_folio_len(pages.add(i), &mut nr_to_add, left, offset);
            rust_helper_iov_bvec_set_page(
                bv.add(*nr_vecs as usize),
                *pages.add(i),
                len as c_uint,
                offset as c_uint,
            );
            i += nr_to_add as usize;
            *nr_vecs += 1;
            offset = 0;
            left -= len;
        }

        iov_iter_revert(iter, left);
        if rust_helper_iov_iter_extract_will_pin(iter) {
            while i < nr_pages {
                rust_helper_iov_unpin_user_page(*pages.add(i));
                i += 1;
            }
        }
        (size as usize - left) as c_long
    }
}
kernel::export_c_symbol_gpl!(iov_iter_extract_bvecs);

// ---------------------------------------------------------------------------
// Embedded KUnit tests — in-kernel behavioral validation of the iterate engines
// and cursor arithmetic using kernel-backed iterators (no user memory needed).
// ---------------------------------------------------------------------------
#[kunit_tests(iov_iter_rust)]
mod tests {
    use super::*;

    /// kvec copy round-trip: source kvec -> _copy_from_iter -> dest buffer,
    /// then kvec-backed dest iter -> _copy_to_iter -> compare buffer.
    #[test]
    fn kvec_copy_roundtrip() {
        let src_data: [u8; 64] = [0x5au8; 64];
        let mut mid: [u8; 64] = [0; 64];
        let mut out: [u8; 64] = [0; 64];

        let mut src_kv: bindings::kvec = unsafe { core::mem::zeroed() };
        src_kv.iov_base = src_data.as_ptr() as *mut c_void;
        src_kv.iov_len = 64;

        let mut it: bindings::iov_iter = unsafe { core::mem::zeroed() };
        unsafe {
            // source iterator: data_source = WRITE (data drawn out of the iter)
            iov_iter_kvec(&mut it, 1, &src_kv, 1, 64);
            let n = _copy_from_iter(mid.as_mut_ptr() as *mut c_void, 64, &mut it);
            assert_eq!(n, 64);
            assert_eq!(rust_helper_iov_iter_count(&mut it), 0);
        }

        let mut dst_kv: bindings::kvec = unsafe { core::mem::zeroed() };
        dst_kv.iov_base = out.as_mut_ptr() as *mut c_void;
        dst_kv.iov_len = 64;

        let mut it2: bindings::iov_iter = unsafe { core::mem::zeroed() };
        unsafe {
            // dest iterator: data_source = READ (data injected into the iter)
            iov_iter_kvec(&mut it2, 0, &dst_kv, 1, 64);
            let n = _copy_to_iter(mid.as_ptr() as *const c_void, 64, &mut it2);
            assert_eq!(n, 64);
        }
        assert_eq!(out, src_data);
    }

    /// multi-segment kvec iteration crosses segment boundaries transparently.
    #[test]
    fn kvec_multiseg_copy() {
        let a: [u8; 16] = [0x11u8; 16];
        let b: [u8; 16] = [0x22u8; 16];
        let mut buf: [u8; 32] = [0; 32];

        let mut kvs: [bindings::kvec; 2] = unsafe { core::mem::zeroed() };
        kvs[0].iov_base = a.as_ptr() as *mut c_void;
        kvs[0].iov_len = 16;
        kvs[1].iov_base = b.as_ptr() as *mut c_void;
        kvs[1].iov_len = 16;

        let mut it: bindings::iov_iter = unsafe { core::mem::zeroed() };
        unsafe {
            iov_iter_kvec(&mut it, 1, kvs.as_ptr(), 2, 32);
            let n = _copy_from_iter(buf.as_mut_ptr() as *mut c_void, 32, &mut it);
            assert_eq!(n, 32);
            // full consumption walks the cursor past the final segment —
            // upstream iterate_kvec advances p and decrements nr_segs for each
            // fully-consumed segment even when len reaches zero exactly.
            assert_eq!(rust_helper_iov_iter_nr_segs(&mut it), 0);
        }
        assert_eq!(&buf[..16], &a[..]);
        assert_eq!(&buf[16..], &b[..]);
    }

    /// advance/revert symmetry: advancing then reverting restores the cursor.
    #[test]
    fn advance_revert_roundtrip() {
        let data: [u8; 48] = [0x77u8; 48];
        let mut kv: bindings::kvec = unsafe { core::mem::zeroed() };
        kv.iov_base = data.as_ptr() as *mut c_void;
        kv.iov_len = 48;

        let mut it: bindings::iov_iter = unsafe { core::mem::zeroed() };
        unsafe {
            iov_iter_kvec(&mut it, 1, &kv, 1, 48);
            iov_iter_advance(&mut it, 20);
            assert_eq!(rust_helper_iov_iter_count(&mut it), 28);
            assert_eq!(it.iov_offset, 20);
            iov_iter_revert(&mut it, 20);
            assert_eq!(rust_helper_iov_iter_count(&mut it), 48);
            assert_eq!(it.iov_offset, 0);
        }
    }

    /// single_seg_count reports the current segment remainder for multi-segment iters.
    #[test]
    fn single_seg_count_values() {
        let a: [u8; 10] = [0; 10];
        let b: [u8; 30] = [0; 30];
        let mut kvs: [bindings::kvec; 2] = unsafe { core::mem::zeroed() };
        kvs[0].iov_base = a.as_ptr() as *mut c_void;
        kvs[0].iov_len = 10;
        kvs[1].iov_base = b.as_ptr() as *mut c_void;
        kvs[1].iov_len = 30;

        let mut it: bindings::iov_iter = unsafe { core::mem::zeroed() };
        unsafe {
            iov_iter_kvec(&mut it, 1, kvs.as_ptr(), 2, 40);
            assert_eq!(iov_iter_single_seg_count(&it), 10);
            iov_iter_advance(&mut it, 4);
            assert_eq!(iov_iter_single_seg_count(&it), 6);
        }
    }

    /// iov_iter_zero fills kernel-backed iterators with zeros and advances.
    #[test]
    fn zero_fills_kvec() {
        let mut data: [u8; 32] = [0xAAu8; 32];
        let mut kv: bindings::kvec = unsafe { core::mem::zeroed() };
        kv.iov_base = data.as_mut_ptr() as *mut c_void;
        kv.iov_len = 32;

        let mut it: bindings::iov_iter = unsafe { core::mem::zeroed() };
        unsafe {
            iov_iter_kvec(&mut it, 0, &kv, 1, 32);
            let n = iov_iter_zero(32, &mut it);
            assert_eq!(n, 32);
        }
        assert_eq!(data, [0u8; 32]);
    }
}

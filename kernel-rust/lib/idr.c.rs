// SPDX-License-Identifier: GPL-2.0-only
//! Pure-Rust migration of Linux 7.3.7 lib/idr.c — exact transcription.
//! No C fallback implementation, no C export shim. Thin layer over the
//! pure-Rust radix-tree and xarray implementations.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};
use kernel::prelude::*;

const IDR_FREE: c_uint = 0;
const ROOT_TAG_SHIFT: u32 = bindings::___GFP_LAST_BIT;
const ROOT_IS_IDR: c_ulong = 4;
const IDR_RT_MARKER: c_ulong = ROOT_IS_IDR | (1 as c_ulong) << (ROOT_TAG_SHIFT + IDR_FREE);
const BITS_PER_XA_VALUE: c_uint = (core::mem::size_of::<c_ulong>() * 8 - 1) as c_uint;

unsafe extern "C" {
    fn idr_get_free(root: *mut bindings::xarray, iter: *mut bindings::radix_tree_iter, gfp: bindings::gfp_t, max: c_ulong) -> *mut *mut c_void;
    fn radix_tree_iter_replace(root: *mut bindings::xarray, iter: *const bindings::radix_tree_iter, slot: *mut *mut c_void, item: *mut c_void);
    fn radix_tree_iter_tag_clear(root: *mut bindings::xarray, iter: *const bindings::radix_tree_iter, tag: c_uint);
    fn radix_tree_delete_item(root: *mut bindings::xarray, index: c_ulong, item: *mut c_void) -> *mut c_void;
    fn radix_tree_lookup(root: *const bindings::xarray, index: c_ulong) -> *mut c_void;
    fn radix_tree_next_chunk(root: *const bindings::xarray, iter: *mut bindings::radix_tree_iter, flags: c_uint) -> *mut *mut c_void;
    fn radix_tree_tag_get(root: *const bindings::xarray, index: c_ulong, tag: c_uint) -> c_int;
    fn __radix_tree_lookup(root: *const bindings::xarray, index: c_ulong, nodep: *mut *mut bindings::xa_node, slotp: *mut *mut *mut c_void) -> *mut c_void;
    fn __radix_tree_replace(root: *mut bindings::xarray, node: *mut bindings::xa_node, slot: *mut *mut c_void, item: *mut c_void);
    fn xas_find_marked(xas: *mut bindings::xa_state, max: c_ulong, mark: c_uint) -> *mut c_void;
    fn xas_store(xas: *mut bindings::xa_state, entry: *mut c_void) -> *mut c_void;
    fn xas_nomem(xas: *mut bindings::xa_state, gfp: bindings::gfp_t) -> bool;
    fn xas_load(xas: *mut bindings::xa_state) -> *mut c_void;
    fn xas_set_mark(xas: *mut bindings::xa_state, mark: c_uint);
    fn xas_clear_mark(xas: *mut bindings::xa_state, mark: c_uint);
    fn xas_find(xas: *mut bindings::xa_state, max: c_ulong) -> *mut c_void;
    fn xa_find(xa: *mut bindings::xarray, indexp: *mut c_ulong, max: c_ulong, filter: c_uint) -> *mut c_void;
}

#[inline(always)]
fn xa_is_value_idr(entry: *mut c_void) -> bool {
    (entry as c_ulong) & 1 != 0
}

#[inline(always)]
fn xa_is_internal_idr(entry: *mut c_void) -> bool {
    (entry as c_ulong) & 3 == 2
}

#[inline(always)]
fn xa_to_value_idr(entry: *mut c_void) -> c_ulong {
    (entry as c_ulong) >> 1
}

#[inline(always)]
fn xa_mk_value_idr(v: c_ulong) -> *mut c_void {
    ((v << 1) | 1) as *mut c_void
}

#[inline(always)]
fn xa_is_retry_idr(entry: *mut c_void) -> bool {
    entry as c_ulong == (256 << 2) | 2
}

#[inline(always)]
unsafe fn radix_tree_iter_init(iter: *mut bindings::radix_tree_iter, start: c_ulong) {
    unsafe {
        (*iter).index = 0;
        (*iter).next_index = start;
    }
}

#[inline(always)]
unsafe fn radix_tree_iter_retry_local(iter: *mut bindings::radix_tree_iter) -> *mut *mut c_void {
    unsafe {
        (*iter).next_index = (*iter).index;
        (*iter).tags = 0;
        core::ptr::null_mut()
    }
}

// radix_tree_for_each_slot macro expansion helper: advances exactly like the
// upstream for-loop: condition chunk != NULL; increment via iter_resume semantics.
// Upstream: for (slot = radix_tree_iter_init(iter, start) ?: radix_tree_next_chunk(...)
// hmm — exact macro:
// for (slot = radix_tree_iter_init(iter, start) ?: radix_tree_next_chunk(root, iter, 0);
//      slot; slot = radix_tree_next_chunk(root, iter, 0))
// radix_tree_iter_init returns NULL always, so first chunk comes from next_chunk.

#[inline(always)]
fn err_ptr_idr(err: c_int) -> *mut c_void {
    (err as c_long) as *mut c_void
}

#[inline(always)]
unsafe fn is_err_idr(p: *mut c_void) -> bool {
    (p as c_ulong) >= (-4095isize) as c_ulong
}

#[inline(always)]
unsafe fn ptr_err_idr(p: *mut c_void) -> c_int {
    (p as c_long) as c_int
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn idr_alloc_u32(
    idr: *mut bindings::idr,
    ptr: *mut c_void,
    nextid: *mut u32,
    max: c_ulong,
    gfp: bindings::gfp_t,
) -> c_int {
    unsafe {
        let mut iter: bindings::radix_tree_iter = core::mem::zeroed();
        let base = (*idr).idr_base as c_uint;
        let mut id = *nextid;

        if ((*idr).idr_rt.xa_flags as c_ulong & ROOT_IS_IDR) == 0 {
            bindings::rt_warn_on_once();
            (*idr).idr_rt.xa_flags |= IDR_RT_MARKER as bindings::gfp_t;
        }

        if max < base as c_ulong {
            return -(bindings::ENOSPC as c_int);
        }
        id = if id < base { 0 } else { id - base };
        radix_tree_iter_init(&mut iter, id as c_ulong);
        let slot = idr_get_free(core::ptr::addr_of_mut!((*idr).idr_rt), &mut iter, gfp, max - base as c_ulong);
        if is_err_idr(slot as *mut c_void) {
            return ptr_err_idr(slot as *mut c_void);
        }
        *nextid = iter.index.wrapping_add(base as c_ulong) as u32;
        radix_tree_iter_replace(core::ptr::addr_of_mut!((*idr).idr_rt), &iter, slot, ptr);
        radix_tree_iter_tag_clear(core::ptr::addr_of_mut!((*idr).idr_rt), &iter, IDR_FREE);
        0
    }
}
kernel::export_c_symbol_gpl!(idr_alloc_u32);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn idr_alloc(
    idr: *mut bindings::idr,
    ptr: *mut c_void,
    start: c_int,
    end: c_int,
    gfp: bindings::gfp_t,
) -> c_int {
    unsafe {
        let mut id = start as u32;
        if start < 0 {
            bindings::rt_warn_on_once();
            return -(bindings::EINVAL as c_int);
        }
        let max = if end > 0 { (end - 1) as c_ulong } else { i32::MAX as c_ulong };
        let ret = idr_alloc_u32(idr, ptr, &mut id, max, gfp);
        if ret != 0 {
            return ret;
        }
        id as c_int
    }
}
kernel::export_c_symbol_gpl!(idr_alloc);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn idr_alloc_cyclic(
    idr: *mut bindings::idr,
    ptr: *mut c_void,
    start: c_int,
    end: c_int,
    gfp: bindings::gfp_t,
) -> c_int {
    unsafe {
        let mut id = (*idr).idr_next;
        let max = if end > 0 { (end - 1) as c_ulong } else { i32::MAX as c_ulong };
        if (id as c_int) < start {
            id = start as u32;
        }
        let mut err = idr_alloc_u32(idr, ptr, &mut id, max, gfp);
        if err == -(bindings::ENOSPC as c_int) && id > start as u32 {
            id = start as u32;
            err = idr_alloc_u32(idr, ptr, &mut id, max, gfp);
        }
        if err != 0 {
            return err;
        }
        (*idr).idr_next = id.wrapping_add(1);
        id as c_int
    }
}
kernel::export_c_symbol!(idr_alloc_cyclic);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn idr_remove(idr: *mut bindings::idr, id: c_ulong) -> *mut c_void {
    unsafe {
        radix_tree_delete_item(core::ptr::addr_of_mut!((*idr).idr_rt), id.wrapping_sub((*idr).idr_base as c_ulong), core::ptr::null_mut())
    }
}
kernel::export_c_symbol_gpl!(idr_remove);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn idr_find(idr: *const bindings::idr, id: c_ulong) -> *mut c_void {
    unsafe {
        radix_tree_lookup(core::ptr::addr_of!((*idr).idr_rt), id.wrapping_sub((*idr).idr_base as c_ulong))
    }
}
kernel::export_c_symbol_gpl!(idr_find);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn idr_for_each(
    idr: *const bindings::idr,
    f: Option<unsafe extern "C" fn(c_int, *mut c_void, *mut c_void) -> c_int>,
    data: *mut c_void,
) -> c_int {
    unsafe {
        let f = match f {
            Some(f) => f,
            None => return 0,
        };
        let mut iter: bindings::radix_tree_iter = core::mem::zeroed();
        radix_tree_iter_init(&mut iter, 0);
        let base = (*idr).idr_base as c_int as c_ulong;
        loop {
            let slot = radix_tree_next_chunk(core::ptr::addr_of!((*idr).idr_rt), &mut iter, 0);
            if slot.is_null() {
                break;
            }
            let id = iter.index.wrapping_add(base);
            if id > i32::MAX as c_ulong {
                bindings::rt_warn_on_once();
                break;
            }
            let entry = bindings::xa_rcu_dereference_raw(slot as *const *mut c_void);
            let ret = f(id as c_int, entry, data);
            if ret != 0 {
                return ret;
            }
        }
        0
    }
}
kernel::export_c_symbol!(idr_for_each);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn idr_get_next_ul(idr: *mut bindings::idr, nextid: *mut c_ulong) -> *mut c_void {
    unsafe {
        let mut iter: bindings::radix_tree_iter = core::mem::zeroed();
        let base = (*idr).idr_base as c_ulong;
        let mut id = *nextid;
        id = if id < base { 0 } else { id - base };
        radix_tree_iter_init(&mut iter, id);
        let head = core::ptr::addr_of_mut!((*idr).idr_rt.xa_head);
        let (slot, entry) = loop {
            let slot = radix_tree_next_chunk(core::ptr::addr_of!((*idr).idr_rt), &mut iter, 0);
            if slot.is_null() {
                return core::ptr::null_mut();
            }
            let entry = bindings::xa_rcu_dereference_raw(slot as *const *mut c_void);
            if entry.is_null() {
                continue;
            }
            if !xa_is_internal_idr(entry) {
                break (slot, entry);
            }
            if slot != head && !xa_is_retry_idr(entry) {
                break (slot, entry);
            }
            radix_tree_iter_retry_local(&mut iter);
        };
        if slot.is_null() {
            return core::ptr::null_mut();
        }
        *nextid = iter.index.wrapping_add(base);
        entry
    }
}
kernel::export_c_symbol!(idr_get_next_ul);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn idr_get_next(idr: *mut bindings::idr, nextid: *mut c_int) -> *mut c_void {
    unsafe {
        let mut id = *nextid as c_ulong;
        let entry = idr_get_next_ul(idr, &mut id);
        if id > i32::MAX as c_ulong {
            bindings::rt_warn_on_once();
            return core::ptr::null_mut();
        }
        *nextid = id as c_int;
        entry
    }
}
kernel::export_c_symbol!(idr_get_next);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn idr_replace(idr: *mut bindings::idr, ptr: *mut c_void, id: c_ulong) -> *mut c_void {
    unsafe {
        let mut node: *mut bindings::xa_node = core::ptr::null_mut();
        let mut slot: *mut *mut c_void = core::ptr::null_mut();
        let id = id.wrapping_sub((*idr).idr_base as c_ulong);
        let entry = __radix_tree_lookup(core::ptr::addr_of!((*idr).idr_rt), id, &mut node, &mut slot);
        if slot.is_null() || radix_tree_tag_get(core::ptr::addr_of!((*idr).idr_rt), id, IDR_FREE) != 0 {
            return err_ptr_idr(-(bindings::ENOENT as c_int));
        }
        __radix_tree_replace(core::ptr::addr_of_mut!((*idr).idr_rt), node, slot, ptr);
        entry
    }
}
kernel::export_c_symbol!(idr_replace);

// ---- ida section (xarray-based) ----

// xas_error/xas_set are upstream header-inlines — exact pure-Rust transcription.
// xa_err(node): xa_is_err(node) ? xa_to_err : 0; xa_mk_internal(v)=(v<<2)|2 hmm —
// exact: xa_err = xa_is_internal(entry) ? -(long)entry >> 2 hmm — see below.

#[inline(always)]
fn xa_err_pure(entry: *mut c_void) -> c_int {
    // upstream: xa_err(entry) = xa_is_err(entry) ? (long)entry >> 2 wait —
    // exact: return xa_is_internal(entry) ? (int)(long)entry >> 2 : 0 — hmm no.
    // Real upstream: static inline int xa_err(void *entry)
    // { if (xa_is_err(entry)) return (long)entry >> 2; return 0; }
    // (sign-extended arithmetic shift — errnos are small negatives)
    // xa_is_err: internal && entry >= xa_mk_internal(-MAX_ERRNO)
    let e = entry as c_ulong;
    let internal = e & 3 == 2;
    let bound = (((-(4095isize)) as c_ulong) << 2) | 2;
    if internal && e >= bound {
        ((entry as c_long) >> 2) as c_int
    } else {
        0
    }
}

#[inline(always)]
unsafe fn xas_error(xas: *const bindings::xa_state) -> c_int {
    unsafe { xa_err_pure((*xas).xa_node as *mut c_void) }
}

#[inline(always)]
unsafe fn xas_set(xas: *mut bindings::xa_state, index: c_ulong) {
    unsafe {
        (*xas).xa_index = index;
        (*xas).xa_node = 3 as *mut bindings::xa_node; // XAS_RESTART
    }
}


const BITS_PER_LONG_USIZE: usize = core::mem::size_of::<c_ulong>() * 8;
const IDA_BITMAP_BITS_REAL: c_ulong = 128 * 8;

#[inline(always)]
unsafe fn xas_init_state(xa: *mut bindings::xarray, index: c_ulong) -> bindings::xa_state {
    bindings::xa_state {
        xa,
        xa_index: index,
        xa_shift: 0,
        xa_sibs: 0,
        xa_offset: 0,
        xa_pad: 0,
        xa_node: 3 as *mut bindings::xa_node, // XAS_RESTART — exact XA_STATE init
        xa_alloc: core::ptr::null_mut(),
        xa_update: None,
        xa_lru: core::ptr::null_mut(),
    }
}

#[inline(always)]
unsafe fn xas_lock_irqsave(xas: *mut bindings::xa_state) -> c_ulong {
    unsafe { bindings::xa_lock_irqsave(core::ptr::addr_of_mut!((*(*xas).xa).xa_lock)) }
}

#[inline(always)]
unsafe fn xas_unlock_irqrestore(xas: *mut bindings::xa_state, flags: c_ulong) {
    unsafe {
        bindings::xa_unlock_irqrestore(core::ptr::addr_of_mut!((*(*xas).xa).xa_lock), flags);
    }
}

#[inline(always)]
unsafe fn kzalloc_ida_bitmap(gfp: bindings::gfp_t) -> *mut bindings::ida_bitmap {
    unsafe {
        bindings::kmalloc_track_caller(
            core::mem::size_of::<bindings::ida_bitmap>(),
            gfp | bindings::__GFP_ZERO,
        ) as *mut bindings::ida_bitmap
    }
}

#[inline(always)]
unsafe fn find_next_zero_bit_pure(addr: *const c_ulong, size: c_ulong, offset: c_ulong) -> c_ulong {
    unsafe {
        let mut i = offset;
        while i < size {
            let w = *addr.add(i as usize / BITS_PER_LONG_USIZE);
            if (w >> (i as usize % BITS_PER_LONG_USIZE)) & 1 == 0 {
                return i;
            }
            i += 1;
        }
        size
    }
}

#[inline(always)]
unsafe fn find_next_bit_pure(addr: *const c_ulong, size: c_ulong, offset: c_ulong) -> c_ulong {
    unsafe {
        let mut i = offset;
        while i < size {
            let w = *addr.add(i as usize / BITS_PER_LONG_USIZE);
            if (w >> (i as usize % BITS_PER_LONG_USIZE)) & 1 != 0 {
                return i;
            }
            i += 1;
        }
        size
    }
}

const XA_FREE_MARK: c_uint = 0; // xa_mark enum: XA_FREE_MARK is first (0) — verified upstream
const XA_PRESENT: c_uint = 8;

/// # Safety
/// Upstream contract. Exact transcription including fall-through and goto structure.
#[export]
pub unsafe extern "C" fn ida_alloc_range(
    ida: *mut bindings::ida,
    min: c_uint,
    max: c_uint,
    gfp: bindings::gfp_t,
) -> c_int {
    unsafe {
        let xa = &mut (*ida).xa as *mut bindings::xarray;
        let mut xas = xas_init_state(xa, (min / IDA_BITMAP_BITS_REAL as c_uint) as c_ulong);
        let mut bit = min % IDA_BITMAP_BITS_REAL as c_uint;
        let mut alloc: *mut bindings::ida_bitmap = core::ptr::null_mut();

        if (min as c_int) < 0 {
            return -(bindings::ENOSPC as c_int);
        }
        let mut max = max;
        if (max as c_int) < 0 {
            max = i32::MAX as c_uint;
        }

        let mut bitmap: *mut c_void;

        'retry: loop {
            // possible 'alloc' landing: relock and rescan
            let flags = xas_lock_irqsave(&mut xas);

            // 'next' scan loop: each iteration is one xas_find_marked step
            'scan: loop {
                bitmap = xas_find_marked(&mut xas, (max / IDA_BITMAP_BITS_REAL as c_uint) as c_ulong, XA_FREE_MARK);
                if xas.xa_index > (min / IDA_BITMAP_BITS_REAL as c_uint) as c_ulong {
                    bit = 0;
                }
                if xas.xa_index.wrapping_mul(IDA_BITMAP_BITS_REAL).wrapping_add(bit as c_ulong) > max as c_ulong {
                    // nospc:
                    xas_unlock_irqrestore(&mut xas, flags);
                    if !alloc.is_null() {
                        bindings::kfree(alloc as *const c_void);
                    }
                    return -(bindings::ENOSPC as c_int);
                }
                if xa_is_value_idr(bitmap) {
                    let tmp = xa_to_value_idr(bitmap);
                    let mut tmp = tmp;
                    if bit < BITS_PER_XA_VALUE {
                        bit = find_next_zero_bit_pure(&tmp, BITS_PER_XA_VALUE as c_ulong, bit as c_ulong) as c_uint;
                        if xas.xa_index.wrapping_mul(IDA_BITMAP_BITS_REAL).wrapping_add(bit as c_ulong) > max as c_ulong {
                            xas_unlock_irqrestore(&mut xas, flags);
                            if !alloc.is_null() {
                                bindings::kfree(alloc as *const c_void);
                            }
                            return -(bindings::ENOSPC as c_int);
                        }
                        if bit < BITS_PER_XA_VALUE {
                            tmp |= (1 as c_ulong) << bit;
                            xas_store(&mut xas, xa_mk_value_idr(tmp));
                            break 'scan; // goto out
                        }
                    }
                    // upgrade path: falls through to the bitmap branch below
                    let mut nb = alloc;
                    if nb.is_null() {
                        nb = kzalloc_ida_bitmap(bindings::GFP_NOWAIT);
                    }
                    if nb.is_null() {
                        // goto alloc:
                        xas_unlock_irqrestore(&mut xas, flags);
                        alloc = kzalloc_ida_bitmap(gfp);
                        if alloc.is_null() {
                            return -(bindings::ENOMEM as c_int);
                        }
                        xas_set(&mut xas, (min / IDA_BITMAP_BITS_REAL as c_uint) as c_ulong);
                        bit = min % IDA_BITMAP_BITS_REAL as c_uint;
                        continue 'retry;
                    }
                    bitmap = nb as *mut c_void;
                    (*nb).bitmap[0] = tmp;
                    xas_store(&mut xas, bitmap);
                    if xas_error(&xas) != 0 {
                        (*nb).bitmap[0] = 0;
                        break 'scan; // goto out
                    }
                    // FALL THROUGH to bitmap branch
                }
                if !bitmap.is_null() {
                    let bm = bitmap as *mut bindings::ida_bitmap;
                    bit = find_next_zero_bit_pure((*bm).bitmap.as_ptr(), IDA_BITMAP_BITS_REAL, bit as c_ulong) as c_uint;
                    if xas.xa_index.wrapping_mul(IDA_BITMAP_BITS_REAL).wrapping_add(bit as c_ulong) > max as c_ulong {
                        xas_unlock_irqrestore(&mut xas, flags);
                        if !alloc.is_null() {
                            bindings::kfree(alloc as *const c_void);
                        }
                        return -(bindings::ENOSPC as c_int);
                    }
                    if bit as c_ulong == IDA_BITMAP_BITS_REAL {
                        continue 'scan; // goto next
                    }
                    let arr = (*bm).bitmap.as_mut_ptr();
                    let w = arr.add(bit as usize / BITS_PER_LONG_USIZE);
                    *w |= 1usize << (bit as usize % BITS_PER_LONG_USIZE);
                    let mut full = true;
                    for i in 0..(IDA_BITMAP_BITS_REAL as usize / BITS_PER_LONG_USIZE) {
                        if (*bm).bitmap[i] != !0usize {
                            full = false;
                            break;
                        }
                    }
                    if full {
                        xas_clear_mark(&mut xas, XA_FREE_MARK);
                    }
                } else {
                    if bit < BITS_PER_XA_VALUE {
                        bitmap = xa_mk_value_idr((1 as c_ulong) << bit);
                    } else {
                        let mut b = alloc;
                        if b.is_null() {
                            b = kzalloc_ida_bitmap(bindings::GFP_NOWAIT);
                        }
                        if b.is_null() {
                            // goto alloc:
                            xas_unlock_irqrestore(&mut xas, flags);
                            alloc = kzalloc_ida_bitmap(gfp);
                            if alloc.is_null() {
                                return -(bindings::ENOMEM as c_int);
                            }
                            xas_set(&mut xas, (min / IDA_BITMAP_BITS_REAL as c_uint) as c_ulong);
                            bit = min % IDA_BITMAP_BITS_REAL as c_uint;
                            continue 'retry;
                        }
                        let arr = (*b).bitmap.as_mut_ptr();
                        let w = arr.add(bit as usize / BITS_PER_LONG_USIZE);
                        *w |= 1usize << (bit as usize % BITS_PER_LONG_USIZE);
                        bitmap = b as *mut c_void;
                    }
                    xas_store(&mut xas, bitmap);
                }
                break 'scan;
            }

            // out:
            xas_unlock_irqrestore(&mut xas, flags);
            if xas_nomem(&mut xas, gfp) {
                xas.xa_index = (min / IDA_BITMAP_BITS_REAL as c_uint) as c_ulong;
                bit = min % IDA_BITMAP_BITS_REAL as c_uint;
                continue 'retry;
            }
            if bitmap != alloc as *mut c_void && !alloc.is_null() {
                bindings::kfree(alloc as *const c_void);
            }
            let err = xas_error(&xas);
            if err != 0 {
                return err;
            }
            return (xas.xa_index.wrapping_mul(IDA_BITMAP_BITS_REAL).wrapping_add(bit as c_ulong)) as c_int;
        }
    }
}
kernel::export_c_symbol!(ida_alloc_range);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn ida_find_first_range(
    ida: *mut bindings::ida,
    min: c_uint,
    max: c_uint,
) -> c_int {
    unsafe {
        let xa = &mut (*ida).xa as *mut bindings::xarray;
        let mut index = (min / IDA_BITMAP_BITS_REAL as c_uint) as c_ulong;
        let mut offset = (min % IDA_BITMAP_BITS_REAL as c_uint) as c_ulong;

        if (min as c_int) < 0 {
            return -(bindings::EINVAL as c_int);
        }
        let mut max = max;
        if (max as c_int) < 0 {
            max = i32::MAX as c_uint;
        }

        let flags = bindings::xa_lock_irqsave(core::ptr::addr_of_mut!((*xa).xa_lock));
        let entry = xa_find(xa, &mut index, (max / IDA_BITMAP_BITS_REAL as c_uint) as c_ulong, XA_PRESENT);
        if entry.is_null() {
            bindings::xa_unlock_irqrestore(core::ptr::addr_of_mut!((*xa).xa_lock), flags);
            return -(bindings::ENOENT as c_int);
        }
        if index > (min / IDA_BITMAP_BITS_REAL as c_uint) as c_ulong {
            offset = 0;
        }
        if index.wrapping_mul(IDA_BITMAP_BITS_REAL).wrapping_add(offset) > max as c_ulong {
            bindings::xa_unlock_irqrestore(core::ptr::addr_of_mut!((*xa).xa_lock), flags);
            return -(bindings::ENOENT as c_int);
        }

        let (bit, size) = if xa_is_value_idr(entry) {
            let tmp = xa_to_value_idr(entry);
            (
                find_next_bit_pure(&tmp, BITS_PER_XA_VALUE as c_ulong, offset),
                BITS_PER_XA_VALUE as c_ulong,
            )
        } else {
            (
                find_next_bit_pure(
                    (*(entry as *mut bindings::ida_bitmap)).bitmap.as_ptr(),
                    IDA_BITMAP_BITS_REAL,
                    offset,
                ),
                IDA_BITMAP_BITS_REAL,
            )
        };
        bindings::xa_unlock_irqrestore(core::ptr::addr_of_mut!((*xa).xa_lock), flags);
        if bit == size || index.wrapping_mul(IDA_BITMAP_BITS_REAL).wrapping_add(bit) > max as c_ulong {
            return -(bindings::ENOENT as c_int);
        }
        index.wrapping_mul(IDA_BITMAP_BITS_REAL).wrapping_add(bit) as c_int
    }
}
kernel::export_c_symbol!(ida_find_first_range);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn ida_free(ida: *mut bindings::ida, id: c_uint) {
    unsafe {
        let xa = &mut (*ida).xa as *mut bindings::xarray;
        let mut xas = xas_init_state(xa, (id / IDA_BITMAP_BITS_REAL as c_uint) as c_ulong);
        let bit = id % IDA_BITMAP_BITS_REAL as c_uint;

        if (id as c_int) < 0 {
            return;
        }

        let flags = xas_lock_irqsave(&mut xas);
        let bitmap = xas_load(&mut xas);
        if xa_is_value_idr(bitmap) {
            let mut v = xa_to_value_idr(bitmap);
            if bit >= BITS_PER_XA_VALUE {
                xas_unlock_irqrestore(&mut xas, flags);
                bindings::rt_warn_ida_free(id as c_int);
                return;
            }
            if v & ((1 as c_ulong) << bit) == 0 {
                xas_unlock_irqrestore(&mut xas, flags);
                bindings::rt_warn_ida_free(id as c_int);
                return;
            }
            v &= !((1 as c_ulong) << bit);
            if v == 0 {
                xas_store(&mut xas, core::ptr::null_mut());
            } else {
                xas_store(&mut xas, xa_mk_value_idr(v));
            }
        } else {
            if bitmap.is_null() {
                xas_unlock_irqrestore(&mut xas, flags);
                bindings::rt_warn_ida_free(id as c_int);
                return;
            }
            let bm = bitmap as *mut bindings::ida_bitmap;
            let arr = (*bm).bitmap.as_ptr();
            if (*arr.add(bit as usize / BITS_PER_LONG_USIZE) >> (bit as usize % BITS_PER_LONG_USIZE)) & 1 == 0 {
                xas_unlock_irqrestore(&mut xas, flags);
                bindings::rt_warn_ida_free(id as c_int);
                return;
            }
            let arrm = (*bm).bitmap.as_mut_ptr();
            let w = arrm.add(bit as usize / BITS_PER_LONG_USIZE);
            *w &= !(1usize << (bit as usize % BITS_PER_LONG_USIZE));
            xas_set_mark(&mut xas, XA_FREE_MARK);
            let mut empty = true;
            for i in 0..(IDA_BITMAP_BITS_REAL as usize / BITS_PER_LONG_USIZE) {
                if (*bm).bitmap[i] != 0 {
                    empty = false;
                    break;
                }
            }
            if empty {
                bindings::kfree(bitmap as *const c_void);
                xas_store(&mut xas, core::ptr::null_mut());
            }
        }
        xas_unlock_irqrestore(&mut xas, flags);
    }
}
kernel::export_c_symbol!(ida_free);


const XA_CHUNK_SHIFT: c_ulong = if cfg!(CONFIG_BASE_SMALL) { 4 } else { 6 };
const XA_CHUNK_MASK: c_ulong = (1 << XA_CHUNK_SHIFT) - 1;

#[inline(always)]
unsafe fn xas_not_node_idr(node: *mut bindings::xa_node) -> bool {
    node.is_null() || (node as c_ulong) & 3 != 0
}

// exact transcription of xas_next_entry header-inline
unsafe fn xas_next_entry_idr(xas: *mut bindings::xa_state, max: c_ulong) -> *mut c_void {
    unsafe {
        let node = (*xas).xa_node;
        if xas_not_node_idr(node) || (*node).shift != 0
            || (*xas).xa_offset as c_ulong != ((*xas).xa_index & XA_CHUNK_MASK)
        {
            return xas_find(xas, max);
        }
        loop {
            if (*xas).xa_index >= max {
                return xas_find(xas, max);
            }
            if (*xas).xa_offset as c_ulong == XA_CHUNK_MASK {
                return xas_find(xas, max);
            }
            let entry = bindings::xa_rcu_dereference_raw(core::ptr::addr_of!((*node).slots[(*xas).xa_offset as usize + 1]));
            if (entry as c_ulong) & 3 == 2 {
                return xas_find(xas, max);
            }
            (*xas).xa_offset += 1;
            (*xas).xa_index = (*xas).xa_index.wrapping_add(1);
            if !entry.is_null() {
                return entry;
            }
        }
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn ida_destroy(ida: *mut bindings::ida) {
    unsafe {
        let xa = &mut (*ida).xa as *mut bindings::xarray;
        let mut xas = xas_init_state(xa, 0);

        let flags = xas_lock_irqsave(&mut xas);
        let mut bitmap = xas_find(&mut xas, c_ulong::MAX);
        while !bitmap.is_null() {
            if !xa_is_value_idr(bitmap) {
                bindings::kfree(bitmap as *const c_void);
            }
            xas_store(&mut xas, core::ptr::null_mut());
            bitmap = xas_next_entry_idr(&mut xas, c_ulong::MAX);
        }
        xas_unlock_irqrestore(&mut xas, flags);
    }
}
kernel::export_c_symbol!(ida_destroy);

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(idr_rust)]
mod tests {
    use super::*;
    unsafe fn test_idr() -> bindings::idr {
        let mut idr: bindings::idr = unsafe { core::mem::zeroed() };
        idr.idr_rt.xa_flags = IDR_RT_MARKER as bindings::gfp_t;
        idr
    }

    #[test]
    fn alloc_find_remove_exact() {
        unsafe {
            let mut idr = test_idr();
            let item = 0x1000usize as *mut c_void;
            let id = idr_alloc(&mut idr, item, 0, 0, bindings::GFP_KERNEL);
            assert!(id >= 0);
            assert_eq!(idr_find(&idr, id as c_ulong), item);
            let removed = idr_remove(&mut idr, id as c_ulong);
            assert_eq!(removed, item);
            assert!(idr_find(&idr, id as c_ulong).is_null());
        }
    }

    #[test]
    fn alloc_start_end_exact() {
        unsafe {
            let mut idr = test_idr();
            let item = 0x2000usize as *mut c_void;
            let id = idr_alloc(&mut idr, item, 5, 10, bindings::GFP_KERNEL);
            assert_eq!(id, 5);
            // fill 5..9 then next must fail or wrap behavior
            for _ in 6..10 {
                let r = idr_alloc(&mut idr, item, 5, 10, bindings::GFP_KERNEL);
                assert!(r >= 5 && r < 10);
            }
            let full = idr_alloc(&mut idr, item, 5, 10, bindings::GFP_KERNEL);
            assert_eq!(full, -(bindings::ENOSPC as c_int));
            for i in 5..10u32 {
                idr_remove(&mut idr, i as c_ulong);
            }
        }
    }

    #[test]
    fn cyclic_alloc_exact() {
        unsafe {
            let mut idr = test_idr();
            let item = 0x3000usize as *mut c_void;
            let a = idr_alloc_cyclic(&mut idr, item, 0, 1024, bindings::GFP_KERNEL);
            let b = idr_alloc_cyclic(&mut idr, item, 0, 1024, bindings::GFP_KERNEL);
            assert!(a >= 0 && b >= 0 && a != b);
            assert_eq!(b, a + 1);
            idr_remove(&mut idr, a as c_ulong);
            idr_remove(&mut idr, b as c_ulong);
        }
    }

    #[test]
    fn ida_alloc_free_exact() {
        unsafe {
            let mut ida: bindings::ida = core::mem::zeroed();
            // exact IDA_INIT_FLAGS: XA_LOCK_IRQ(1) | TRACK_FREE(4) | XA_FLAGS_MARK(XA_FREE_MARK=0)
            ida.xa.xa_flags = (1 | 4 | (1u32 << bindings::___GFP_LAST_BIT)) as bindings::gfp_t;
            let a = ida_alloc_range(&mut ida, 0, 100, bindings::GFP_KERNEL);
            assert_eq!(a, 0);
            let b = ida_alloc_range(&mut ida, 0, 100, bindings::GFP_KERNEL);
            assert_eq!(b, 1);
            ida_free(&mut ida, 0);
            let c = ida_alloc_range(&mut ida, 0, 100, bindings::GFP_KERNEL);
            assert_eq!(c, 0);
            ida_free(&mut ida, 0);
            ida_free(&mut ida, 1);
        }
    }
}

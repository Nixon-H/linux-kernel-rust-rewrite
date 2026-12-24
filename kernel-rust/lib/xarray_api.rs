// SPDX-License-Identifier: GPL-2.0+
//! XArray public API — exact transcription of the xa_* layer of
//! lib/xarray.c for Linux 7.3.7. Build-validated as a component of the
//! verified xarray migration — see the batch-0057/0177 closure chain.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};
use kernel::prelude::*;

use crate::xarray_encoding::*;
use crate::xarray_xas::*;

/// Construct an xa_state exactly as the upstream XA_STATE() macro:
/// xa + index set, xa_node = XAS_RESTART, everything else zeroed.
#[inline(always)]
pub(crate) unsafe fn xa_state_new(xa: *mut bindings::xarray, index: usize) -> bindings::xa_state {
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

#[inline(always)]
unsafe fn xa_lock(xa: *mut bindings::xarray) {
    unsafe { bindings::xaspin_lock(core::ptr::addr_of_mut!((*xa).xa_lock)) }
}

#[inline(always)]
unsafe fn xa_unlock(xa: *mut bindings::xarray) {
    unsafe { bindings::xaspin_unlock(core::ptr::addr_of_mut!((*xa).xa_lock)) }
}

#[inline(always)]
unsafe fn xas_result(xas: *mut bindings::xa_state, curr: usize) -> usize {
    unsafe {
        if xas_error_pub(xas) != 0 {
            return (*xas).xa_node as usize;
        }
        curr
    }
}

// xas_error is crate-private in the xas layer; re-expose the tiny bit logic
// here rather than widening visibility of internals more than needed.
#[inline(always)]
unsafe fn xas_error_pub(xas: *mut bindings::xa_state) -> i64 {
    unsafe { xa_err((*xas).xa_node as usize) }
}

/// # Safety
/// Upstream contract: any context; takes and releases the RCU lock.
#[export]
pub unsafe extern "C" fn xa_load(xa: *mut bindings::xarray, index: c_ulong) -> *mut c_void {
    unsafe {
        let mut xas = xa_state_new(xa, index);
        let mut entry: usize;

        bindings::xa_rcu_read_lock();
        loop {
            entry = xa_zero_to_null(xas_load_pub(core::ptr::addr_of_mut!(xas)) as usize);
            if !xas_retry_pub(core::ptr::addr_of_mut!(xas), entry) {
                break;
            }
        }
        bindings::xa_rcu_read_unlock();

        entry as *mut c_void
    }
}
kernel::export_c_symbol!(xa_load);

// The xas layer's xas_load/xas_retry are used through these thin shims so the
// exact upstream function identities remain in one place.
#[inline(always)]
unsafe fn xas_load_pub(xas: *mut bindings::xa_state) -> *mut c_void {
    unsafe { xas_load(xas) }
}

#[inline(always)]
unsafe fn xas_retry_pub(xas: *mut bindings::xa_state, entry: usize) -> bool {
    unsafe { xas_retry(xas, entry) }
}

/// # Safety
/// Upstream contract: xa_lock held on entry.
#[export]
pub unsafe extern "C" fn __xa_erase(xa: *mut bindings::xarray, index: c_ulong) -> *mut c_void {
    unsafe {
        let mut xas = xa_state_new(xa, index);
        let curr = xas_store(core::ptr::addr_of_mut!(xas), core::ptr::null_mut()) as usize;
        xas_result(core::ptr::addr_of_mut!(xas), xa_zero_to_null(curr)) as *mut c_void
    }
}
kernel::export_c_symbol!(__xa_erase);

/// # Safety
/// Upstream contract: takes and releases xa_lock.
#[export]
pub unsafe extern "C" fn xa_erase(xa: *mut bindings::xarray, index: c_ulong) -> *mut c_void {
    unsafe {
        xa_lock(xa);
        let entry = __xa_erase(xa, index);
        xa_unlock(xa);
        entry
    }
}
kernel::export_c_symbol!(xa_erase);

/// # Safety
/// Upstream contract: xa_lock held; may drop/reacquire per gfp.
#[export]
pub unsafe extern "C" fn __xa_store(
    xa: *mut bindings::xarray,
    index: c_ulong,
    entry: *mut c_void,
    gfp: bindings::gfp_t,
) -> *mut c_void {
    unsafe {
        let mut xas = xa_state_new(xa, index);
        let mut entry_u = entry as usize;

        if bindings::xa_warn_on_once(xa_is_advanced(entry_u)) {
            return xa_error(-22) as *mut c_void;
        }
        if xa_track_free_pub(xa) && entry_u == 0 {
            entry_u = XA_ZERO_ENTRY;
        }

        let mut curr: usize;
        loop {
            curr = xas_store(core::ptr::addr_of_mut!(xas), entry_u as *mut c_void) as usize;
            if xa_track_free_pub(xa) {
                xas_clear_mark(core::ptr::addr_of_mut!(xas), XA_FREE_MARK);
            }
            if !__xas_nomem_pub(core::ptr::addr_of_mut!(xas), gfp) {
                break;
            }
        }

        xas_result(core::ptr::addr_of_mut!(xas), xa_zero_to_null(curr)) as *mut c_void
    }
}
kernel::export_c_symbol!(__xa_store);

#[inline(always)]
unsafe fn xa_track_free_pub(xa: *mut bindings::xarray) -> bool {
    unsafe { xa_track_free(xa) }
}

#[inline(always)]
unsafe fn __xas_nomem_pub(xas: *mut bindings::xa_state, gfp: bindings::gfp_t) -> bool {
    unsafe { __xas_nomem(xas, gfp) }
}

/// # Safety
/// Upstream contract: takes and releases xa_lock.
#[export]
pub unsafe extern "C" fn xa_store(
    xa: *mut bindings::xarray,
    index: c_ulong,
    entry: *mut c_void,
    gfp: bindings::gfp_t,
) -> *mut c_void {
    unsafe {
        xa_lock(xa);
        let curr = __xa_store(xa, index, entry, gfp);
        xa_unlock(xa);
        curr
    }
}
kernel::export_c_symbol!(xa_store);

unsafe fn __xa_cmpxchg_raw(
    xa: *mut bindings::xarray,
    index: c_ulong,
    old: *mut c_void,
    entry: *mut c_void,
    gfp: bindings::gfp_t,
) -> *mut c_void {
    unsafe {
        let mut xas = xa_state_new(xa, index);

        if bindings::xa_warn_on_once(xa_is_advanced(entry as usize)) {
            return xa_error(-22) as *mut c_void;
        }

        let mut curr: *mut c_void;
        loop {
            curr = xas_load(core::ptr::addr_of_mut!(xas));
            if curr == old {
                xas_store(core::ptr::addr_of_mut!(xas), entry);
                if xa_track_free_pub(xa) && !entry.is_null() && curr.is_null() {
                    xas_clear_mark(core::ptr::addr_of_mut!(xas), XA_FREE_MARK);
                }
            }
            if !__xas_nomem_pub(core::ptr::addr_of_mut!(xas), gfp) {
                break;
            }
        }

        xas_result(core::ptr::addr_of_mut!(xas), curr as usize) as *mut c_void
    }
}

/// # Safety
/// Upstream contract: xa_lock held.
#[export]
pub unsafe extern "C" fn __xa_cmpxchg(
    xa: *mut bindings::xarray,
    index: c_ulong,
    old: *mut c_void,
    entry: *mut c_void,
    gfp: bindings::gfp_t,
) -> *mut c_void {
    unsafe { xa_zero_to_null(__xa_cmpxchg_raw(xa, index, old, entry, gfp) as usize) as *mut c_void }
}
kernel::export_c_symbol!(__xa_cmpxchg);

/// # Safety
/// Upstream contract: xa_lock held.
#[export]
pub unsafe extern "C" fn __xa_insert(
    xa: *mut bindings::xarray,
    index: c_ulong,
    entry: *mut c_void,
    gfp: bindings::gfp_t,
) -> c_int {
    unsafe {
        let mut entry = entry;
        if entry.is_null() {
            entry = XA_ZERO_ENTRY as *mut c_void;
        }
        let curr = __xa_cmpxchg_raw(xa, index, core::ptr::null_mut(), entry, gfp);
        let errno = xa_err(curr as usize);
        if errno != 0 {
            return errno as c_int;
        }
        if !curr.is_null() {
            -16 // -EBUSY
        } else {
            0
        }
    }
}
kernel::export_c_symbol!(__xa_insert);

// ---------------------------------------------------------------------------
// CONFIG_XARRAY_MULTI: xa_store_range / xa_get_order.
// ---------------------------------------------------------------------------

#[cfg(CONFIG_XARRAY_MULTI)]
mod multi_api {
    use super::*;

    unsafe fn xas_set(xas: *mut bindings::xa_state, index: usize) {
        unsafe {
            (*xas).xa_index = index;
            (*xas).xa_node = XAS_RESTART as *mut bindings::xa_node;
        }
    }

    unsafe fn xas_set_order(xas: *mut bindings::xa_state, index: usize, order: u32) {
        unsafe {
            (*xas).xa_index = if order < BITS_PER_LONG {
                (index >> order) << order
            } else {
                0
            };
            (*xas).xa_shift = (order - (order % XA_CHUNK_SHIFT)) as u8;
            (*xas).xa_sibs = ((1u32 << (order % XA_CHUNK_SHIFT)) - 1) as u8;
            (*xas).xa_node = XAS_RESTART as *mut bindings::xa_node;
        }
    }

    unsafe fn xas_set_range(xas: *mut bindings::xa_state, first: usize, last: usize) {
        unsafe {
            let mut shift = 0u32;
            let mut sibs = last - first;
            let mut offset = XA_CHUNK_MASK as u32;
            let mut first = first;

            xas_set(xas, first);

            while (first & XA_CHUNK_MASK) == 0 {
                if sibs < XA_CHUNK_MASK {
                    break;
                }
                if sibs == XA_CHUNK_MASK && offset < XA_CHUNK_MASK as u32 {
                    break;
                }
                shift += XA_CHUNK_SHIFT;
                if offset == XA_CHUNK_MASK as u32 {
                    offset = (sibs & XA_CHUNK_MASK) as u32;
                }
                sibs >>= XA_CHUNK_SHIFT;
                first >>= XA_CHUNK_SHIFT;
            }

            offset = (first & XA_CHUNK_MASK) as u32;
            if offset as usize + sibs > XA_CHUNK_MASK {
                sibs = XA_CHUNK_MASK - offset as usize;
            }
            if (((first + sibs + 1) << shift).wrapping_sub(1)) > last {
                sibs -= 1;
            }

            (*xas).xa_shift = shift as u8;
            (*xas).xa_sibs = sibs as u8;
        }
    }

    unsafe fn xas_lock(xas: *mut bindings::xa_state) {
        unsafe {
            bindings::xaspin_lock(core::ptr::addr_of_mut!((*(*xas).xa).xa_lock));
        }
    }

    unsafe fn xas_unlock(xas: *mut bindings::xa_state) {
        unsafe {
            bindings::xaspin_unlock(core::ptr::addr_of_mut!((*(*xas).xa).xa_lock));
        }
    }

    /// # Safety
    /// Upstream contract.
    #[export]
    pub unsafe extern "C" fn xa_store_range(
        xa: *mut bindings::xarray,
        first: c_ulong,
        last: c_ulong,
        entry: *mut c_void,
        gfp: bindings::gfp_t,
    ) -> *mut c_void {
        unsafe {
            let mut xas = xa_state_new(xa, 0);
            let xas = core::ptr::addr_of_mut!(xas);
            let mut first = first as usize;
            let last = last as usize;

            if bindings::xa_warn_on_once(xa_is_internal(entry as usize)) {
                return xa_error(-22) as *mut c_void;
            }
            if last < first {
                return xa_error(-22) as *mut c_void;
            }

            loop {
                xas_lock(xas);
                let mut err = false;
                if !entry.is_null() {
                    let mut order = BITS_PER_LONG;
                    if last.wrapping_add(1) != 0 {
                        order = (last.wrapping_add(1)).trailing_zeros();
                    }
                    xas_set_order(xas, last, order);
                    xas_create_pub(xas, true);
                    if xas_error_pub(xas) != 0 {
                        err = true;
                    }
                }
                if !err {
                    loop {
                        xas_set_range(xas, first, last);
                        xas_store(xas, entry);
                        if xas_error_pub(xas) != 0 {
                            break;
                        }
                        first = first.wrapping_add(xas_size_pub(xas));
                        if first > last {
                            break;
                        }
                    }
                }
                xas_unlock(xas);
                if !xas_nomem(xas, gfp) {
                    break;
                }
            }

            xas_result(xas, 0) as *mut c_void
        }
    }
    kernel::export_c_symbol!(xa_store_range);

    #[inline(always)]
    unsafe fn xas_create_pub(xas: *mut bindings::xa_state, allow_root: bool) -> usize {
        unsafe { xas_create(xas, allow_root) }
    }

    #[inline(always)]
    unsafe fn xas_size_pub(xas: *mut bindings::xa_state) -> usize {
        unsafe { xas_size(xas) }
    }

    /// # Safety
    /// Upstream contract.
    #[export]
    pub unsafe extern "C" fn xa_get_order(xa: *mut bindings::xarray, index: c_ulong) -> c_int {
        unsafe {
            let mut xas = xa_state_new(xa, index);
            let xas = core::ptr::addr_of_mut!(xas);
            let mut order = 0;

            bindings::xa_rcu_read_lock();
            let entry = xas_load(xas);
            if !entry.is_null() {
                order = xas_get_order(xas);
            }
            bindings::xa_rcu_read_unlock();

            order
        }
    }
    kernel::export_c_symbol!(xa_get_order);
}

#[cfg(CONFIG_XARRAY_MULTI)]
#[allow(unused_imports)]
pub use multi_api::*;

// ---------------------------------------------------------------------------
// Allocation API.
// ---------------------------------------------------------------------------

/// # Safety
/// Upstream contract: xa_lock held; xarray must have XA_FLAGS_ALLOC.
#[export]
pub unsafe extern "C" fn __xa_alloc(
    xa: *mut bindings::xarray,
    id: *mut u32,
    entry: *mut c_void,
    limit: bindings::xa_limit,
    gfp: bindings::gfp_t,
) -> c_int {
    unsafe {
        let mut xas = xa_state_new(xa, 0);
        let xas = core::ptr::addr_of_mut!(xas);
        let mut entry = entry;

        if bindings::xa_warn_on_once(xa_is_advanced(entry as usize)) {
            return -22;
        }
        if bindings::xa_warn_on_once(!xa_track_free_pub(xa)) {
            return -22;
        }

        if entry.is_null() {
            entry = XA_ZERO_ENTRY as *mut c_void;
        }

        loop {
            (*xas).xa_index = limit.min as usize;
            xas_find_marked(xas, limit.max as usize, XA_FREE_MARK);
            if (*xas).xa_node as usize == XAS_RESTART {
                xas_set_err_pub(xas, -16); // -EBUSY
            } else {
                *id = (*xas).xa_index as u32;
            }
            xas_store(xas, entry);
            xas_clear_mark(xas, XA_FREE_MARK);
            if !__xas_nomem_pub(xas, gfp) {
                break;
            }
        }

        xas_error_pub(xas) as c_int
    }
}
kernel::export_c_symbol!(__xa_alloc);

#[inline(always)]
unsafe fn xas_set_err_pub(xas: *mut bindings::xa_state, err: i64) {
    unsafe { xas_set_err(xas, err) }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __xa_alloc_cyclic(
    xa: *mut bindings::xarray,
    id: *mut u32,
    entry: *mut c_void,
    mut limit: bindings::xa_limit,
    next: *mut u32,
    gfp: bindings::gfp_t,
) -> c_int {
    unsafe {
        let min = limit.min;
        limit.min = min.max(*next);
        let mut ret = __xa_alloc(xa, id, entry, limit, gfp);
        if ((*xa).xa_flags & XA_FLAGS_ALLOC_WRAPPED) != 0 && ret == 0 {
            (*xa).xa_flags &= !XA_FLAGS_ALLOC_WRAPPED;
            ret = 1;
        }

        if ret < 0 && limit.min > min {
            limit.min = min;
            ret = __xa_alloc(xa, id, entry, limit, gfp);
            if ret == 0 {
                ret = 1;
            }
        }

        if ret >= 0 {
            *next = (*id).wrapping_add(1);
            if *next == 0 {
                (*xa).xa_flags |= XA_FLAGS_ALLOC_WRAPPED;
            }
        }
        ret
    }
}
kernel::export_c_symbol!(__xa_alloc_cyclic);

// ---------------------------------------------------------------------------
// Marks API.
// ---------------------------------------------------------------------------

/// # Safety
/// Upstream contract: xa_lock held.
#[export]
pub unsafe extern "C" fn __xa_set_mark(xa: *mut bindings::xarray, index: c_ulong, mark: u32) {
    unsafe {
        let mut xas = xa_state_new(xa, index);
        let xas = core::ptr::addr_of_mut!(xas);
        let entry = xas_load(xas);

        if !entry.is_null() {
            xas_set_mark(xas, mark);
        }
    }
}
kernel::export_c_symbol!(__xa_set_mark);

/// # Safety
/// Upstream contract: xa_lock held.
#[export]
pub unsafe extern "C" fn __xa_clear_mark(xa: *mut bindings::xarray, index: c_ulong, mark: u32) {
    unsafe {
        let mut xas = xa_state_new(xa, index);
        let xas = core::ptr::addr_of_mut!(xas);
        let entry = xas_load(xas);

        if !entry.is_null() {
            xas_clear_mark(xas, mark);
        }
    }
}
kernel::export_c_symbol!(__xa_clear_mark);

/// # Safety
/// Upstream contract: takes and releases the RCU lock.
#[export]
pub unsafe extern "C" fn xa_get_mark(xa: *mut bindings::xarray, index: c_ulong, mark: u32) -> bool {
    unsafe {
        let mut xas = xa_state_new(xa, index);
        let xas = core::ptr::addr_of_mut!(xas);

        bindings::xa_rcu_read_lock();
        let mut entry = xas_start_pub(xas);
        while xas_get_mark(xas, mark) {
            if !xa_is_node(entry) {
                bindings::xa_rcu_read_unlock();
                return true;
            }
            entry = xas_descend_pub(xas, xa_to_node(entry) as *mut bindings::xa_node);
        }
        bindings::xa_rcu_read_unlock();
        false
    }
}
kernel::export_c_symbol!(xa_get_mark);

#[inline(always)]
unsafe fn xas_start_pub(xas: *mut bindings::xa_state) -> usize {
    unsafe { xas_start(xas) }
}

#[inline(always)]
unsafe fn xas_descend_pub(xas: *mut bindings::xa_state, node: *mut bindings::xa_node) -> usize {
    unsafe { xas_descend(xas, node) }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn xa_set_mark(xa: *mut bindings::xarray, index: c_ulong, mark: u32) {
    unsafe {
        xa_lock(xa);
        __xa_set_mark(xa, index, mark);
        xa_unlock(xa);
    }
}
kernel::export_c_symbol!(xa_set_mark);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn xa_clear_mark(xa: *mut bindings::xarray, index: c_ulong, mark: u32) {
    unsafe {
        xa_lock(xa);
        __xa_clear_mark(xa, index, mark);
        xa_unlock(xa);
    }
}
kernel::export_c_symbol!(xa_clear_mark);

// ---------------------------------------------------------------------------
// Find API.
// ---------------------------------------------------------------------------

/// # Safety
/// Upstream contract: takes and releases the RCU lock.
#[export]
pub unsafe extern "C" fn xa_find(
    xa: *mut bindings::xarray,
    indexp: *mut c_ulong,
    max: c_ulong,
    filter: u32,
) -> *mut c_void {
    unsafe {
        let mut xas = xa_state_new(xa, *indexp);
        let xas = core::ptr::addr_of_mut!(xas);
        let mut entry: *mut c_void;

        bindings::xa_rcu_read_lock();
        loop {
            if filter < XA_MAX_MARKS {
                entry = xas_find_marked(xas, max, filter);
            } else {
                entry = xas_find(xas, max);
            }
            if !xas_retry_pub(xas, entry as usize) {
                break;
            }
        }
        bindings::xa_rcu_read_unlock();

        if !entry.is_null() {
            *indexp = (*xas).xa_index;
        }
        entry
    }
}
kernel::export_c_symbol!(xa_find);

unsafe fn xas_sibling_in_range(xas: *mut bindings::xa_state) -> bool {
    unsafe {
        let node = (*xas).xa_node;

        if !cfg!(CONFIG_XARRAY_MULTI) || node.is_null() {
            return false;
        }
        let mask = ((XA_CHUNK_SIZE as usize) << (*node).shift) - 1;
        ((*xas).xa_index & mask) > (((*xas).xa_offset as usize) << (*node).shift)
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn xa_find_after(
    xa: *mut bindings::xarray,
    indexp: *mut c_ulong,
    max: c_ulong,
    filter: u32,
) -> *mut c_void {
    unsafe {
        let mut xas = xa_state_new(xa, (*indexp).wrapping_add(1));
        let xas = core::ptr::addr_of_mut!(xas);
        let mut entry: *mut c_void;

        if (*xas).xa_index == 0 {
            return core::ptr::null_mut();
        }

        bindings::xa_rcu_read_lock();
        loop {
            if filter < XA_MAX_MARKS {
                entry = xas_find_marked(xas, max, filter);
            } else {
                entry = xas_find(xas, max);
            }

            if xas_invalid_pub(xas) {
                break;
            }
            if xas_sibling_in_range(xas) {
                continue;
            }
            if !xas_retry_pub(xas, entry as usize) {
                break;
            }
        }
        bindings::xa_rcu_read_unlock();

        if !entry.is_null() {
            *indexp = (*xas).xa_index;
        }
        entry
    }
}
kernel::export_c_symbol!(xa_find_after);

#[inline(always)]
unsafe fn xas_invalid_pub(xas: *mut bindings::xa_state) -> bool {
    unsafe { xas_invalid(xas) }
}

// ---------------------------------------------------------------------------
// Extract / delete_node / destroy.
// ---------------------------------------------------------------------------

unsafe fn xas_extract_present(
    xas: *mut bindings::xa_state,
    dst: *mut *mut c_void,
    max: usize,
    n: u32,
) -> u32 {
    unsafe {
        let mut i = 0u32;

        bindings::xa_rcu_read_lock();
        // exact xas_for_each(xas, entry, max): the continue path also runs
        // the macro's continuation step xas_next_entry().
        let mut entry = xas_find(xas, max);
        while !entry.is_null() {
            if !xas_retry_pub(xas, entry as usize) {
                *dst.add(i as usize) = entry;
                i += 1;
                if i == n {
                    break;
                }
            }
            entry = xas_next_entry(xas, max) as *mut c_void;
        }
        bindings::xa_rcu_read_unlock();

        i
    }
}

unsafe fn xas_extract_marked(
    xas: *mut bindings::xa_state,
    dst: *mut *mut c_void,
    max: usize,
    n: u32,
    mark: u32,
) -> u32 {
    unsafe {
        let mut i = 0u32;

        bindings::xa_rcu_read_lock();
        // exact xas_for_each_marked(xas, entry, max, mark) continuation.
        let mut entry = xas_find_marked(xas, max, mark);
        while !entry.is_null() {
            if !xas_retry_pub(xas, entry as usize) {
                *dst.add(i as usize) = entry;
                i += 1;
                if i == n {
                    break;
                }
            }
            entry = xas_next_marked(xas, max, mark) as *mut c_void;
        }
        bindings::xa_rcu_read_unlock();

        i
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn xa_extract(
    xa: *mut bindings::xarray,
    dst: *mut *mut c_void,
    start: c_ulong,
    max: c_ulong,
    n: c_uint,
    filter: u32,
) -> c_uint {
    unsafe {
        let mut xas = xa_state_new(xa, start);
        let xas = core::ptr::addr_of_mut!(xas);

        if n == 0 {
            return 0;
        }

        if filter < XA_MAX_MARKS {
            xas_extract_marked(xas, dst, max, n, filter)
        } else {
            xas_extract_present(xas, dst, max, n)
        }
    }
}
kernel::export_c_symbol!(xa_extract);

/// # Safety
/// Upstream contract: xa_lock held; for the benefit of the test suite.
#[export]
pub unsafe extern "C" fn xa_delete_node(node: *mut bindings::xa_node, update: bindings::xa_update_node_t) {
    unsafe {
        let xa = (*node).array;
        let mut xas = bindings::xa_state {
            xa,
            xa_index: ((*node).offset as usize) << ((*node).shift as usize + XA_CHUNK_SHIFT as usize),
            xa_shift: (*node).shift + XA_CHUNK_SHIFT as u8,
            xa_sibs: 0,
            xa_offset: (*node).offset,
            xa_pad: 0,
            xa_node: xa_parent_locked_pub(xa, node),
            xa_alloc: core::ptr::null_mut(),
            xa_update: update,
            xa_lru: core::ptr::null_mut(),
        };

        xas_store(core::ptr::addr_of_mut!(xas), core::ptr::null_mut());
    }
}
kernel::export_c_symbol_gpl!(xa_delete_node);

#[inline(always)]
unsafe fn xa_parent_locked_pub(xa: *mut bindings::xarray, node: *mut bindings::xa_node) -> *mut bindings::xa_node {
    unsafe { xa_parent_locked(xa, node) }
}

/// # Safety
/// Upstream contract: takes and releases xa_lock irqsave.
#[export]
pub unsafe extern "C" fn xa_destroy(xa: *mut bindings::xarray) {
    unsafe {
        let mut xas = xa_state_new(xa, 0);
        let xas = core::ptr::addr_of_mut!(xas);

        (*xas).xa_node = core::ptr::null_mut();
        let lock = core::ptr::addr_of_mut!((*xa).xa_lock);
        let flags = bindings::xa_lock_irqsave(lock);
        let entry = xa_head_locked_pub(xa);
        bindings::xa_head_init(xa, core::ptr::null_mut());
        xas_init_marks(xas);
        if xa_zero_busy_pub(xa) {
            xa_mark_clear_pub(xa, XA_FREE_MARK);
        }
        if xa_is_node(entry) {
            xas_free_nodes_pub(xas, xa_to_node(entry) as *mut bindings::xa_node);
        }
        bindings::xa_unlock_irqrestore(lock, flags);
    }
}
kernel::export_c_symbol!(xa_destroy);

#[inline(always)]
unsafe fn xa_head_locked_pub(xa: *mut bindings::xarray) -> usize {
    unsafe { xa_head_locked(xa) }
}

#[inline(always)]
unsafe fn xa_zero_busy_pub(xa: *mut bindings::xarray) -> bool {
    unsafe { xa_zero_busy(xa) }
}

#[inline(always)]
unsafe fn xa_mark_clear_pub(xa: *mut bindings::xarray, mark: u32) {
    unsafe { xa_mark_clear(xa, mark) }
}

#[inline(always)]
unsafe fn xas_free_nodes_pub(xas: *mut bindings::xa_state, top: *mut bindings::xa_node) {
    unsafe { xas_free_nodes(xas, top) }
}

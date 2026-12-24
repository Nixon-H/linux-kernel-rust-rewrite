// SPDX-License-Identifier: GPL-2.0
//! Batch 0177: lib/test_xarray.c migration — upstream xarray validation
//! suite transcribed to Rust, validating the migrated xarray core
//! (lib/xarray.c -> xarray_rust.rs + companions).
//!
//! Harness: XA_BUG_ON count-based validation (tests_run/tests_passed)
//! executed at module init, reported through the established failure-
//! counting KUnit pattern.
//!
//! Adaptations (documented per evidence standards):
//! - CONFIG_TEST_XARRAY flipped m->y for boot validation; Kconfig entry
//!   gained `select XARRAY_MULTI` so the migration's multi-order paths
//!   (upstream compile-time gated) are compiled and validatable. This is
//!   upstream production-proven configuration (selected by THP).
//! - XA_DEBUG unset upstream in validation config: xa_dump is the empty
//!   stub path; XA_BUG_ON uses the counting expansion.
//! - Header-inline machinery (xa_insert/xa_alloc/xa_cmpxchg/xas_reload/
//!   xas_retry/xas_reset/xas_next_entry/locking compositions) transcribed
//!   in-test per the bitmap precedent; only exported symbols are
//!   reachable through bindings. Transcription reference:
//!   data/batch-0177-inline-reference.c plus migration xarray_xas.rs.
//! - Entry representation: bindings use *mut c_void at FFI boundaries;
//!   encoding arithmetic internally on usize exactly as the migration
//!   (xarray_encoding.rs) does.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};
use kernel::prelude::*;

// ---------------------------------------------------------------------------
// Encoding layer — exact transcriptions of include/linux/xarray.h inlines.
// Entries are usize-valued bit patterns; FFI casts at call boundaries.
// ---------------------------------------------------------------------------

const XA_CHUNK_SHIFT: usize = 6; // CONFIG_BASE_SMALL unset
const XA_CHUNK_MASK: usize = (1usize << XA_CHUNK_SHIFT) - 1;
const XAS_BOUNDS: usize = 1;
const XAS_RESTART: usize = 3;
const XA_ZERO_ENTRY: usize = (257usize << 2) | 2;
const XA_RETRY_ENTRY: usize = (256usize << 2) | 2;
const MAX_ERRNO: i64 = 4095;

#[inline]
fn xa_mk_internal(v: usize) -> usize {
    (v << 2) | 2
}

#[inline]
fn xa_is_internal(entry: usize) -> bool {
    (entry & 3) == 2
}

#[inline]
fn xa_is_err(entry: usize) -> bool {
    // entry >= xa_mk_internal(-MAX_ERRNO) in unsigned comparison terms:
    // upstream: unlikely(xa_is_internal(entry) && entry >= xa_mk_internal(-MAX_ERRNO))
    // -MAX_ERRNO as unsigned long wraps; the comparison is unsigned.
    xa_is_internal(entry) && entry >= xa_mk_internal((-MAX_ERRNO) as usize)
}

#[inline]
fn xa_err(entry: usize) -> i64 {
    if xa_is_err(entry) {
        (entry as i64) >> 2
    } else {
        0
    }
}

#[inline]
fn xa_mk_value(v: usize) -> usize {
    (v << 1) | 1
}

#[inline]
fn xa_to_value(entry: usize) -> usize {
    entry >> 1
}

#[inline]
fn xa_is_value(entry: usize) -> bool {
    (entry & 1) != 0
}

#[inline]
fn xa_is_zero(entry: usize) -> bool {
    entry == XA_ZERO_ENTRY
}

#[inline]
fn xa_is_retry(entry: usize) -> bool {
    entry == XA_RETRY_ENTRY
}

#[inline]
fn xa_is_sibling(entry: usize) -> bool {
    xa_is_internal(entry) && (entry < xa_mk_internal(256))
}

#[inline]
fn xa_to_sibling(entry: usize) -> usize {
    entry >> 2
}

#[inline]
fn xa_to_node(entry: usize) -> usize {
    entry.wrapping_sub(2)
}

#[inline]
fn xa_is_node(entry: usize) -> bool {
    xa_is_internal(entry) && entry > 4096
}

// xa_mk_index test helper: kernel test file defines
//   xa_mk_value(index & LONG_MAX)
#[inline]
fn xa_mk_index(index: usize) -> usize {
    xa_mk_value(index & (usize::MAX >> 1))
}

// ---------------------------------------------------------------------------
// xa_state initialization — exact __XA_STATE / XA_STATE_ORDER semantics.
// ---------------------------------------------------------------------------

#[inline]
unsafe fn xa_state_init(xas: *mut bindings::xa_state, xa: *mut bindings::xarray, index: usize) {
    unsafe {
        core::ptr::write_bytes(xas as *mut u8, 0, core::mem::size_of::<bindings::xa_state>());
        (*xas).xa = xa;
        (*xas).xa_index = index as c_ulong;
        (*xas).xa_shift = 0;
        (*xas).xa_sibs = 0;
        (*xas).xa_offset = 0;
        (*xas).xa_pad = 0;
        (*xas).xa_node = XAS_RESTART as *mut bindings::xa_node;
        (*xas).xa_alloc = core::ptr::null_mut();
        (*xas).xa_update = None;
        (*xas).xa_lru = core::ptr::null_mut();
    }
}

#[inline]
unsafe fn xa_state_init_order(
    xas: *mut bindings::xa_state,
    xa: *mut bindings::xarray,
    index: usize,
    order: usize,
) {
    let aligned = (index >> order) << order;
    let shift = order - (order % XA_CHUNK_SHIFT);
    let sibs = (1usize << (order % XA_CHUNK_SHIFT)) - 1;
    unsafe {
        xa_state_init(xas, xa, aligned);
        (*xas).xa_shift = shift as u8;
        (*xas).xa_sibs = sibs as u8;
    }
}

// ---------------------------------------------------------------------------
// Locking / RCU helpers — helper-glue bindings (helpers/xarray.c, rcu.c).
// ---------------------------------------------------------------------------

#[inline]
unsafe fn xa_lock(xa: *mut bindings::xarray) {
    unsafe { bindings::xaspin_lock(core::ptr::addr_of_mut!((*xa).xa_lock)) }
}

#[inline]
unsafe fn xa_unlock(xa: *mut bindings::xarray) {
    unsafe { bindings::xaspin_unlock(core::ptr::addr_of_mut!((*xa).xa_lock)) }
}

#[inline]
unsafe fn xas_lock(xas: *mut bindings::xa_state) {
    unsafe { xa_lock((*xas).xa) }
}

#[inline]
unsafe fn xas_unlock(xas: *mut bindings::xa_state) {
    unsafe { xa_unlock((*xas).xa) }
}

#[inline]
unsafe fn rcu_lock() {
    unsafe { bindings::rcu_read_lock() }
}

#[inline]
unsafe fn rcu_unlock() {
    unsafe { bindings::rcu_read_unlock() }
}

// ---------------------------------------------------------------------------
// xa_node accessors — helper-glue bindings, same as migration xarray_xas.rs.
// ---------------------------------------------------------------------------

#[inline]
unsafe fn xa_head(xa: *mut bindings::xarray) -> usize {
    unsafe { bindings::xa_head_check(xa) as usize }
}

#[inline]
unsafe fn xa_entry(xa: *mut bindings::xarray, node: *mut bindings::xa_node, offset: u32) -> usize {
    unsafe { bindings::xa_slot_check(xa, node, offset) as usize }
}

// ---------------------------------------------------------------------------
// xas machinery — exact transcriptions of the upstream header inlines.
// XARRAY_MULTI is compiled in (config select), so the multi-order path in
// xas_reload is unconditional here, matching upstream compile-time gating.
// ---------------------------------------------------------------------------

#[inline]
unsafe fn xas_reset(xas: *mut bindings::xa_state) {
    unsafe { (*xas).xa_node = XAS_RESTART as *mut bindings::xa_node }
}

#[inline]
unsafe fn xas_error(xas: *mut bindings::xa_state) -> i64 {
    unsafe { xa_err((*xas).xa_node as usize) }
}

#[inline]
unsafe fn xas_set_err(xas: *mut bindings::xa_state, err: i64) {
    // XA_ERROR(errno): ((unsigned long)errno << 2) | 2 — errno negative,
    // arithmetic in unsigned-long domain exactly as upstream.
    unsafe {
        (*xas).xa_node = (((err as usize) << 2) | 2) as *mut bindings::xa_node
    }
}

#[inline]
unsafe fn xas_retry(xas: *mut bindings::xa_state, entry: usize) -> bool {
    if xa_is_zero(entry) {
        return true;
    }
    if !xa_is_retry(entry) {
        return false;
    }
    unsafe { xas_reset(xas) };
    true
}

#[inline]
unsafe fn xas_reload(xas: *mut bindings::xa_state) -> usize {
    unsafe {
        let node = (*xas).xa_node;
        if node.is_null() {
            return xa_head((*xas).xa);
        }
        // CONFIG_XARRAY_MULTI path (compile-time enabled):
        let offset = (((*xas).xa_index as usize) >> (*node).shift) & XA_CHUNK_MASK;
        let entry = xa_entry((*xas).xa, node, offset as u32);
        if !xa_is_sibling(entry) {
            return entry;
        }
        let offset2 = xa_to_sibling(entry);
        xa_entry((*xas).xa, node, offset2 as u32)
    }
}

#[inline]
unsafe fn xas_set(xas: *mut bindings::xa_state, index: usize) {
    unsafe {
        (*xas).xa_index = index as c_ulong;
        xas_reset(xas);
    }
}

// xas_next_entry: exact transcription of upstream xarray.h inline —
// fast-path single-node walk; falls back to exported xas_find whenever
// the walk leaves the simple in-node case.
#[inline]
unsafe fn xas_not_node(node: *mut bindings::xa_node) -> bool {
    (node as usize & 3) != 0 || node.is_null()
}

#[inline]
unsafe fn xas_next_entry(xas: *mut bindings::xa_state, max: usize) -> usize {
    unsafe {
        let node = (*xas).xa_node;
        if xas_not_node(node)
            || (*node).shift != 0
            || (*xas).xa_offset as usize != ((*xas).xa_index as usize) & XA_CHUNK_MASK
        {
            return bindings::xas_find(xas, max as c_ulong) as usize;
        }

        loop {
            if (*xas).xa_index as usize >= max {
                return bindings::xas_find(xas, max as c_ulong) as usize;
            }
            if (*xas).xa_offset as usize == XA_CHUNK_MASK {
                return bindings::xas_find(xas, max as c_ulong) as usize;
            }
            let entry = xa_entry((*xas).xa, node, (*xas).xa_offset as u32 + 1);
            if xa_is_internal(entry) {
                return bindings::xas_find(xas, max as c_ulong) as usize;
            }
            (*xas).xa_offset += 1;
            (*xas).xa_index += 1;
            if entry != 0 {
                return entry;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Entry compositions — exact upstream lock-wrapped underscore calls.
// ---------------------------------------------------------------------------

#[inline]
unsafe fn xa_init_flags(xa: *mut bindings::xarray, flags: bindings::gfp_t) {
    unsafe {
        bindings::__spin_lock_init(
            core::ptr::addr_of_mut!((*xa).xa_lock),
            c"xa_lock".as_ptr().cast(),
            core::ptr::null_mut(),
        );
        (*xa).xa_flags = flags;
        (*xa).xa_head = core::ptr::null_mut();
    }
}

#[inline]
unsafe fn xa_init(xa: *mut bindings::xarray) {
    unsafe { xa_init_flags(xa, 0) }
}

#[inline]
unsafe fn xa_empty(xa: *mut bindings::xarray) -> bool {
    unsafe { (*xa).xa_head.is_null() }
}

#[inline]
unsafe fn xa_insert(xa: *mut bindings::xarray, index: usize, entry: usize, gfp: bindings::gfp_t) -> c_int {
    unsafe {
        xa_lock(xa);
        let err = bindings::__xa_insert(xa, index as c_ulong, entry as *mut c_void, gfp);
        xa_unlock(xa);
        err
    }
}

#[inline]
unsafe fn xa_cmpxchg(
    xa: *mut bindings::xarray,
    index: usize,
    old: usize,
    entry: usize,
    gfp: bindings::gfp_t,
) -> usize {
    unsafe {
        xa_lock(xa);
        let curr = bindings::__xa_cmpxchg(
            xa,
            index as c_ulong,
            old as *mut c_void,
            entry as *mut c_void,
            gfp,
        ) as usize;
        xa_unlock(xa);
        curr
    }
}

#[inline]
unsafe fn xa_alloc(
    xa: *mut bindings::xarray,
    id: *mut u32,
    entry: usize,
    limit: bindings::xa_limit,
    gfp: bindings::gfp_t,
) -> c_int {
    unsafe {
        xa_lock(xa);
        let err = bindings::__xa_alloc(xa, id, entry as *mut c_void, limit, gfp);
        xa_unlock(xa);
        err
    }
}

#[inline]
unsafe fn xa_reserve(xa: *mut bindings::xarray, index: usize, gfp: bindings::gfp_t) -> c_int {
    unsafe { xa_err(xa_cmpxchg(xa, index, 0, XA_ZERO_ENTRY, gfp)) as c_int }
}

#[inline]
unsafe fn xa_release(xa: *mut bindings::xarray, index: usize) {
    unsafe { xa_cmpxchg(xa, index, XA_ZERO_ENTRY, 0, 0) };
}

// xa_limit constants: xa_limit_32b = XA_LIMIT(0, UINT_MAX)
#[inline]
fn xa_limit_32b() -> bindings::xa_limit {
    bindings::xa_limit { min: 0, max: u32::MAX }
}

#[inline]
fn xa_limit_31b() -> bindings::xa_limit {
    bindings::xa_limit { min: 0, max: i32::MAX as u32 }
}

// ---------------------------------------------------------------------------
// Test helpers — exact transcriptions of the test file's own statics.
// ---------------------------------------------------------------------------

#[inline]
unsafe fn xa_store_index(xa: *mut bindings::xarray, index: usize, gfp: bindings::gfp_t) -> usize {
    unsafe {
        bindings::xa_store(xa, index as c_ulong, xa_mk_index(index) as *mut c_void, gfp) as usize
    }
}

// xa_store_order test helper: XA_STATE_ORDER + do/while xas_nomem loop.
unsafe fn xa_store_order(
    xa: *mut bindings::xarray,
    index: usize,
    order: usize,
    entry: usize,
    gfp: bindings::gfp_t,
) -> usize {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init_order(&mut xas, xa, index, order);
        let mut curr;
        loop {
            xas_lock(&mut xas);
            curr = bindings::xas_store(&mut xas, entry as *mut c_void) as usize;
            xas_unlock(&mut xas);
            if !bindings::xas_nomem(&mut xas, gfp) {
                break;
            }
        }
        curr
    }
}

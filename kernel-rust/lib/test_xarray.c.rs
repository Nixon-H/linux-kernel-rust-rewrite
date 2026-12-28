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
use kernel::ffi::{c_int, c_ulong, c_void};
use kernel::prelude::*;

extern "C" {
    fn __list_del_entry_valid_or_report(entry: *mut bindings::list_head) -> bool;
}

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
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn xa_store_order(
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

// ---------------------------------------------------------------------------
// Static xarray definitions — upstream uses file-scope DEFINE_XARRAY
// compile-time initializers; Rust initializes the same flag values at
// module init through the xa_init_flags helper. Documented adaptation:
// storage is static, initialization is runtime-once before any test runs.
// XA_FLAGS_ALLOC  = XA_FLAGS_TRACK_FREE | XA_FLAGS_MARK(XA_FREE_MARK)
// XA_FLAGS_ALLOC1 = XA_FLAGS_TRACK_FREE | XA_FLAGS_ZERO_BUSY
// XA_FLAGS_MARK(mark) = (1U << ___GFP_LAST_BIT) << mark  (24 in this config,
// read from bindings exactly as the migration does — never hardcoded).
// ---------------------------------------------------------------------------

const XA_FLAGS_TRACK_FREE: u32 = 4;
const XA_FLAGS_ZERO_BUSY: u32 = 8;

#[inline]
fn xa_flags_mark(mark: u32) -> u32 {
    (1u32 << bindings::___GFP_LAST_BIT) << mark
}

#[inline]
fn xa_flags_alloc() -> u32 {
    XA_FLAGS_TRACK_FREE | xa_flags_mark(0) // XA_FREE_MARK == XA_MARK_0 == 0
}

#[inline]
fn xa_flags_alloc1() -> u32 {
    XA_FLAGS_TRACK_FREE | XA_FLAGS_ZERO_BUSY
}

// static storage — zeroed at load, initialized once in module init.
// xarray is small (lock + flags + head); static mut with unsafe access
// confined to single-threaded module-init/test execution context.
static mut ARRAY: core::mem::MaybeUninit<bindings::xarray> = core::mem::MaybeUninit::uninit();
static mut XA0: core::mem::MaybeUninit<bindings::xarray> = core::mem::MaybeUninit::uninit();
static mut XA1: core::mem::MaybeUninit<bindings::xarray> = core::mem::MaybeUninit::uninit();

unsafe fn array_ptr() -> *mut bindings::xarray {
    core::ptr::addr_of_mut!(ARRAY) as *mut bindings::xarray
}

unsafe fn xa0_ptr() -> *mut bindings::xarray {
    core::ptr::addr_of_mut!(XA0) as *mut bindings::xarray
}

unsafe fn xa1_ptr() -> *mut bindings::xarray {
    core::ptr::addr_of_mut!(XA1) as *mut bindings::xarray
}

// ---------------------------------------------------------------------------
// XA_BUG_ON validation harness — exact upstream counting semantics:
// every check increments tests_run; failures printk + count as failed,
// successes increment tests_passed. dump_stack upstream is diagnostic.
// ---------------------------------------------------------------------------

static mut TESTS_RUN: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);
static mut TESTS_FAILED: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

#[inline]
fn xa_bug_on(cond: bool) {
    use core::sync::atomic::Ordering;
    unsafe {
        (*core::ptr::addr_of_mut!(TESTS_RUN)).fetch_add(1, Ordering::Relaxed);
        if cond {
            (*core::ptr::addr_of_mut!(TESTS_FAILED)).fetch_add(1, Ordering::Relaxed);
        }
    }
}

// ---------------------------------------------------------------------------
// Test-body helpers — exact transcriptions of test file statics.
// ---------------------------------------------------------------------------

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn xa_insert_index(xa: *mut bindings::xarray, index: usize) {
    unsafe {
        xa_bug_on(xa_insert(xa, index, xa_mk_index(index), bindings::GFP_KERNEL) != 0);
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn xa_alloc_index(xa: *mut bindings::xarray, index: usize, gfp: bindings::gfp_t) {
    unsafe {
        let mut id: u32 = 0;
        xa_bug_on(xa_alloc(xa, &mut id, xa_mk_index(index), xa_limit_32b(), gfp) != 0);
        xa_bug_on(id as usize != index);
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn xa_erase_index(xa: *mut bindings::xarray, index: usize) {
    unsafe {
        xa_bug_on(bindings::xa_erase(xa, index as c_ulong) as usize != xa_mk_index(index));
        xa_bug_on(bindings::xa_load(xa, index as c_ulong) as usize != 0);
    }
}

// ---------------------------------------------------------------------------
// Section transcriptions — upstream file order.
// ---------------------------------------------------------------------------

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_xa_err(xa: *mut bindings::xarray) {
    unsafe {
        xa_bug_on(xa_err(xa_store_index(xa, 0, bindings::GFP_NOWAIT)) != 0);
        xa_bug_on(xa_err(bindings::xa_erase(xa, 0) as usize) != 0);
        // #ifndef __KERNEL__ section omitted: kernel never fails GFP_NOWAIT.
        xa_bug_on(xa_err(xa_store_index(xa, 1, bindings::GFP_KERNEL)) != 0);
        xa_bug_on(xa_err(
            bindings::xa_store(xa, 1, xa_mk_value(0) as *mut c_void, bindings::GFP_KERNEL) as usize,
        ) != 0);
        xa_bug_on(xa_err(bindings::xa_erase(xa, 1) as usize) != 0);
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_xas_retry(xa: *mut bindings::xarray) {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init(&mut xas, xa, 0);

        xa_store_index(xa, 0, bindings::GFP_KERNEL);
        xa_store_index(xa, 1, bindings::GFP_KERNEL);

        rcu_lock();
        xa_bug_on(bindings::xas_find(&mut xas, c_ulong::MAX) as usize != xa_mk_value(0));
        xa_erase_index(xa, 1);
        xa_bug_on(!xa_is_retry(xas_reload(&mut xas)));
        xa_bug_on(xas_retry(&mut xas, 0));
        xa_bug_on(xas_retry(&mut xas, xa_mk_value(0)));
        xas_reset(&mut xas);
        xa_bug_on(xas.xa_node as usize != XAS_RESTART);
        xa_bug_on(xas_next_entry(&mut xas, c_ulong::MAX as usize) != xa_mk_value(0));
        xa_bug_on(!(xas.xa_node as usize == 0));
        rcu_unlock();

        xa_bug_on(xa_store_index(xa, 1, bindings::GFP_KERNEL) != 0);

        rcu_lock();
        xa_bug_on(!xa_is_internal(xas_reload(&mut xas)));
        xas.xa_node = XAS_RESTART as *mut bindings::xa_node;
        xa_bug_on(xas_next_entry(&mut xas, c_ulong::MAX as usize) != xa_mk_value(0));
        rcu_unlock();

        // iterate through retry entries
        xas_lock(&mut xas);
        xas_set(&mut xas, 0);
        bindings::xas_store(&mut xas, XA_RETRY_ENTRY as *mut c_void);
        xas_set(&mut xas, 1);
        bindings::xas_store(&mut xas, XA_RETRY_ENTRY as *mut c_void);

        xas_set(&mut xas, 0);
        // xas_for_each(xas, entry, ULONG_MAX) expansion:
        let mut entry = bindings::xas_find(&mut xas, c_ulong::MAX) as usize;
        while entry != 0 {
            bindings::xas_store(&mut xas, xa_mk_index(xas.xa_index as usize) as *mut c_void);
            entry = xas_next_entry(&mut xas, c_ulong::MAX as usize);
        }
        xas_unlock(&mut xas);

        xa_erase_index(xa, 0);
        xa_erase_index(xa, 1);
    }
}

// ---------------------------------------------------------------------------
// Marked-iteration machinery — exact upstream inline transcriptions.
// xas_find_chunk: node->marks[mark] bit scan. XA_CHUNK_SIZE==BITS_PER_LONG
// (64) on this target, so the single-word fast path applies.
// ---------------------------------------------------------------------------

#[inline]
unsafe fn xas_find_chunk(xas: *mut bindings::xa_state, advance: bool, mark: u32) -> u32 {
    unsafe {
        let node = (*xas).xa_node;
        // node->marks is a union member array [3][1] of unsigned long on
        // 64-bit (XA_CHUNK_SIZE == BITS_PER_LONG): marks[mark][0].
        let marks = &(*node).__bindgen_anon_2;
        let addr = &marks.marks[mark as usize][0] as *const usize;
        let mut offset = (*xas).xa_offset as u32;
        if advance {
            offset += 1;
        }
        // XA_CHUNK_SIZE == BITS_PER_LONG fast path:
        if offset < 64 {
            let data = core::ptr::read_volatile(addr) & (!0usize << offset);
            if data != 0 {
                return data.trailing_zeros();
            }
        }
        64 // XA_CHUNK_SIZE
    }
}

#[inline]
unsafe fn xas_next_marked(xas: *mut bindings::xa_state, max: usize, mark: u32) -> usize {
    unsafe {
        let node = (*xas).xa_node;
        if xas_not_node(node) || (*node).shift != 0 {
            return bindings::xas_find_marked(xas, max as c_ulong, mark) as usize;
        }
        let offset = xas_find_chunk(xas, true, mark);
        (*xas).xa_offset = offset as u8;
        (*xas).xa_index = ((((*xas).xa_index as usize) & !XA_CHUNK_MASK) + offset as usize) as c_ulong;
        if (*xas).xa_index as usize > max {
            return 0;
        }
        if offset == 64 {
            return bindings::xas_find_marked(xas, max as c_ulong, mark) as usize;
        }
        let entry = xa_entry((*xas).xa, node, offset);
        if entry == 0 {
            return bindings::xas_find_marked(xas, max as c_ulong, mark) as usize;
        }
        entry
    }
}


// xas_next: exact upstream inline — single-arg fast path over __xas_next.
#[inline]
unsafe fn xas_next1(xas: *mut bindings::xa_state) -> usize {
    unsafe {
        let node = (*xas).xa_node;
        if xas_not_node(node) || (*node).shift != 0 || (*xas).xa_offset as usize == XA_CHUNK_MASK {
            return bindings::__xas_next(xas) as usize;
        }
        (*xas).xa_index += 1;
        (*xas).xa_offset += 1;
        xa_entry((*xas).xa, node, (*xas).xa_offset as u32)
    }
}

const XA_PRESENT: bindings::xa_mark_t = 8;
const XA_MARK_0: u32 = 0;
const XA_MARK_1: u32 = 1;
const XA_MARK_2: u32 = 2;

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_xa_load(xa: *mut bindings::xarray) {
    unsafe {
        for i in 0..1024usize {
            for j in 0..1024usize {
                let entry = bindings::xa_load(xa, j as c_ulong) as usize;
                if j < i {
                    xa_bug_on(xa_to_value(entry) != j);
                } else {
                    xa_bug_on(entry != 0);
                }
            }
            xa_bug_on(xa_store_index(xa, i, bindings::GFP_KERNEL) != 0);
        }

        for i in 0..1024usize {
            for j in 0..1024usize {
                let entry = bindings::xa_load(xa, j as c_ulong) as usize;
                if j >= i {
                    xa_bug_on(xa_to_value(entry) != j);
                } else {
                    xa_bug_on(entry != 0);
                }
            }
            xa_erase_index(xa, i);
        }
        xa_bug_on(!xa_empty(xa));
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_xa_mark_1(xa: *mut bindings::xarray, index: usize) {
    unsafe {
        let max_order = 8usize; // CONFIG_XARRAY_MULTI enabled

        // NULL elements have no marks set
        xa_bug_on(bindings::xa_get_mark(xa, index as c_ulong, XA_MARK_0));
        bindings::xa_set_mark(xa, index as c_ulong, XA_MARK_0);
        xa_bug_on(bindings::xa_get_mark(xa, index as c_ulong, XA_MARK_0));

        // storing a pointer will not make a mark appear
        xa_bug_on(xa_store_index(xa, index, bindings::GFP_KERNEL) != 0);
        xa_bug_on(bindings::xa_get_mark(xa, index as c_ulong, XA_MARK_0));
        bindings::xa_set_mark(xa, index as c_ulong, XA_MARK_0);
        xa_bug_on(!bindings::xa_get_mark(xa, index as c_ulong, XA_MARK_0));

        // setting one mark will not set another mark
        xa_bug_on(bindings::xa_get_mark(xa, (index + 1) as c_ulong, XA_MARK_0));
        xa_bug_on(bindings::xa_get_mark(xa, index as c_ulong, XA_MARK_1));

        // storing NULL clears marks, and they can't be set again
        xa_erase_index(xa, index);
        xa_bug_on(!xa_empty(xa));
        xa_bug_on(bindings::xa_get_mark(xa, index as c_ulong, XA_MARK_0));
        bindings::xa_set_mark(xa, index as c_ulong, XA_MARK_0);
        xa_bug_on(bindings::xa_get_mark(xa, index as c_ulong, XA_MARK_0));

        // multi-index entry over marked entries takes the union of marks
        // (upstream BUG_ON((index % 4) != 0) — call sites pass aligned)
        for order in 2..max_order {
            let base = index & !((1usize << order) - 1);
            let next = base + (1usize << order);

            xa_bug_on(xa_store_index(xa, index + 1, bindings::GFP_KERNEL) != 0);
            bindings::xa_set_mark(xa, (index + 1) as c_ulong, XA_MARK_0);
            xa_bug_on(xa_store_index(xa, index + 2, bindings::GFP_KERNEL) != 0);
            bindings::xa_set_mark(xa, (index + 2) as c_ulong, XA_MARK_2);
            xa_bug_on(xa_store_index(xa, next, bindings::GFP_KERNEL) != 0);
            xa_store_order(xa, index, order, xa_mk_index(index), bindings::GFP_KERNEL);
            for i in base..next {
                let mut xas: bindings::xa_state = core::mem::zeroed();
                xa_state_init(&mut xas, xa, i);
                let mut seen = 0usize;

                xa_bug_on(!bindings::xa_get_mark(xa, i as c_ulong, XA_MARK_0));
                xa_bug_on(bindings::xa_get_mark(xa, i as c_ulong, XA_MARK_1));
                xa_bug_on(!bindings::xa_get_mark(xa, i as c_ulong, XA_MARK_2));

                // two elements visible
                rcu_lock();
                let mut entry = bindings::xas_find(&mut xas, c_ulong::MAX) as usize;
                while entry != 0 {
                    seen += 1;
                    entry = xas_next_entry(&mut xas, c_ulong::MAX as usize);
                }
                rcu_unlock();
                xa_bug_on(seen != 2);

                // one of which is marked — xas_for_each_marked expansion
                xas_set(&mut xas, 0);
                seen = 0;
                rcu_lock();
                let mut entry = bindings::xas_find_marked(&mut xas, c_ulong::MAX, XA_MARK_0) as usize;
                while entry != 0 {
                    seen += 1;
                    entry = xas_next_marked(&mut xas, c_ulong::MAX as usize, XA_MARK_0);
                }
                rcu_unlock();
                xa_bug_on(seen != 1);
            }
            xa_bug_on(bindings::xa_get_mark(xa, next as c_ulong, XA_MARK_0));
            xa_bug_on(bindings::xa_get_mark(xa, next as c_ulong, XA_MARK_1));
            xa_bug_on(bindings::xa_get_mark(xa, next as c_ulong, XA_MARK_2));
            xa_erase_index(xa, index);
            xa_erase_index(xa, next);
            xa_bug_on(!xa_empty(xa));
        }
        xa_bug_on(!xa_empty(xa));
    }
}

#[inline]
unsafe fn xa_entry_locked(xa: *mut bindings::xarray, node: *mut bindings::xa_node, offset: u32) -> usize {
    unsafe { bindings::xa_slot_protected(xa, node, offset) as usize }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_xa_mark_2(xa: *mut bindings::xarray) {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init(&mut xas, xa, 0);
        let mut count = 0u32;

        xa_store_index(xa, 0, bindings::GFP_KERNEL);
        bindings::xa_set_mark(xa, 0, XA_MARK_0);
        xas_lock(&mut xas);
        bindings::xas_load(&mut xas);
        bindings::xas_init_marks(&mut xas);
        xas_unlock(&mut xas);
        xa_bug_on(bindings::xa_get_mark(xa, 0, XA_MARK_0));

        for index in 3500..4500usize {
            xa_store_index(xa, index, bindings::GFP_KERNEL);
            bindings::xa_set_mark(xa, index as c_ulong, XA_MARK_0);
        }

        xas_reset(&mut xas);
        rcu_lock();
        let mut entry = bindings::xas_find_marked(&mut xas, c_ulong::MAX, XA_MARK_0) as usize;
        while entry != 0 {
            count += 1;
            entry = xas_next_marked(&mut xas, c_ulong::MAX as usize, XA_MARK_0);
        }
        rcu_unlock();
        xa_bug_on(count != 1000);

        xas_lock(&mut xas);
        let mut entry = bindings::xas_find(&mut xas, c_ulong::MAX) as usize;
        while entry != 0 {
            bindings::xas_init_marks(&mut xas);
            xa_bug_on(!bindings::xa_get_mark(xa, xas.xa_index, XA_MARK_0));
            xa_bug_on(!bindings::xas_get_mark(&mut xas, XA_MARK_0));
            entry = xas_next_entry(&mut xas, c_ulong::MAX as usize);
        }
        xas_unlock(&mut xas);

        bindings::xa_destroy(xa);
    }
}

unsafe fn check_xa_mark_3(xa: *mut bindings::xarray) {
    // CONFIG_XARRAY_MULTI-gated upstream; compiled in here.
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init(&mut xas, xa, 0x41);
        let mut count = 0i32;

        xa_store_order(xa, 0x40, 2, xa_mk_index(0x40), bindings::GFP_KERNEL);
        bindings::xa_set_mark(xa, 0x41, XA_MARK_0);

        rcu_lock();
        let mut entry = bindings::xas_find_marked(&mut xas, c_ulong::MAX, XA_MARK_0) as usize;
        while entry != 0 {
            count += 1;
            xa_bug_on(entry != xa_mk_index(0x40));
            entry = xas_next_marked(&mut xas, c_ulong::MAX as usize, XA_MARK_0);
        }
        xa_bug_on(count != 1);
        rcu_unlock();
        bindings::xa_destroy(xa);
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_xa_mark(xa: *mut bindings::xarray) {
    use core::sync::atomic::Ordering;
    unsafe {
        let mut index = 0usize;
        while index < 16384 {
            let before = (*core::ptr::addr_of_mut!(TESTS_FAILED)).load(Ordering::Relaxed);
            check_xa_mark_1(xa, index);
            let after = (*core::ptr::addr_of_mut!(TESTS_FAILED)).load(Ordering::Relaxed);
            if after != before {
                pr_info!("xa_mark_1 index {}: {} failures\n", index, after - before);
            }
            index += 4;
        }
        let before = (*core::ptr::addr_of_mut!(TESTS_FAILED)).load(Ordering::Relaxed);
        check_xa_mark_2(xa);
        let after = (*core::ptr::addr_of_mut!(TESTS_FAILED)).load(Ordering::Relaxed);
        if after != before {
            pr_info!("xa_mark_2: {} failures\n", after - before);
        }
        let before = (*core::ptr::addr_of_mut!(TESTS_FAILED)).load(Ordering::Relaxed);
        check_xa_mark_3(xa);
        let after = (*core::ptr::addr_of_mut!(TESTS_FAILED)).load(Ordering::Relaxed);
        if after != before {
            pr_info!("xa_mark_3: {} failures\n", after - before);
        }
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_xa_shrink(xa: *mut bindings::xarray) {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init(&mut xas, xa, 1);
        let max_order = 15usize; // CONFIG_XARRAY_MULTI enabled

        xa_bug_on(!xa_empty(xa));
        xa_bug_on(xa_store_index(xa, 0, bindings::GFP_KERNEL) != 0);
        xa_bug_on(xa_store_index(xa, 1, bindings::GFP_KERNEL) != 0);

        // erasing at 1 shrinks the tree and marks the node deleted
        xas_lock(&mut xas);
        xa_bug_on(bindings::xas_load(&mut xas) as usize != xa_mk_value(1));
        let node = xas.xa_node;
        xa_bug_on(xa_entry_locked(xa, node, 0) != xa_mk_value(0));
        xa_bug_on(bindings::xas_store(&mut xas, core::ptr::null_mut()) as usize != xa_mk_value(1));
        xa_bug_on(bindings::xa_load(xa, 1) as usize != 0);
        xa_bug_on(xas.xa_node as usize != XAS_BOUNDS);
        xa_bug_on(xa_entry_locked(xa, node, 0) != XA_RETRY_ENTRY);
        xa_bug_on(bindings::xas_load(&mut xas) as usize != 0);
        xas_unlock(&mut xas);
        xa_bug_on(bindings::xa_load(xa, 0) as usize != xa_mk_value(0));
        xa_erase_index(xa, 0);
        xa_bug_on(!xa_empty(xa));

        for order in 0..max_order {
            let max = (1usize << order) - 1;
            xa_store_order(xa, 0, order, xa_mk_value(0), bindings::GFP_KERNEL);
            xa_bug_on(bindings::xa_load(xa, max as c_ulong) as usize != xa_mk_value(0));
            xa_bug_on(bindings::xa_load(xa, (max + 1) as c_ulong) as usize != 0);
            rcu_lock();
            let node = xa_head(xa);
            rcu_unlock();
            xa_bug_on(xa_store_index(xa, usize::MAX, bindings::GFP_KERNEL) != 0);
            rcu_lock();
            xa_bug_on(xa_head(xa) == node);
            rcu_unlock();
            xa_bug_on(bindings::xa_load(xa, (max + 1) as c_ulong) as usize != 0);
            xa_erase_index(xa, usize::MAX);
            xa_bug_on((*xa).xa_head as usize != node);
            xa_erase_index(xa, 0);
        }
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_insert(xa: *mut bindings::xarray) {
    unsafe {
        for i in 0..1024usize {
            xa_insert_index(xa, i);
            xa_bug_on(bindings::xa_load(xa, (i.wrapping_sub(1)) as c_ulong) as usize != 0);
            xa_bug_on(bindings::xa_load(xa, (i + 1) as c_ulong) as usize != 0);
            xa_erase_index(xa, i);
        }

        for i in 10..64usize {
            xa_insert_index(xa, 1usize << i);
            xa_bug_on(bindings::xa_load(xa, ((1usize << i) - 1) as c_ulong) as usize != 0);
            xa_bug_on(bindings::xa_load(xa, ((1usize << i) + 1) as c_ulong) as usize != 0);
            xa_erase_index(xa, 1usize << i);

            xa_insert_index(xa, (1usize << i) - 1);
            xa_bug_on(bindings::xa_load(xa, ((1usize << i) - 2) as c_ulong) as usize != 0);
            xa_bug_on(bindings::xa_load(xa, (1usize << i) as c_ulong) as usize != 0);
            xa_erase_index(xa, (1usize << i) - 1);
        }

        xa_insert_index(xa, usize::MAX);
        xa_bug_on(bindings::xa_load(xa, 0) as usize != 0);
        xa_bug_on(bindings::xa_load(xa, usize::MAX - 1) as usize != 0);
        xa_erase_index(xa, usize::MAX);

        xa_bug_on(!xa_empty(xa));
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_cmpxchg(xa: *mut bindings::xarray) {
    unsafe {
        let five = xa_mk_value(5);
        let six = xa_mk_value(6);
        let lots = xa_mk_value(12345678);
        let ebusy = bindings::EBUSY as c_int;

        xa_bug_on(!xa_empty(xa));
        xa_bug_on(xa_store_index(xa, 12345678, bindings::GFP_KERNEL) != 0);
        xa_bug_on(xa_insert(xa, 12345678, xa as usize, bindings::GFP_KERNEL) != -ebusy);
        xa_bug_on(xa_cmpxchg(xa, 12345678, six, five, bindings::GFP_KERNEL) != lots);
        xa_bug_on(xa_cmpxchg(xa, 12345678, lots, five, bindings::GFP_KERNEL) != lots);
        xa_bug_on(xa_cmpxchg(xa, 12345678, five, lots, bindings::GFP_KERNEL) != five);
        xa_bug_on(xa_cmpxchg(xa, 5, five, 0, bindings::GFP_KERNEL) != 0);
        xa_bug_on(xa_cmpxchg(xa, 5, 0, five, bindings::GFP_KERNEL) != 0);
        xa_bug_on(xa_insert(xa, 5, five, bindings::GFP_KERNEL) != -ebusy);
        xa_bug_on(xa_cmpxchg(xa, 5, five, 0, bindings::GFP_KERNEL) != five);
        xa_bug_on(xa_insert(xa, 5, five, bindings::GFP_KERNEL) == -ebusy);
        xa_erase_index(xa, 12345678);
        xa_erase_index(xa, 5);
        xa_bug_on(!xa_empty(xa));
    }
}

unsafe fn check_cmpxchg_order(xa: *mut bindings::xarray) {
    // CONFIG_XARRAY_MULTI-gated upstream; compiled in here.
    unsafe {
        let five = xa_mk_value(5);
        let order = 3u32;

        xa_bug_on(xa_store_order(xa, 0, order as usize, five, bindings::GFP_KERNEL) != 0);

        // order saved on the entry
        xa_bug_on(bindings::xa_get_order(xa, xa_to_value(five) as c_ulong) as u32 != order);

        // all tied indexes share entry and order
        for i in 0..(1usize << order) {
            xa_bug_on(bindings::xa_load(xa, i as c_ulong) as usize != five);
            xa_bug_on(bindings::xa_get_order(xa, i as c_ulong) as u32 != order);
        }

        // nothing at '1 << order' yet
        xa_bug_on(bindings::xa_load(xa, (1usize << order) as c_ulong) as usize != 0);

        // node info and order kept at '1 << order'
        xa_bug_on(xa_store_order(xa, 1usize << order, order as usize, five, bindings::GFP_KERNEL) != 0);
        for i in (1usize << order)..((1usize << order) + (1usize << order) - 1) {
            xa_bug_on(bindings::xa_load(xa, i as c_ulong) as usize != five);
            xa_bug_on(bindings::xa_get_order(xa, i as c_ulong) as u32 != order);
        }

        // conditional replace with NULL at 0
        xa_bug_on(xa_cmpxchg(xa, 0, five, 0, bindings::GFP_KERNEL) != five);

        // order lost at old entries
        xa_bug_on(bindings::xa_get_order(xa, xa_to_value(five) as c_ulong) != 0);

        for i in 0..(1usize << order) {
            xa_bug_on(bindings::xa_load(xa, i as c_ulong) as usize != 0);
            xa_bug_on(bindings::xa_get_order(xa, i as c_ulong) != 0);
        }

        // node and order kept at '1 << order'
        for i in (1usize << order)..((1usize << order) + (1usize << order) - 1) {
            xa_bug_on(bindings::xa_load(xa, i as c_ulong) as usize != five);
            xa_bug_on(bindings::xa_get_order(xa, i as c_ulong) as u32 != order);
        }

        xa_store_order(xa, 0, 63, 0, bindings::GFP_KERNEL); // BITS_PER_LONG - 1
        xa_bug_on(!xa_empty(xa));
    }
}

#[inline]
fn xa_limit(min: u32, max: u32) -> bindings::xa_limit {
    bindings::xa_limit { min, max }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_reserve(xa: *mut bindings::xarray) {
    unsafe {
        let ebusy = bindings::EBUSY as c_int;

        // array with reserved entry is not empty
        xa_bug_on(!xa_empty(xa));
        xa_bug_on(xa_reserve(xa, 12345678, bindings::GFP_KERNEL) != 0);
        xa_bug_on(xa_empty(xa));
        xa_bug_on(bindings::xa_load(xa, 12345678) as usize != 0);
        xa_release(xa, 12345678);
        xa_bug_on(!xa_empty(xa));

        // releasing a used entry does nothing
        xa_bug_on(xa_reserve(xa, 12345678, bindings::GFP_KERNEL) != 0);
        xa_bug_on(xa_store_index(xa, 12345678, bindings::GFP_NOWAIT) != 0);
        xa_release(xa, 12345678);
        xa_erase_index(xa, 12345678);
        xa_bug_on(!xa_empty(xa));

        // cmpxchg sees reserved entry as ZERO
        xa_bug_on(xa_reserve(xa, 12345678, bindings::GFP_KERNEL) != 0);
        xa_bug_on(xa_cmpxchg(xa, 12345678, XA_ZERO_ENTRY, xa_mk_value(12345678), bindings::GFP_NOWAIT) != 0);
        xa_release(xa, 12345678);
        xa_erase_index(xa, 12345678);
        xa_bug_on(!xa_empty(xa));

        // xa_insert treats it as busy
        xa_bug_on(xa_reserve(xa, 12345678, bindings::GFP_KERNEL) != 0);
        xa_bug_on(xa_insert(xa, 12345678, xa_mk_value(12345678), 0) != -ebusy);
        xa_bug_on(xa_empty(xa));
        xa_bug_on(bindings::xa_erase(xa, 12345678) as usize != 0);
        xa_bug_on(!xa_empty(xa));

        // iterate through a reserved entry
        xa_store_index(xa, 5, bindings::GFP_KERNEL);
        xa_bug_on(xa_reserve(xa, 6, bindings::GFP_KERNEL) != 0);
        xa_store_index(xa, 7, bindings::GFP_KERNEL);

        // xa_for_each(xa, index, entry) expansion:
        //   index=0 entry=xa_find(xa,&index,ULONG_MAX,0); entry;
        //   index++, entry=xa_find_after(...)
        let mut count = 0i32;
        let mut index: c_ulong = 0;
        let mut entry = bindings::xa_find(xa, &mut index, c_ulong::MAX, XA_PRESENT) as usize;
        while entry != 0 {
            xa_bug_on(index as usize != 5 && index as usize != 7);
            count += 1;
            entry = bindings::xa_find_after(xa, &mut index, c_ulong::MAX, XA_PRESENT) as usize;
        }
        xa_bug_on(count != 2);

        // freed reserved entry is allocatable (ALLOC-flagged arrays only)
        if (*xa).xa_flags & xa_flags_alloc() as bindings::gfp_t != 0 {
            let mut id: u32 = 0;

            xa_bug_on(xa_alloc(xa, &mut id, xa_mk_value(8), xa_limit(5, 10), bindings::GFP_KERNEL) != 0);
            xa_bug_on(id != 8);

            xa_release(xa, 6);
            xa_bug_on(xa_alloc(xa, &mut id, xa_mk_value(6), xa_limit(5, 10), bindings::GFP_KERNEL) != 0);
            xa_bug_on(id != 6);
        }

        bindings::xa_destroy(xa);
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_xas_erase(xa: *mut bindings::xarray) {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init(&mut xas, xa, 0);

        for i in 0..200usize {
            let mut j = i;
            while j < 2 * i + 17 {
                xas_set(&mut xas, j);
                loop {
                    xas_lock(&mut xas);
                    bindings::xas_store(&mut xas, xa_mk_index(j) as *mut c_void);
                    xas_unlock(&mut xas);
                    if !bindings::xas_nomem(&mut xas, bindings::GFP_KERNEL) {
                        break;
                    }
                }
                j += 1;
            }

            xas_set(&mut xas, usize::MAX);
            loop {
                xas_lock(&mut xas);
                bindings::xas_store(&mut xas, xa_mk_value(0) as *mut c_void);
                xas_unlock(&mut xas);
                if !bindings::xas_nomem(&mut xas, bindings::GFP_KERNEL) {
                    break;
                }
            }

            xas_lock(&mut xas);
            bindings::xas_store(&mut xas, core::ptr::null_mut());

            xas_set(&mut xas, 0);
            let mut j = i;
            let mut entry = bindings::xas_find(&mut xas, c_ulong::MAX) as usize;
            while entry != 0 {
                xa_bug_on(entry != xa_mk_index(j));
                bindings::xas_store(&mut xas, core::ptr::null_mut());
                j += 1;
                entry = xas_next_entry(&mut xas, c_ulong::MAX as usize);
            }
            xas_unlock(&mut xas);
            xa_bug_on(!xa_empty(xa));
        }
    }
}

// ---------------------------------------------------------------------------
// Multi-order store sections — CONFIG_XARRAY_MULTI compiled in.
// ---------------------------------------------------------------------------

unsafe fn check_multi_store_1(xa: *mut bindings::xarray, index: usize, order: u32) {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init(&mut xas, xa, index);
        let min = index & !((1usize << order) - 1);
        let max = min + (1usize << order);

        xa_store_order(xa, index, order as usize, xa_mk_index(index), bindings::GFP_KERNEL);
        xa_bug_on(bindings::xa_load(xa, min as c_ulong) as usize != xa_mk_index(index));
        xa_bug_on(bindings::xa_load(xa, (max - 1) as c_ulong) as usize != xa_mk_index(index));
        xa_bug_on(bindings::xa_load(xa, max as c_ulong) as usize != 0);
        xa_bug_on(bindings::xa_load(xa, (min.wrapping_sub(1)) as c_ulong) as usize != 0);

        xas_lock(&mut xas);
        xa_bug_on(bindings::xas_store(&mut xas, xa_mk_index(min) as *mut c_void) as usize != xa_mk_index(index));
        xas_unlock(&mut xas);
        xa_bug_on(bindings::xa_load(xa, min as c_ulong) as usize != xa_mk_index(min));
        xa_bug_on(bindings::xa_load(xa, (max - 1) as c_ulong) as usize != xa_mk_index(min));
        xa_bug_on(bindings::xa_load(xa, max as c_ulong) as usize != 0);
        xa_bug_on(bindings::xa_load(xa, (min.wrapping_sub(1)) as c_ulong) as usize != 0);

        xa_erase_index(xa, min);
        xa_bug_on(!xa_empty(xa));
    }
}

unsafe fn check_multi_store_2(xa: *mut bindings::xarray, index: usize, order: u32) {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init(&mut xas, xa, index);
        xa_store_order(xa, index, order as usize, xa_mk_value(0), bindings::GFP_KERNEL);

        xas_lock(&mut xas);
        xa_bug_on(bindings::xas_store(&mut xas, xa_mk_value(1) as *mut c_void) as usize != xa_mk_value(0));
        xa_bug_on(xas.xa_index as usize != index);
        xa_bug_on(bindings::xas_store(&mut xas, core::ptr::null_mut()) as usize != xa_mk_value(1));
        xas_unlock(&mut xas);
        xa_bug_on(!xa_empty(xa));
    }
}

unsafe fn check_multi_store_3(xa: *mut bindings::xarray, index: usize, order: u32) {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init(&mut xas, xa, 0);
        let mut n = 0i32;

        xa_store_order(xa, index, order as usize, xa_mk_index(index), bindings::GFP_KERNEL);

        xas_lock(&mut xas);
        let mut entry = bindings::xas_find(&mut xas, c_ulong::MAX) as usize;
        while entry != 0 {
            xa_bug_on(entry != xa_mk_index(index));
            n += 1;
            entry = xas_next_entry(&mut xas, c_ulong::MAX as usize);
        }
        xa_bug_on(n != 1);
        xas_set(&mut xas, index + 1);
        let mut entry = bindings::xas_find(&mut xas, c_ulong::MAX) as usize;
        while entry != 0 {
            xa_bug_on(entry != xa_mk_index(index));
            n += 1;
            entry = xas_next_entry(&mut xas, c_ulong::MAX as usize);
        }
        xa_bug_on(n != 2);
        xas_unlock(&mut xas);

        bindings::xa_destroy(xa);
    }
}

unsafe fn check_multi_store(xa: *mut bindings::xarray) {
    unsafe {
        let max_order = 60usize; // sizeof(long) == 8

        // loading from any position returns the same value
        xa_store_order(xa, 0, 1, xa_mk_value(0), bindings::GFP_KERNEL);
        xa_bug_on(bindings::xa_load(xa, 0) as usize != xa_mk_value(0));
        xa_bug_on(bindings::xa_load(xa, 1) as usize != xa_mk_value(0));
        xa_bug_on(bindings::xa_load(xa, 2) as usize != 0);
        rcu_lock();
        xa_bug_on((*(xa_to_node(xa_head(xa)) as *const bindings::xa_node)).count != 2);
        xa_bug_on((*(xa_to_node(xa_head(xa)) as *const bindings::xa_node)).nr_values != 2);
        rcu_unlock();

        // storing adjacent does not alter the value
        bindings::xa_store(xa, 3, xa as *mut c_void, bindings::GFP_KERNEL);
        xa_bug_on(bindings::xa_load(xa, 0) as usize != xa_mk_value(0));
        xa_bug_on(bindings::xa_load(xa, 1) as usize != xa_mk_value(0));
        xa_bug_on(bindings::xa_load(xa, 2) as usize != 0);
        rcu_lock();
        xa_bug_on((*(xa_to_node(xa_head(xa)) as *const bindings::xa_node)).count != 3);
        xa_bug_on((*(xa_to_node(xa_head(xa)) as *const bindings::xa_node)).nr_values != 2);
        rcu_unlock();

        // overwriting multiple indexes works
        xa_store_order(xa, 0, 2, xa_mk_value(1), bindings::GFP_KERNEL);
        xa_bug_on(bindings::xa_load(xa, 0) as usize != xa_mk_value(1));
        xa_bug_on(bindings::xa_load(xa, 1) as usize != xa_mk_value(1));
        xa_bug_on(bindings::xa_load(xa, 2) as usize != xa_mk_value(1));
        xa_bug_on(bindings::xa_load(xa, 3) as usize != xa_mk_value(1));
        xa_bug_on(bindings::xa_load(xa, 4) as usize != 0);
        rcu_lock();
        xa_bug_on((*(xa_to_node(xa_head(xa)) as *const bindings::xa_node)).count != 4);
        xa_bug_on((*(xa_to_node(xa_head(xa)) as *const bindings::xa_node)).nr_values != 4);
        rcu_unlock();

        // erase multiple values with a single store
        xa_store_order(xa, 0, 63, 0, bindings::GFP_KERNEL); // BITS_PER_LONG - 1
        xa_bug_on(!xa_empty(xa));

        // even when first slot empty but others not
        xa_store_index(xa, 1, bindings::GFP_KERNEL);
        xa_store_index(xa, 2, bindings::GFP_KERNEL);
        xa_store_order(xa, 0, 2, 0, bindings::GFP_KERNEL);
        xa_bug_on(!xa_empty(xa));

        for i in 0..max_order {
            for j in 0..max_order {
                xa_store_order(xa, 0, i, xa_mk_index(i), bindings::GFP_KERNEL);
                xa_store_order(xa, 0, j, xa_mk_index(j), bindings::GFP_KERNEL);

                for k in 0..max_order {
                    let entry = bindings::xa_load(xa, ((1usize << k) - 1) as c_ulong) as usize;
                    if i < k && j < k {
                        xa_bug_on(entry != 0);
                    } else {
                        xa_bug_on(entry != xa_mk_index(j));
                    }
                }

                bindings::xa_erase(xa, 0);
                xa_bug_on(!xa_empty(xa));
            }
        }

        for i in 0..20u32 {
            check_multi_store_1(xa, 200, i);
            check_multi_store_1(xa, 0, i);
            check_multi_store_1(xa, (1usize << i) + 1, i);
        }
        check_multi_store_2(xa, 4095, 9);

        for i in 1..20u32 {
            check_multi_store_3(xa, 0, i);
            check_multi_store_3(xa, 1usize << i, i);
        }
    }
}

// ---------------------------------------------------------------------------
// IRQ locking + order-set machinery.
// ---------------------------------------------------------------------------

#[inline]
unsafe fn xas_lock_irq(xas: *mut bindings::xa_state) {
    unsafe { bindings::xa_lock_irq(core::ptr::addr_of_mut!((*(*xas).xa).xa_lock)) }
}

#[inline]
unsafe fn xas_unlock_irq(xas: *mut bindings::xa_state) {
    unsafe { bindings::xa_unlock_irq(core::ptr::addr_of_mut!((*(*xas).xa).xa_lock)) }
}

#[inline]
unsafe fn xa_lock_irq_xa(xa: *mut bindings::xarray) {
    unsafe { bindings::xa_lock_irq(core::ptr::addr_of_mut!((*xa).xa_lock)) }
}

#[inline]
unsafe fn xa_unlock_irq_xa(xa: *mut bindings::xarray) {
    unsafe { bindings::xa_unlock_irq(core::ptr::addr_of_mut!((*xa).xa_lock)) }
}

// xas_set_order: exact upstream inline (CONFIG_XARRAY_MULTI compiled in).
#[inline]
unsafe fn xas_set_order(xas: *mut bindings::xa_state, index: usize, order: u32) {
    unsafe {
        (*xas).xa_index = (if order < 64 { (index >> order) << order } else { 0 }) as c_ulong;
        (*xas).xa_shift = (order - order % XA_CHUNK_SHIFT as u32) as u8;
        (*xas).xa_sibs = ((1u32 << (order % XA_CHUNK_SHIFT as u32)) - 1) as u8;
        (*xas).xa_node = XAS_RESTART as *mut bindings::xa_node;
    }
}

// ---------------------------------------------------------------------------
// Advanced multi-store sections — page-cache usage mimics.
// ---------------------------------------------------------------------------

unsafe fn check_xa_multi_store_adv_add(
    xa: *mut bindings::xarray,
    index: usize,
    order: u32,
    p: usize,
) {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init(&mut xas, xa, index);
        let nrpages = 1usize << order;

        // users are responsible for index alignment when adding
        xa_bug_on(index & (nrpages - 1) != 0);

        xas_set_order(&mut xas, index, order);

        loop {
            xas_lock_irq(&mut xas);
            bindings::xas_store(&mut xas, p as *mut c_void);
            xas_unlock_irq(&mut xas);
            // only ENOMEM is acceptable mid-loop
            let enomem = bindings::ENOMEM as c_int;
            xa_bug_on(xas_error(&mut xas) != 0 && xas_error(&mut xas) != -enomem as i64);
            if !bindings::xas_nomem(&mut xas, bindings::GFP_KERNEL) {
                break;
            }
        }

        xa_bug_on(xas_error(&mut xas) != 0);
        xa_bug_on(bindings::xa_load(xa, index as c_ulong) as usize != p);
    }
}

unsafe fn check_xa_multi_store_adv_del_entry(
    xa: *mut bindings::xarray,
    index: usize,
    order: u32,
) {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init(&mut xas, xa, index);

        xas_set_order(&mut xas, index, order);
        bindings::xas_store(&mut xas, core::ptr::null_mut());
        bindings::xas_init_marks(&mut xas);
    }
}

unsafe fn check_xa_multi_store_adv_delete(
    xa: *mut bindings::xarray,
    index: usize,
    order: u32,
) {
    unsafe {
        xa_lock_irq_xa(xa);
        check_xa_multi_store_adv_del_entry(xa, index, order);
        xa_unlock_irq_xa(xa);
    }
}

// mimics page cache filemap_get_entry()
static mut LOOPS: u32 = 0;

unsafe fn test_get_entry(xa: *mut bindings::xarray, index: usize) -> usize {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init(&mut xas, xa, index);

        rcu_lock();
        let mut p;
        loop {
            xas_reset(&mut xas);
            p = bindings::xas_load(&mut xas) as usize;
            if !xas_retry(&mut xas, p) {
                break;
            }
        }
        rcu_unlock();

        // soft-lockup avoidance: schedule every XA_CHECK_SCHED loops
        LOOPS += 1;
        if LOOPS % 4096 == 0 {
            bindings::schedule();
        }

        p
    }
}

static mut SOME_VAL: usize = 0xdeadbeef;
static mut SOME_VAL_2: usize = 0xdeaddead;

const PAGE_SHIFT: usize = 12;

// mimics the page cache usage
unsafe fn check_xa_multi_store_adv(xa: *mut bindings::xarray, pos: usize, order: u32) {
    unsafe {
        let nrpages = 1usize << order;
        let index = pos >> PAGE_SHIFT;
        let base = index & !(nrpages - 1);
        let next_index = (base + nrpages) & !(nrpages - 1);
        let next_next_index = (next_index + nrpages) & !(nrpages - 1);

        let some_val = core::ptr::addr_of_mut!(SOME_VAL) as usize;
        let some_val_2 = core::ptr::addr_of_mut!(SOME_VAL_2) as usize;

        check_xa_multi_store_adv_add(xa, base, order, some_val);

        for i in 0..nrpages {
            xa_bug_on(test_get_entry(xa, base + i) != some_val);
        }

        xa_bug_on(test_get_entry(xa, next_index) != 0);

        // order 0 for the next item
        check_xa_multi_store_adv_add(xa, next_index, 0, some_val_2);
        xa_bug_on(test_get_entry(xa, next_index) != some_val_2);

        // remove the next item
        check_xa_multi_store_adv_delete(xa, next_index, 0);

        // now use order for a new pointer
        check_xa_multi_store_adv_add(xa, next_index, order, some_val_2);

        for i in 0..nrpages {
            xa_bug_on(test_get_entry(xa, next_index + i) != some_val_2);
        }

        check_xa_multi_store_adv_delete(xa, next_index, order);
        check_xa_multi_store_adv_delete(xa, base, order);
        xa_bug_on(!xa_empty(xa));

        // holes: base and next_next empty
        check_xa_multi_store_adv_add(xa, next_index, order, some_val_2);

        for i in 0..nrpages {
            xa_bug_on(test_get_entry(xa, base + i) != 0);
        }
        for i in 0..nrpages {
            xa_bug_on(test_get_entry(xa, next_index + i) != some_val_2);
        }
        for i in 0..nrpages {
            xa_bug_on(test_get_entry(xa, next_next_index + i) != 0);
        }

        check_xa_multi_store_adv_delete(xa, next_index, order);
        xa_bug_on(!xa_empty(xa));

        // holes: base and next empty
        check_xa_multi_store_adv_add(xa, next_next_index, order, some_val_2);

        for i in 0..nrpages {
            xa_bug_on(test_get_entry(xa, base + i) != 0);
        }
        for i in 0..nrpages {
            xa_bug_on(test_get_entry(xa, next_index + i) != 0);
        }
        for i in 0..nrpages {
            xa_bug_on(test_get_entry(xa, next_next_index + i) != some_val_2);
        }

        check_xa_multi_store_adv_delete(xa, next_next_index, order);
        xa_bug_on(!xa_empty(xa));
    }
}

unsafe fn check_multi_store_advanced(xa: *mut bindings::xarray) {
    unsafe {
        let max_order = 20u32; // CONFIG_XARRAY_MULTI enabled
        let end = usize::MAX / 2;

        // upstream note: about 117 million tests below — pos grows
        // quadratically, so few outer iterations each spanning orders 0..20.
        let mut pos = 7usize;
        while pos < end {
            for i in 0..max_order {
                check_xa_multi_store_adv(xa, pos, i);
                check_xa_multi_store_adv(xa, pos + 157, i);
            }
            let next = pos.wrapping_mul(pos).wrapping_add(564);
            if next <= pos {
                break; // overflow guard — upstream relies on unsigned wrap
            }
            pos = next;
        }
    }
}

// ---------------------------------------------------------------------------
// xa_alloc validation sections.
// ---------------------------------------------------------------------------

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_xa_alloc_1(xa: *mut bindings::xarray, base: u32) {
    unsafe {
        let ebusy = bindings::EBUSY as c_int;
        xa_bug_on(!xa_empty(xa));
        // empty array assigns base to first alloc
        xa_alloc_index(xa, base as usize, bindings::GFP_KERNEL);

        xa_erase_index(xa, base as usize);
        xa_bug_on(!xa_empty(xa));

        xa_alloc_index(xa, base as usize, bindings::GFP_KERNEL);

        // alloc/erase a lot should not lose base
        for i in (base + 1)..(2 * 64) {
            xa_alloc_index(xa, i as usize, bindings::GFP_KERNEL);
        }
        for i in base..(2 * 64) {
            xa_erase_index(xa, i as usize);
        }
        xa_alloc_index(xa, base as usize, bindings::GFP_KERNEL);

        bindings::xa_destroy(xa);

        xa_alloc_index(xa, base as usize, bindings::GFP_KERNEL);

        xa_alloc_index(xa, base as usize + 1, bindings::GFP_KERNEL);
        xa_erase_index(xa, base as usize + 1);

        xa_store_index(xa, base as usize + 1, bindings::GFP_KERNEL);
        xa_alloc_index(xa, base as usize + 2, bindings::GFP_KERNEL);

        xa_erase_index(xa, base as usize);
        xa_alloc_index(xa, base as usize, bindings::GFP_KERNEL);

        xa_erase_index(xa, base as usize + 1);
        xa_erase_index(xa, base as usize + 2);

        for i in 1..5000usize {
            xa_alloc_index(xa, base as usize + i, bindings::GFP_KERNEL);
        }

        bindings::xa_destroy(xa);

        // limit-of-allocation behavior
        let mut id: u32 = 0;
        xa_bug_on(xa_alloc(xa, &mut id, xa_mk_index(u32::MAX as usize - 1),
            xa_limit(u32::MAX - 1, u32::MAX), bindings::GFP_KERNEL) != 0);
        xa_bug_on(id != 0xfffffffe);
        xa_bug_on(xa_alloc(xa, &mut id, xa_mk_index(u32::MAX as usize),
            xa_limit(u32::MAX - 1, u32::MAX), bindings::GFP_KERNEL) != 0);
        xa_bug_on(id != 0xffffffff);
        id = 3;
        xa_bug_on(xa_alloc(xa, &mut id, xa_mk_index(0),
            xa_limit(u32::MAX - 1, u32::MAX), bindings::GFP_KERNEL) != -ebusy);
        xa_bug_on(id != 3);
        bindings::xa_destroy(xa);

        xa_bug_on(xa_alloc(xa, &mut id, xa_mk_index(10), xa_limit(10, 5),
            bindings::GFP_KERNEL) != -ebusy);
        xa_bug_on(xa_store_index(xa, 3, bindings::GFP_KERNEL) != 0);
        xa_bug_on(xa_alloc(xa, &mut id, xa_mk_index(10), xa_limit(10, 5),
            bindings::GFP_KERNEL) != -ebusy);
        xa_erase_index(xa, 3);
        xa_bug_on(!xa_empty(xa));
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_xa_alloc_2(xa: *mut bindings::xarray, base: u32) {
    unsafe {
        xa_bug_on(!xa_empty(xa));
        let mut id: u32 = 0;
        xa_bug_on(xa_alloc(xa, &mut id, 0, xa_limit_32b(), bindings::GFP_KERNEL) != 0);
        xa_bug_on(id != base);
        xa_bug_on(xa_empty(xa));
        xa_bug_on(bindings::xa_erase(xa, id as c_ulong) as usize != 0);
        xa_bug_on(!xa_empty(xa));

        xa_bug_on(!xa_empty(xa));
        xa_bug_on(xa_alloc(xa, &mut id, 0, xa_limit_32b(), bindings::GFP_KERNEL) != 0);
        xa_bug_on(id != base);
        xa_bug_on(xa_empty(xa));
        bindings::xa_destroy(xa);
        xa_bug_on(!xa_empty(xa));

        for i in base..(base + 10) {
            xa_bug_on(xa_alloc(xa, &mut id, 0, xa_limit_32b(), bindings::GFP_KERNEL) != 0);
            xa_bug_on(id != i);
        }

        xa_bug_on(bindings::xa_store(xa, 3, xa_mk_index(3) as *mut c_void, bindings::GFP_KERNEL) as usize != 0);
        xa_bug_on(bindings::xa_store(xa, 4, xa_mk_index(4) as *mut c_void, bindings::GFP_KERNEL) as usize != 0);
        xa_bug_on(bindings::xa_store(xa, 4, core::ptr::null_mut(), bindings::GFP_KERNEL) as usize != xa_mk_index(4));
        xa_bug_on(bindings::xa_erase(xa, 5) as usize != 0);
        xa_bug_on(xa_alloc(xa, &mut id, 0, xa_limit_32b(), bindings::GFP_KERNEL) != 0);
        xa_bug_on(id != 5);

        // xa_for_each erase-all expansion
        let mut index: c_ulong = 0;
        let mut entry = bindings::xa_find(xa, &mut index, c_ulong::MAX, XA_PRESENT) as usize;
        while entry != 0 {
            xa_erase_index(xa, index as usize);
            entry = bindings::xa_find_after(xa, &mut index, c_ulong::MAX, XA_PRESENT) as usize;
        }

        for i in base..(base + 9) {
            xa_bug_on(bindings::xa_erase(xa, i as c_ulong) as usize != 0);
            xa_bug_on(xa_empty(xa));
        }
        xa_bug_on(bindings::xa_erase(xa, 8) as usize != 0);
        xa_bug_on(xa_empty(xa));
        xa_bug_on(bindings::xa_erase(xa, (base + 9) as c_ulong) as usize != 0);
        xa_bug_on(!xa_empty(xa));

        bindings::xa_destroy(xa);
    }
}

// xa_alloc_cyclic: exact upstream lock-wrapped composition.
#[inline]
unsafe fn xa_alloc_cyclic(
    xa: *mut bindings::xarray,
    id: *mut u32,
    entry: usize,
    limit: bindings::xa_limit,
    next: *mut u32,
    gfp: bindings::gfp_t,
) -> c_int {
    unsafe {
        xa_lock(xa);
        let err = bindings::__xa_alloc_cyclic(xa, id, entry as *mut c_void, limit, next, gfp);
        xa_unlock(xa);
        // upstream clamps positive wrap-around returns to 0
        if err < 0 { err } else { 0 }
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_xa_alloc_3(xa: *mut bindings::xarray, base: u32) {
    unsafe {
        let limit = xa_limit(1, 0x3fff);
        let mut next: u32 = 0;
        let mut id: u32 = 0;

        xa_bug_on(xa_alloc_cyclic(xa, &mut id, xa_mk_index(1), limit, &mut next, bindings::GFP_KERNEL) != 0);
        xa_bug_on(id != 1);

        next = 0x3ffd;
        xa_bug_on(xa_alloc_cyclic(xa, &mut id, xa_mk_index(0x3ffd), limit, &mut next, bindings::GFP_KERNEL) != 0);
        xa_bug_on(id != 0x3ffd);
        xa_erase_index(xa, 0x3ffd);
        xa_erase_index(xa, 1);
        xa_bug_on(!xa_empty(xa));

        for i in 0x3ffe..0x4003u32 {
            let entry = if i < 0x4000 { xa_mk_index(i as usize) } else { xa_mk_index((i - 0x3fff) as usize) };
            xa_bug_on(xa_alloc_cyclic(xa, &mut id, entry, limit, &mut next, bindings::GFP_KERNEL) != 0);
            xa_bug_on(xa_mk_index(id as usize) != entry);
        }

        // wrap-around handling
        if base != 0 {
            xa_erase_index(xa, base as usize);
        }
        xa_erase_index(xa, base as usize + 1);
        next = u32::MAX;
        xa_bug_on(xa_alloc_cyclic(xa, &mut id, xa_mk_index(u32::MAX as usize),
            xa_limit_32b(), &mut next, bindings::GFP_KERNEL) != 0);
        xa_bug_on(id != u32::MAX);
        xa_bug_on(xa_alloc_cyclic(xa, &mut id, xa_mk_index(base as usize),
            xa_limit_32b(), &mut next, bindings::GFP_KERNEL) != 0);
        xa_bug_on(id != base);
        xa_bug_on(xa_alloc_cyclic(xa, &mut id, xa_mk_index(base as usize + 1),
            xa_limit_32b(), &mut next, bindings::GFP_KERNEL) != 0);
        xa_bug_on(id != base + 1);

        // xa_for_each erase-all
        let mut index: c_ulong = 0;
        let mut entry = bindings::xa_find(xa, &mut index, c_ulong::MAX, XA_PRESENT) as usize;
        while entry != 0 {
            xa_erase_index(xa, index as usize);
            entry = bindings::xa_find_after(xa, &mut index, c_ulong::MAX, XA_PRESENT) as usize;
        }
        xa_bug_on(!xa_empty(xa));

        // wrap-around return of __xa_alloc_cyclic()
        next = u32::MAX;
        xa_bug_on(xa_alloc_cyclic(xa, &mut id, xa_mk_index(u32::MAX as usize),
            xa_limit_32b(), &mut next, bindings::GFP_KERNEL) != 0);
        xa_lock(xa);
        let ret = bindings::__xa_alloc_cyclic(xa, &mut id, xa_mk_index(base as usize) as *mut c_void,
            xa_limit_32b(), &mut next, bindings::GFP_KERNEL);
        xa_unlock(xa);
        xa_bug_on(ret != 1);
        let mut index: c_ulong = 0;
        let mut entry = bindings::xa_find(xa, &mut index, c_ulong::MAX, XA_PRESENT) as usize;
        while entry != 0 {
            xa_erase_index(xa, index as usize);
            entry = bindings::xa_find_after(xa, &mut index, c_ulong::MAX, XA_PRESENT) as usize;
        }
        xa_bug_on(!xa_empty(xa));
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_xa_alloc() {
    unsafe {
        check_xa_alloc_1(xa0_ptr(), 0);
        check_xa_alloc_1(xa1_ptr(), 1);
        check_xa_alloc_2(xa0_ptr(), 0);
        check_xa_alloc_2(xa1_ptr(), 1);
        check_xa_alloc_3(xa0_ptr(), 0);
        check_xa_alloc_3(xa1_ptr(), 1);
    }
}

// ---------------------------------------------------------------------------
// store_iter / conflict-iteration sections.
// ---------------------------------------------------------------------------

unsafe fn __check_store_iter(xa: *mut bindings::xarray, start: usize, order: u32, present: u32) {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init_order(&mut xas, xa, start, order as usize);
        let mut count = 0u32;

        // retry loop for nomem
        loop {
            xas_lock(&mut xas);
            // xas_for_each_conflict expansion:
            //   for (entry = xas_find_conflict(xas); entry; entry = xas_find_conflict(xas))
            let mut entry = bindings::xas_find_conflict(&mut xas) as usize;
            while entry != 0 {
                xa_bug_on(!xa_is_value(entry));
                xa_bug_on(entry < xa_mk_index(start));
                xa_bug_on(entry > xa_mk_index(start + (1usize << order) - 1));
                count += 1;
                entry = bindings::xas_find_conflict(&mut xas) as usize;
            }
            bindings::xas_store(&mut xas, xa_mk_index(start) as *mut c_void);
            xas_unlock(&mut xas);
            if bindings::xas_nomem(&mut xas, bindings::GFP_KERNEL) {
                count = 0;
                continue;
            }
            break;
        }
        xa_bug_on(xas_error(&mut xas) != 0);
        xa_bug_on(count != present);
        xa_bug_on(bindings::xa_load(xa, start as c_ulong) as usize != xa_mk_index(start));
        xa_bug_on(bindings::xa_load(xa, (start + (1usize << order) - 1) as c_ulong) as usize != xa_mk_index(start));
        xa_erase_index(xa, start);
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_store_iter(xa: *mut bindings::xarray) {
    unsafe {
        let max_order = 20u32; // CONFIG_XARRAY_MULTI enabled

        for i in 0..max_order {
            let min = 1u32 << i;
            let max = (2u32 << i) - 1;
            __check_store_iter(xa, 0, i, 0);
            xa_bug_on(!xa_empty(xa));
            __check_store_iter(xa, min as usize, i, 0);
            xa_bug_on(!xa_empty(xa));

            xa_store_index(xa, min as usize, bindings::GFP_KERNEL);
            __check_store_iter(xa, min as usize, i, 1);
            xa_bug_on(!xa_empty(xa));
            xa_store_index(xa, max as usize, bindings::GFP_KERNEL);
            __check_store_iter(xa, min as usize, i, 1);
            xa_bug_on(!xa_empty(xa));

            for j in 0..min {
                xa_store_index(xa, j as usize, bindings::GFP_KERNEL);
            }
            __check_store_iter(xa, 0, i, min);
            xa_bug_on(!xa_empty(xa));
            for j in 0..min {
                xa_store_index(xa, (min + j) as usize, bindings::GFP_KERNEL);
            }
            __check_store_iter(xa, min as usize, i, min);
            xa_bug_on(!xa_empty(xa));
        }
        // CONFIG_XARRAY_MULTI section compiled in:
        xa_store_index(xa, 63, bindings::GFP_KERNEL);
        xa_store_index(xa, 65, bindings::GFP_KERNEL);
        __check_store_iter(xa, 64, 2, 1);
        xa_erase_index(xa, 63);
        xa_bug_on(!xa_empty(xa));
    }
}

// ---------------------------------------------------------------------------
// find validation sections.
// ---------------------------------------------------------------------------

unsafe fn check_multi_find_1(xa: *mut bindings::xarray, order: u32) {
    unsafe {
        let multi = 3usize << order;
        let next = 4usize << order;

        xa_store_order(xa, multi, order as usize, xa_mk_value(multi), bindings::GFP_KERNEL);
        xa_bug_on(xa_store_index(xa, next, bindings::GFP_KERNEL) != 0);
        xa_bug_on(xa_store_index(xa, next + 1, bindings::GFP_KERNEL) != 0);

        let mut index: c_ulong = 0;
        xa_bug_on(bindings::xa_find(xa, &mut index, c_ulong::MAX, XA_PRESENT) as usize != xa_mk_value(multi));
        xa_bug_on(index as usize != multi);
        index = (multi + 1) as c_ulong;
        xa_bug_on(bindings::xa_find(xa, &mut index, c_ulong::MAX, XA_PRESENT) as usize != xa_mk_value(multi));
        xa_bug_on((index as usize) < multi || (index as usize) >= next);
        xa_bug_on(bindings::xa_find_after(xa, &mut index, c_ulong::MAX, XA_PRESENT) as usize != xa_mk_value(next));
        xa_bug_on(index as usize != next);
        xa_bug_on(bindings::xa_find_after(xa, &mut index, next as c_ulong, XA_PRESENT) as usize != 0);
        xa_bug_on(index as usize != next);

        xa_erase_index(xa, multi);
        xa_erase_index(xa, next);
        xa_erase_index(xa, next + 1);
        xa_bug_on(!xa_empty(xa));
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_multi_find_2(xa: *mut bindings::xarray) {
    unsafe {
        let max_order = 10u32; // CONFIG_XARRAY_MULTI enabled

        for i in 0..max_order {
            let index = 1usize << i;
            for j in 0..index {
                let mut xas: bindings::xa_state = core::mem::zeroed();
                xa_state_init(&mut xas, xa, j + index);
                xa_store_index(xa, index - 1, bindings::GFP_KERNEL);
                xa_store_order(xa, index, i as usize, xa_mk_index(index), bindings::GFP_KERNEL);
                rcu_lock();
                let mut entry = bindings::xas_find(&mut xas, c_ulong::MAX) as usize;
                while entry != 0 {
                    xa_erase_index(xa, index);
                    entry = xas_next_entry(&mut xas, c_ulong::MAX as usize);
                }
                rcu_unlock();
                xa_erase_index(xa, index - 1);
                xa_bug_on(!xa_empty(xa));
            }
        }
    }
}

// order_limit: upstream file-scope — BITS_PER_LONG when XARRAY_MULTI
const ORDER_LIMIT: u32 = 64;

unsafe fn check_multi_find_3(xa: *mut bindings::xarray) {
    unsafe {
        for order in 5..ORDER_LIMIT {
            let mut index: c_ulong = 1usize << (order - 5);

            xa_bug_on(!xa_empty(xa));
            xa_store_order(xa, 0, (order - 4) as usize, xa_mk_index(0), bindings::GFP_KERNEL);
            xa_bug_on(bindings::xa_find_after(xa, &mut index, c_ulong::MAX, XA_PRESENT) as usize != 0);
            xa_erase_index(xa, 0);
        }
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_find_1(xa: *mut bindings::xarray) {
    unsafe {
        xa_bug_on(!xa_empty(xa));

        // all pairs 0..100 starting at every index 0..100
        for i in 0..100usize {
            xa_bug_on(xa_store_index(xa, i, bindings::GFP_KERNEL) != 0);
            bindings::xa_set_mark(xa, i as c_ulong, XA_MARK_0);
            for j in 0..i {
                xa_bug_on(xa_store_index(xa, j, bindings::GFP_KERNEL) != 0);
                bindings::xa_set_mark(xa, j as c_ulong, XA_MARK_0);
                for k in 0..100usize {
                    let mut index: c_ulong = k as c_ulong;
                    let entry = bindings::xa_find(xa, &mut index, c_ulong::MAX, XA_PRESENT) as usize;
                    if k <= j {
                        xa_bug_on(index as usize != j);
                    } else if k <= i {
                        xa_bug_on(index as usize != i);
                    } else {
                        xa_bug_on(entry != 0);
                    }

                    let mut index: c_ulong = k as c_ulong;
                    let entry = bindings::xa_find(xa, &mut index, c_ulong::MAX, XA_MARK_0) as usize;
                    if k <= j {
                        xa_bug_on(index as usize != j);
                    } else if k <= i {
                        xa_bug_on(index as usize != i);
                    } else {
                        xa_bug_on(entry != 0);
                    }
                }
                xa_erase_index(xa, j);
                xa_bug_on(bindings::xa_get_mark(xa, j as c_ulong, XA_MARK_0));
                xa_bug_on(!bindings::xa_get_mark(xa, i as c_ulong, XA_MARK_0));
            }
            xa_erase_index(xa, i);
            xa_bug_on(bindings::xa_get_mark(xa, i as c_ulong, XA_MARK_0));
        }
        xa_bug_on(!xa_empty(xa));
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_find_2(xa: *mut bindings::xarray) {
    unsafe {
        // first pass on empty array — body must never execute
        let mut index: c_ulong = 0;
        let mut entry = bindings::xa_find(xa, &mut index, c_ulong::MAX, XA_PRESENT) as usize;
        while entry != 0 {
            xa_bug_on(true);
            entry = bindings::xa_find_after(xa, &mut index, c_ulong::MAX, XA_PRESENT) as usize;
        }

        for i in 0..1024usize {
            xa_store_index(xa, index as usize, bindings::GFP_KERNEL);
            let mut j: c_ulong = 0;
            let mut entry = bindings::xa_find(xa, &mut index, c_ulong::MAX, XA_PRESENT) as usize;
            while entry != 0 {
                xa_bug_on(xa_mk_index(index as usize) != entry);
                xa_bug_on(index != j);
                j += 1;
                entry = bindings::xa_find_after(xa, &mut index, c_ulong::MAX, XA_PRESENT) as usize;
            }
            let _ = i;
        }

        bindings::xa_destroy(xa);
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_find_3(xa: *mut bindings::xarray) {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init(&mut xas, xa, 0);

        for i in 0..100usize {
            for j in 0..100usize {
                rcu_lock();
                for k in 0..100usize {
                    xas_set(&mut xas, j);
                    // xas_for_each_marked with empty body
                    let mut entry = bindings::xas_find_marked(&mut xas, k as c_ulong, XA_MARK_0) as usize;
                    while entry != 0 {
                        entry = xas_next_marked(&mut xas, k, XA_MARK_0);
                    }
                    if j > k {
                        xa_bug_on(xas.xa_node as usize != XAS_RESTART);
                    }
                }
                rcu_unlock();
            }
            xa_store_index(xa, i, bindings::GFP_KERNEL);
            bindings::xa_set_mark(xa, i as c_ulong, XA_MARK_0);
        }
        bindings::xa_destroy(xa);
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_find_4(xa: *mut bindings::xarray) {
    unsafe {
        let mut index: c_ulong = 0;

        xa_store_index(xa, usize::MAX, bindings::GFP_KERNEL);

        let entry = bindings::xa_find_after(xa, &mut index, c_ulong::MAX, XA_PRESENT) as usize;
        xa_bug_on(entry != xa_mk_index(usize::MAX));

        let entry = bindings::xa_find_after(xa, &mut index, c_ulong::MAX, XA_PRESENT) as usize;
        xa_bug_on(entry != 0);

        xa_erase_index(xa, usize::MAX);
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_find(xa: *mut bindings::xarray) {
    unsafe {
        check_find_1(xa);
        check_find_2(xa);
        check_find_3(xa);
        check_find_4(xa);

        for i in 2..10u32 {
            check_multi_find_1(xa, i);
        }
        check_multi_find_2(xa);
        check_multi_find_3(xa);
    }
}

// see find_swap_entry() in mm/shmem.c — returns index or -1 (usize::MAX wrap)
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn xa_find_entry(xa: *mut bindings::xarray, item: usize) -> usize {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init(&mut xas, xa, 0);
        let mut checked = 0u32;

        rcu_lock();
        let mut result_entry = 0usize;
        let mut entry = bindings::xas_find(&mut xas, c_ulong::MAX) as usize;
        while entry != 0 {
            if xas_retry(&mut xas, entry) {
                entry = xas_next_entry(&mut xas, c_ulong::MAX as usize);
                continue;
            }
            if entry == item {
                result_entry = entry;
                break;
            }
            checked += 1;
            if checked % 4 != 0 {
                entry = xas_next_entry(&mut xas, c_ulong::MAX as usize);
                continue;
            }
            bindings::xas_pause(&mut xas);
            entry = xas_next_entry(&mut xas, c_ulong::MAX as usize);
        }
        rcu_unlock();

        if result_entry != 0 { xas.xa_index as usize } else { usize::MAX }
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_find_entry(xa: *mut bindings::xarray) {
    unsafe {
        // CONFIG_XARRAY_MULTI section compiled in:
        for order in 0..20u32 {
            let mut offset = 0usize;
            while offset < (1usize << (order + 3)) {
                let mut index = 0usize;
                while index < (1usize << (order + 5)) {
                    xa_store_order(xa, index, order as usize, xa_mk_index(index), bindings::GFP_KERNEL);
                    xa_bug_on(bindings::xa_load(xa, index as c_ulong) as usize != xa_mk_index(index));
                    xa_bug_on(xa_find_entry(xa, xa_mk_index(index)) != index);
                    index += 1usize << order;
                }
                xa_bug_on(xa_find_entry(xa, xa as usize) != usize::MAX);
                bindings::xa_destroy(xa);
                offset += 1usize << order;
            }
        }

        xa_bug_on(xa_find_entry(xa, xa as usize) != usize::MAX);
        xa_store_index(xa, usize::MAX, bindings::GFP_KERNEL);
        xa_bug_on(xa_find_entry(xa, xa as usize) != usize::MAX);
        xa_bug_on(xa_find_entry(xa, xa_mk_index(usize::MAX)) != usize::MAX);
        xa_erase_index(xa, usize::MAX);
        xa_bug_on(!xa_empty(xa));
    }
}

// xas_prev: exact upstream inline — mirror of xas_next over __xas_prev.
#[inline]
unsafe fn xas_prev1(xas: *mut bindings::xa_state) -> usize {
    unsafe {
        let node = (*xas).xa_node;
        if xas_not_node(node) || (*node).shift != 0 || (*xas).xa_offset == 0 {
            return bindings::__xas_prev(xas) as usize;
        }
        (*xas).xa_index -= 1;
        (*xas).xa_offset -= 1;
        xa_entry((*xas).xa, node, (*xas).xa_offset as u32)
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_pause(xa: *mut bindings::xarray) {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init(&mut xas, xa, 0);
        let mut index = 1usize;
        let mut count = 0u32;

        for order in 0..ORDER_LIMIT {
            xa_bug_on(xa_store_order(xa, index, order as usize, xa_mk_index(index), bindings::GFP_KERNEL) != 0);
            index = index.wrapping_add(1usize << order);
        }

        rcu_lock();
        let mut entry = bindings::xas_find(&mut xas, c_ulong::MAX) as usize;
        while entry != 0 {
            xa_bug_on(entry != xa_mk_index(1usize << count));
            count += 1;
            entry = xas_next_entry(&mut xas, c_ulong::MAX as usize);
        }
        rcu_unlock();
        xa_bug_on(count != ORDER_LIMIT);

        count = 0;
        xas_set(&mut xas, 0);
        rcu_lock();
        let mut entry = bindings::xas_find(&mut xas, c_ulong::MAX) as usize;
        while entry != 0 {
            xa_bug_on(entry != xa_mk_index(1usize << count));
            count += 1;
            bindings::xas_pause(&mut xas);
            entry = xas_next_entry(&mut xas, c_ulong::MAX as usize);
        }
        rcu_unlock();
        xa_bug_on(count != ORDER_LIMIT);

        bindings::xa_destroy(xa);

        index = 0;
        let mut order = ORDER_LIMIT as i32 - 1;
        while order >= 0 {
            xa_bug_on(xa_store_order(xa, index, order as usize, xa_mk_index(index), bindings::GFP_KERNEL) != 0);
            index = index.wrapping_add(1usize << order);
            order -= 1;
        }

        index = 0;
        count = 0;
        xas_set(&mut xas, 0);
        rcu_lock();
        let mut entry = bindings::xas_find(&mut xas, c_ulong::MAX) as usize;
        while entry != 0 {
            xa_bug_on(entry != xa_mk_index(index));
            index = index.wrapping_add(1usize << (ORDER_LIMIT.wrapping_sub(count).wrapping_sub(1) % 64));
            count += 1;
            entry = xas_next_entry(&mut xas, c_ulong::MAX as usize);
        }
        rcu_unlock();
        xa_bug_on(count != ORDER_LIMIT);

        index = 0;
        count = 0;
        // unaligned index test
        xas_set(&mut xas, 1 % (1usize << (ORDER_LIMIT - 1)));
        rcu_lock();
        let mut entry = bindings::xas_find(&mut xas, c_ulong::MAX) as usize;
        while entry != 0 {
            xa_bug_on(entry != xa_mk_index(index));
            index = index.wrapping_add(1usize << (ORDER_LIMIT.wrapping_sub(count).wrapping_sub(1) % 64));
            count += 1;
            bindings::xas_pause(&mut xas);
            entry = xas_next_entry(&mut xas, c_ulong::MAX as usize);
        }
        rcu_unlock();
        xa_bug_on(count != ORDER_LIMIT);

        bindings::xa_destroy(xa);
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_move_tiny(xa: *mut bindings::xarray) {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init(&mut xas, xa, 0);

        xa_bug_on(!xa_empty(xa));
        rcu_lock();
        xa_bug_on(xas_next1(&mut xas) != 0);
        xa_bug_on(xas_next1(&mut xas) != 0);
        rcu_unlock();
        xa_store_index(xa, 0, bindings::GFP_KERNEL);
        rcu_lock();
        xas_set(&mut xas, 0);
        xa_bug_on(xas_next1(&mut xas) != xa_mk_index(0));
        xa_bug_on(xas_next1(&mut xas) != 0);
        xas_set(&mut xas, 0);
        xa_bug_on(xas_prev1(&mut xas) != xa_mk_index(0));
        xa_bug_on(xas_prev1(&mut xas) != 0);
        rcu_unlock();
        xa_erase_index(xa, 0);
        xa_bug_on(!xa_empty(xa));
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_move_max(xa: *mut bindings::xarray) {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init(&mut xas, xa, 0);

        xa_store_index(xa, usize::MAX, bindings::GFP_KERNEL);
        rcu_lock();
        xa_bug_on(bindings::xas_find(&mut xas, c_ulong::MAX) as usize != xa_mk_index(usize::MAX));
        xa_bug_on(bindings::xas_find(&mut xas, c_ulong::MAX) as usize != 0);
        rcu_unlock();

        xas_set(&mut xas, 0);
        rcu_lock();
        xa_bug_on(bindings::xas_find(&mut xas, c_ulong::MAX) as usize != xa_mk_index(usize::MAX));
        bindings::xas_pause(&mut xas);
        xa_bug_on(bindings::xas_find(&mut xas, c_ulong::MAX) as usize != 0);
        rcu_unlock();

        xa_erase_index(xa, usize::MAX);
        xa_bug_on(!xa_empty(xa));
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_move_small(xa: *mut bindings::xarray, idx: usize) {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init(&mut xas, xa, 0);

        xa_store_index(xa, 0, bindings::GFP_KERNEL);
        xa_store_index(xa, idx, bindings::GFP_KERNEL);

        rcu_lock();
        let mut i = 0usize;
        while i < idx * 4 {
            let entry = xas_next1(&mut xas);
            if i <= idx {
                xa_bug_on(xas.xa_node as usize == XAS_RESTART);
            }
            xa_bug_on(xas.xa_index as usize != i);
            if i == 0 || i == idx {
                xa_bug_on(entry != xa_mk_index(i));
            } else {
                xa_bug_on(entry != 0);
            }
            i += 1;
        }
        xas_next1(&mut xas);
        xa_bug_on(xas.xa_index as usize != i);

        loop {
            let entry = xas_prev1(&mut xas);
            i = i.wrapping_sub(1);
            if i <= idx {
                xa_bug_on(xas.xa_node as usize == XAS_RESTART);
            }
            xa_bug_on(xas.xa_index as usize != i);
            if i == 0 || i == idx {
                xa_bug_on(entry != xa_mk_index(i));
            } else {
                xa_bug_on(entry != 0);
            }
            if i == 0 {
                break;
            }
        }

        xas_set(&mut xas, usize::MAX);
        xa_bug_on(xas_next1(&mut xas) != 0);
        xa_bug_on(xas.xa_index as usize != usize::MAX);
        xa_bug_on(xas_next1(&mut xas) != xa_mk_value(0));
        xa_bug_on(xas.xa_index as usize != 0);
        xa_bug_on(xas_prev1(&mut xas) != 0);
        xa_bug_on(xas.xa_index as usize != usize::MAX);
        rcu_unlock();

        xa_erase_index(xa, 0);
        xa_erase_index(xa, idx);
        xa_bug_on(!xa_empty(xa));
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_move(xa: *mut bindings::xarray) {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init(&mut xas, xa, (1 << 16) - 1);

        for i in 0..(1usize << 16) {
            xa_bug_on(xa_store_index(xa, i, bindings::GFP_KERNEL) != 0);
        }

        rcu_lock();
        let mut i = 1usize << 16;
        loop {
            let entry = xas_prev1(&mut xas);
            i -= 1;
            xa_bug_on(entry != xa_mk_index(i));
            xa_bug_on(i != xas.xa_index as usize);
            if i == 0 {
                break;
            }
        }

        xa_bug_on(xas_prev1(&mut xas) != 0);
        xa_bug_on(xas.xa_index as usize != usize::MAX);

        loop {
            let entry = xas_next1(&mut xas);
            xa_bug_on(entry != xa_mk_index(i));
            xa_bug_on(i != xas.xa_index as usize);
            i += 1;
            if i >= (1 << 16) {
                break;
            }
        }
        rcu_unlock();

        for j in (1usize << 8)..(1usize << 15) {
            xa_erase_index(xa, j);
        }

        i = xas.xa_index as usize;

        rcu_lock();
        loop {
            let entry = xas_prev1(&mut xas);
            i = i.wrapping_sub(1);
            if i < (1 << 8) || i >= (1 << 15) {
                xa_bug_on(entry != xa_mk_index(i));
            } else {
                xa_bug_on(entry != 0);
            }
            xa_bug_on(i != xas.xa_index as usize);
            if i == 0 {
                break;
            }
        }

        xa_bug_on(xas_prev1(&mut xas) != 0);
        xa_bug_on(xas.xa_index as usize != usize::MAX);

        loop {
            let entry = xas_next1(&mut xas);
            if i < (1 << 8) || i >= (1 << 15) {
                xa_bug_on(entry != xa_mk_index(i));
            } else {
                xa_bug_on(entry != 0);
            }
            xa_bug_on(i != xas.xa_index as usize);
            i += 1;
            if i >= (1 << 16) {
                break;
            }
        }
        rcu_unlock();

        bindings::xa_destroy(xa);

        check_move_tiny(xa);
        check_move_max(xa);

        for k in 0..16usize {
            check_move_small(xa, 1usize << k);
        }

        for k in 2..16usize {
            check_move_small(xa, (1usize << k) - 1);
        }
    }
}

// xa_store_many_order test helper — exact upstream transcription.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn xa_store_many_order(xa: *mut bindings::xarray, index: usize, order: u32) {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init_order(&mut xas, xa, index, order as usize);

        loop {
            let mut errored = false;
            xas_lock(&mut xas);
            xa_bug_on(bindings::xas_find_conflict(&mut xas) as usize != 0);
            bindings::xas_create_range(&mut xas);
            if xas_error(&mut xas) != 0 {
                errored = true;
            }
            if !errored {
                for i in 0..(1usize << order) {
                    xa_bug_on(bindings::xas_store(&mut xas, xa_mk_index(index + i) as *mut c_void) as usize != 0);
                    xas_next1(&mut xas);
                }
            }
            xas_unlock(&mut xas);
            if !bindings::xas_nomem(&mut xas, bindings::GFP_KERNEL) {
                break;
            }
        }

        xa_bug_on(xas_error(&mut xas) != 0);
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_create_range_1(xa: *mut bindings::xarray, index: usize, order: u32) {
    unsafe {
        xa_store_many_order(xa, index, order);
        for i in index..(index + (1usize << order)) {
            xa_erase_index(xa, i);
        }
        xa_bug_on(!xa_empty(xa));
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_create_range_2(xa: *mut bindings::xarray, order: u32) {
    unsafe {
        let nr = 1usize << order;

        let mut i = 0usize;
        while i < nr * nr {
            xa_store_many_order(xa, i, order);
            i += nr;
        }
        for i in 0..(nr * nr) {
            xa_erase_index(xa, i);
        }
        xa_bug_on(!xa_empty(xa));
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_create_range_3() {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init(&mut xas, core::ptr::null_mut(), 0);
        let eexist = bindings::EEXIST as i64;
        xas_set_err(&mut xas, -eexist);
        bindings::xas_create_range(&mut xas);
        xa_bug_on(xas_error(&mut xas) != -eexist);
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_create_range_4(xa: *mut bindings::xarray, index: usize, order: u32) {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init_order(&mut xas, xa, index, order as usize);
        let base = xas.xa_index as usize;

        xa_store_index(xa, index, bindings::GFP_KERNEL);
        loop {
            let mut errored = false;
            xas_lock(&mut xas);
            bindings::xas_create_range(&mut xas);
            if xas_error(&mut xas) != 0 {
                errored = true;
            }
            if !errored {
                for i in 0..(1usize << order) {
                    let old = bindings::xas_store(&mut xas, xa_mk_index(base + i) as *mut c_void) as usize;
                    if xas.xa_index as usize == index {
                        xa_bug_on(old != xa_mk_index(base + i));
                    } else {
                        xa_bug_on(old != 0);
                    }
                    xas_next1(&mut xas);
                }
            }
            xas_unlock(&mut xas);
            if !bindings::xas_nomem(&mut xas, bindings::GFP_KERNEL) {
                break;
            }
        }

        xa_bug_on(xas_error(&mut xas) != 0);

        for i in base..(base + (1usize << order)) {
            xa_erase_index(xa, i);
        }
        xa_bug_on(!xa_empty(xa));
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_create_range_5(xa: *mut bindings::xarray, index: usize, order: u32) {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init_order(&mut xas, xa, index, order as usize);

        xa_store_order(xa, index, order as usize, xa_mk_index(index), bindings::GFP_KERNEL);

        for _i in 0..(order + 10) {
            loop {
                xas_lock(&mut xas);
                bindings::xas_create_range(&mut xas);
                xas_unlock(&mut xas);
                if !bindings::xas_nomem(&mut xas, bindings::GFP_KERNEL) {
                    break;
                }
            }
        }

        bindings::xa_destroy(xa);
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_create_range(xa: *mut bindings::xarray) {
    unsafe {
        let max_order = 12u32; // CONFIG_XARRAY_MULTI enabled

        for order in 0..max_order {
            check_create_range_1(xa, 0, order);
            check_create_range_1(xa, 1usize << order, order);
            check_create_range_1(xa, 2usize << order, order);
            check_create_range_1(xa, 3usize << order, order);
            check_create_range_1(xa, 1usize << 24, order);
            if order < 10 {
                check_create_range_2(xa, order);
            }

            check_create_range_4(xa, 0, order);
            check_create_range_4(xa, 1usize << order, order);
            check_create_range_4(xa, 2usize << order, order);
            check_create_range_4(xa, 3usize << order, order);
            check_create_range_4(xa, 1usize << 24, order);

            check_create_range_4(xa, 1, order);
            check_create_range_4(xa, (1usize << order) + 1, order);
            check_create_range_4(xa, (2usize << order) + 1, order);
            check_create_range_4(xa, (2usize << order) - 1, order);
            check_create_range_4(xa, (3usize << order) + 1, order);
            check_create_range_4(xa, (3usize << order) - 1, order);
            check_create_range_4(xa, (1usize << 24) + 1, order);

            check_create_range_5(xa, 0, order);
            check_create_range_5(xa, 1usize << order, order);
        }

        check_create_range_3();
    }
}

unsafe fn __check_store_range(xa: *mut bindings::xarray, first: usize, last: usize) {
    unsafe {
        // CONFIG_XARRAY_MULTI compiled in:
        bindings::xa_store_range(xa, first as c_ulong, last as c_ulong, xa_mk_index(first) as *mut c_void, bindings::GFP_KERNEL);

        xa_bug_on(bindings::xa_load(xa, first as c_ulong) as usize != xa_mk_index(first));
        xa_bug_on(bindings::xa_load(xa, last as c_ulong) as usize != xa_mk_index(first));
        xa_bug_on(bindings::xa_load(xa, first.wrapping_sub(1) as c_ulong) as usize != 0);
        xa_bug_on(bindings::xa_load(xa, (last + 1) as c_ulong) as usize != 0);

        bindings::xa_store_range(xa, first as c_ulong, last as c_ulong, core::ptr::null_mut(), bindings::GFP_KERNEL);

        xa_bug_on(!xa_empty(xa));
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_store_range(xa: *mut bindings::xarray) {
    unsafe {
        for i in 0..128usize {
            for j in i..128usize {
                __check_store_range(xa, i, j);
                __check_store_range(xa, 128 + i, 128 + j);
                __check_store_range(xa, 4095 + i, 4095 + j);
                __check_store_range(xa, 4096 + i, 4096 + j);
                __check_store_range(xa, 123456 + i, 123456 + j);
                __check_store_range(xa, (1 << 24) + i, (1 << 24) + j);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// split sections — CONFIG_XARRAY_MULTI compiled in.
// ---------------------------------------------------------------------------

unsafe fn check_split_1(xa: *mut bindings::xarray, index: usize, order: u32, new_order: u32) {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init_order(&mut xas, xa, index, new_order as usize);

        xa_store_order(xa, index, order as usize, xa as usize, bindings::GFP_KERNEL);
        bindings::xa_set_mark(xa, index as c_ulong, XA_MARK_1);

        bindings::xas_split_alloc(&mut xas, xa as *mut c_void, order, bindings::GFP_KERNEL);
        xas_lock(&mut xas);
        bindings::xas_split(&mut xas, xa as *mut c_void, order);
        let mut i = 0usize;
        while i < (1usize << order) {
            bindings::__xa_store(xa, (index + i) as c_ulong, xa_mk_index(index + i) as *mut c_void, 0);
            i += 1usize << new_order;
        }
        xas_unlock(&mut xas);

        for i in 0..(1usize << order) {
            let val = index + (i & !((1usize << new_order) - 1));
            xa_bug_on(bindings::xa_load(xa, (index + i) as c_ulong) as usize != xa_mk_index(val));
        }

        bindings::xa_set_mark(xa, index as c_ulong, XA_MARK_0);
        xa_bug_on(!bindings::xa_get_mark(xa, index as c_ulong, XA_MARK_0));

        xas_set_order(&mut xas, index, 0);
        let mut found = 0u32;
        rcu_lock();
        let mut entry = bindings::xas_find_marked(&mut xas, c_ulong::MAX, XA_MARK_1) as usize;
        while entry != 0 {
            found += 1;
            xa_bug_on(xa_is_internal(entry));
            entry = xas_next_marked(&mut xas, c_ulong::MAX as usize, XA_MARK_1);
        }
        rcu_unlock();
        xa_bug_on(found != 1u32 << (order - new_order));

        bindings::xa_destroy(xa);
    }
}

unsafe fn check_split_2(xa: *mut bindings::xarray, index: usize, order: u32, new_order: u32) {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init_order(&mut xas, xa, index, new_order as usize);

        xa_store_order(xa, index, order as usize, xa as usize, bindings::GFP_KERNEL);
        bindings::xa_set_mark(xa, index as c_ulong, XA_MARK_1);

        // allocate a node for xas_try_split()
        let enomem = bindings::ENOMEM as i64;
        xas_set_err(&mut xas, -enomem);
        xa_bug_on(!bindings::xas_nomem(&mut xas, bindings::GFP_KERNEL));

        xas_lock(&mut xas);
        bindings::xas_try_split(&mut xas, xa as *mut c_void, order);
        if (new_order / XA_CHUNK_SHIFT as u32) < (order / XA_CHUNK_SHIFT as u32) && new_order < order - 1 {
            let einval = bindings::EINVAL as i64;
            xa_bug_on(xas_error(&mut xas) == 0 || xas_error(&mut xas) != -einval);
            xas_unlock(&mut xas);
            // goto out path
            bindings::xas_destroy(&mut xas);
            bindings::xa_destroy(xa);
            return;
        }
        let mut i = 0usize;
        while i < (1usize << order) {
            bindings::__xa_store(xa, (index + i) as c_ulong, xa_mk_index(index + i) as *mut c_void, 0);
            i += 1usize << new_order;
        }
        xas_unlock(&mut xas);

        for i in 0..(1usize << order) {
            let val = index + (i & !((1usize << new_order) - 1));
            xa_bug_on(bindings::xa_load(xa, (index + i) as c_ulong) as usize != xa_mk_index(val));
        }

        bindings::xa_set_mark(xa, index as c_ulong, XA_MARK_0);
        xa_bug_on(!bindings::xa_get_mark(xa, index as c_ulong, XA_MARK_0));

        xas_set_order(&mut xas, index, 0);
        let mut found = 0u32;
        rcu_lock();
        let mut entry = bindings::xas_find_marked(&mut xas, c_ulong::MAX, XA_MARK_1) as usize;
        while entry != 0 {
            found += 1;
            xa_bug_on(xa_is_internal(entry));
            entry = xas_next_marked(&mut xas, c_ulong::MAX as usize, XA_MARK_1);
        }
        rcu_unlock();
        xa_bug_on(found != 1u32 << (order - new_order));

        bindings::xas_destroy(&mut xas);
        bindings::xa_destroy(xa);
    }
}

unsafe fn check_split(xa: *mut bindings::xarray) {
    unsafe {
        xa_bug_on(!xa_empty(xa));

        for order in 1..(2 * XA_CHUNK_SHIFT as u32) {
            for new_order in 0..order {
                check_split_1(xa, 0, order, new_order);
                check_split_1(xa, 1usize << order, order, new_order);
                check_split_1(xa, 3usize << order, order, new_order);

                check_split_2(xa, 0, order, new_order);
                check_split_2(xa, 1usize << order, order, new_order);
                check_split_2(xa, 3usize << order, order, new_order);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// align sections — misaligned-pointer entries.
// ---------------------------------------------------------------------------

static NAME_M68000: &[u8] = b"Motorola 68000\0";

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_align_1(xa: *mut bindings::xarray, name_off: usize) {
    unsafe {
        for i in 0..8usize {
            let mut id: u32 = 0;
            let entry = NAME_M68000.as_ptr() as usize + name_off + i;
            xa_bug_on(xa_alloc(xa, &mut id, entry, xa_limit_32b(), bindings::GFP_KERNEL) != 0);
            xa_bug_on(id as usize != i);
        }
        // xa_for_each: no entry may be an error value
        let mut index: c_ulong = 0;
        let mut entry = bindings::xa_find(xa, &mut index, c_ulong::MAX, XA_PRESENT) as usize;
        while entry != 0 {
            xa_bug_on(xa_is_err(entry));
            entry = bindings::xa_find_after(xa, &mut index, c_ulong::MAX, XA_PRESENT) as usize;
        }
        bindings::xa_destroy(xa);
    }
}

unsafe fn check_align_2(xa: *mut bindings::xarray, name_off: usize) {
    unsafe {
        xa_bug_on(!xa_empty(xa));

        for i in 0..8usize {
            let entry = NAME_M68000.as_ptr() as usize + name_off + i;
            xa_bug_on(bindings::xa_store(xa, 0, entry as *mut c_void, bindings::GFP_KERNEL) as usize != 0);
            bindings::xa_erase(xa, 0);
        }

        for i in 0..8usize {
            let entry = NAME_M68000.as_ptr() as usize + name_off + i;
            xa_bug_on(xa_reserve(xa, 0, bindings::GFP_KERNEL) != 0);
            xa_bug_on(bindings::xa_store(xa, 0, entry as *mut c_void, 0) as usize != 0);
            bindings::xa_erase(xa, 0);
        }

        xa_bug_on(!xa_empty(xa));
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_align(xa: *mut bindings::xarray) {
    unsafe {
        check_align_1(xa, 0);
        check_align_1(xa, 1);
        check_align_1(xa, 2);
        check_align_1(xa, 3);
        check_align_2(xa, 0);
    }
}

// ---------------------------------------------------------------------------
// workingset shadow-node section — list machinery + update callback.
// list_empty/list_del_init/list_first_entry_or_null transcribed exactly;
// list_add/list_del/INIT_LIST_HEAD via helper bindings.
// ---------------------------------------------------------------------------

#[inline]
unsafe fn list_empty(head: *const bindings::list_head) -> bool {
    unsafe { (*head).next == head as *mut bindings::list_head }
}

#[inline]
unsafe fn init_list_head(list: *mut bindings::list_head) {
    unsafe {
        (*list).next = list;
        (*list).prev = list;
    }
}

#[inline]
unsafe fn list_del_init(entry: *mut bindings::list_head) {
    unsafe {
        bindings::list_del(entry);
        init_list_head(entry);
    }
}

// shadow_nodes: static LIST_HEAD — zeroed then initialized at module init.
static mut SHADOW_NODES: bindings::list_head = bindings::list_head {
    next: core::ptr::null_mut(),
    prev: core::ptr::null_mut(),
};

// test_update_node: exact upstream callback transcription.
unsafe extern "C" fn test_update_node(node: *mut bindings::xa_node) {
    unsafe {
        let private_list = core::ptr::addr_of_mut!((*node).__bindgen_anon_1.private_list);
        if (*node).count != 0 && (*node).count == (*node).nr_values {
            if list_empty(private_list) {
                bindings::list_add(private_list, core::ptr::addr_of_mut!(SHADOW_NODES));
            }
        } else {
            if !list_empty(private_list) {
                list_del_init(private_list);
            }
        }
    }
}

// list_first_entry_or_null for xa_node.private_list — container_of
// arithmetic: entry = head->next cast back by the private_list offset.
unsafe fn list_first_shadow_node() -> *mut bindings::xa_node {
    unsafe {
        let head = core::ptr::addr_of_mut!(SHADOW_NODES);
        if list_empty(head) {
            return core::ptr::null_mut();
        }
        let first = (*head).next;
        // container_of(first, xa_node, private_list): subtract the offset
        // of the private_list member within xa_node. Compute the offset
        // from a null base — the union member shares storage with
        // callback_head at the same offset in practice, but upstream
        // uses private_list; compute with addr_of on a null reference
        // pattern equivalent to offset_of!.
        let offset = core::mem::offset_of!(bindings::xa_node, __bindgen_anon_1);
        (first as usize - offset) as *mut bindings::xa_node
    }
}

#[inline]
unsafe fn xas_set_update(xas: *mut bindings::xa_state, update: bindings::xa_update_node_t) {
    unsafe { (*xas).xa_update = update }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn shadow_remove(xa: *mut bindings::xarray) {
    unsafe {
        xa_lock(xa);
        loop {
            let node = list_first_shadow_node();
            if node.is_null() {
                break;
            }
            xa_bug_on((*node).array != xa);
            list_del_init(core::ptr::addr_of_mut!((*node).__bindgen_anon_1.private_list));
            bindings::xa_delete_node(node, Some(test_update_node));
        }
        xa_unlock(xa);
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_workingset(xa: *mut bindings::xarray, index: usize) {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init(&mut xas, xa, index);
        xas_set_update(&mut xas, Some(test_update_node));

        loop {
            xas_lock(&mut xas);
            bindings::xas_store(&mut xas, xa_mk_value(0) as *mut c_void);
            xas_next1(&mut xas);
            bindings::xas_store(&mut xas, xa_mk_value(1) as *mut c_void);
            xas_unlock(&mut xas);
            if !bindings::xas_nomem(&mut xas, bindings::GFP_KERNEL) {
                break;
            }
        }

        xa_bug_on(list_empty(core::ptr::addr_of_mut!(SHADOW_NODES)));

        xas_lock(&mut xas);
        xas_next1(&mut xas);
        bindings::xas_store(&mut xas, core::ptr::addr_of_mut!(xas) as *mut c_void);
        xa_bug_on(!list_empty(core::ptr::addr_of_mut!(SHADOW_NODES)));

        bindings::xas_store(&mut xas, xa_mk_value(2) as *mut c_void);
        xas_unlock(&mut xas);
        xa_bug_on(list_empty(core::ptr::addr_of_mut!(SHADOW_NODES)));

        shadow_remove(xa);
        xa_bug_on(!list_empty(core::ptr::addr_of_mut!(SHADOW_NODES)));
        xa_bug_on(!xa_empty(xa));
    }
}

unsafe fn check_account(xa: *mut bindings::xarray) {
    unsafe {
        // CONFIG_XARRAY_MULTI compiled in:
        for order in 1..12u32 {
            let mut xas: bindings::xa_state = core::mem::zeroed();
            xa_state_init(&mut xas, xa, 1usize << order);

            xa_store_order(xa, 0, order as usize, xa as usize, bindings::GFP_KERNEL);
            rcu_lock();
            bindings::xas_load(&mut xas);
            xa_bug_on((*xas.xa_node).count == 0);
            xa_bug_on((*xas.xa_node).count as usize > (1usize << order));
            xa_bug_on((*xas.xa_node).nr_values != 0);
            rcu_unlock();

            xa_store_order(xa, 1usize << order, order as usize, xa_mk_index(1usize << order), bindings::GFP_KERNEL);
            xa_bug_on((*xas.xa_node).count as i32 != (*xas.xa_node).nr_values as i32 * 2);

            bindings::xa_erase(xa, (1usize << order) as c_ulong);
            xa_bug_on((*xas.xa_node).nr_values != 0);

            bindings::xa_erase(xa, 0);
            xa_bug_on(!xa_empty(xa));
        }
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_get_order(xa: *mut bindings::xarray) {
    unsafe {
        let max_order = 20u32; // CONFIG_XARRAY_MULTI enabled

        for i in 0..3usize {
            xa_bug_on(bindings::xa_get_order(xa, i as c_ulong) != 0);
        }

        for order in 0..max_order {
            for i in 0..10usize {
                xa_store_order(xa, i << order, order as usize, xa_mk_index(i << order), bindings::GFP_KERNEL);
                let mut j = i << order;
                while j < (i + 1) << order {
                    xa_bug_on(bindings::xa_get_order(xa, j as c_ulong) as u32 != order);
                    j += 1;
                }
                bindings::xa_erase(xa, (i << order) as c_ulong);
            }
        }
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_xas_get_order(xa: *mut bindings::xarray) {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init(&mut xas, xa, 0);
        let max_order = 20u32; // CONFIG_XARRAY_MULTI enabled

        for order in 0..max_order {
            for i in 0..10usize {
                xas_set_order(&mut xas, i << order, order);
                loop {
                    xas_lock(&mut xas);
                    bindings::xas_store(&mut xas, xa_mk_value(i) as *mut c_void);
                    xas_unlock(&mut xas);
                    if !bindings::xas_nomem(&mut xas, bindings::GFP_KERNEL) {
                        break;
                    }
                }

                let mut j = i << order;
                while j < (i + 1) << order {
                    xas_set_order(&mut xas, j, 0);
                    rcu_lock();
                    bindings::xas_load(&mut xas);
                    xa_bug_on(bindings::xas_get_order(&mut xas) as u32 != order);
                    rcu_unlock();
                    j += 1;
                }

                xas_lock(&mut xas);
                xas_set_order(&mut xas, i << order, order);
                bindings::xas_store(&mut xas, core::ptr::null_mut());
                xas_unlock(&mut xas);
            }
        }
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_xas_conflict_get_order(xa: *mut bindings::xarray) {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xa_state_init(&mut xas, xa, 0);
        let max_order = 20u32; // CONFIG_XARRAY_MULTI enabled

        for order in 0..max_order {
            for i in 0..10usize {
                xas_set_order(&mut xas, i << order, order);
                loop {
                    xas_lock(&mut xas);
                    bindings::xas_store(&mut xas, xa_mk_value(i) as *mut c_void);
                    xas_unlock(&mut xas);
                    if !bindings::xas_nomem(&mut xas, bindings::GFP_KERNEL) {
                        break;
                    }
                }

                // xas_get_order with xas_for_each_conflict
                let j = i << order;
                for k in 0..order {
                    let mut only_once = 0i32;
                    xas_set_order(&mut xas, j + (1usize << k), k);
                    xas_lock(&mut xas);
                    let mut entry = bindings::xas_find_conflict(&mut xas) as usize;
                    while entry != 0 {
                        xa_bug_on(entry != xa_mk_value(i));
                        xa_bug_on(bindings::xas_get_order(&mut xas) as u32 != order);
                        only_once += 1;
                        entry = bindings::xas_find_conflict(&mut xas) as usize;
                    }
                    xa_bug_on(only_once != 1);
                    xas_unlock(&mut xas);
                }

                if order < max_order - 1 {
                    let mut only_once = 0i32;
                    xas_set_order(&mut xas, (i & !1usize) << order, order + 1);
                    xas_lock(&mut xas);
                    let mut entry = bindings::xas_find_conflict(&mut xas) as usize;
                    while entry != 0 {
                        xa_bug_on(entry != xa_mk_value(i));
                        xa_bug_on(bindings::xas_get_order(&mut xas) as u32 != order);
                        only_once += 1;
                        entry = bindings::xas_find_conflict(&mut xas) as usize;
                    }
                    xa_bug_on(only_once != 1);
                    xas_unlock(&mut xas);
                }

                xas_set_order(&mut xas, i << order, order);
                xas_lock(&mut xas);
                bindings::xas_store(&mut xas, core::ptr::null_mut());
                xas_unlock(&mut xas);
            }
        }
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_destroy(xa: *mut bindings::xarray) {
    unsafe {
        xa_bug_on(!xa_empty(xa));

        // destroying empty array is a no-op
        bindings::xa_destroy(xa);
        xa_bug_on(!xa_empty(xa));

        // single entry
        for index in 0..1000usize {
            xa_store_index(xa, index, bindings::GFP_KERNEL);
            xa_bug_on(xa_empty(xa));
            bindings::xa_destroy(xa);
            xa_bug_on(!xa_empty(xa));
        }

        // single entry at ULONG_MAX
        bindings::xa_store(xa, usize::MAX, xa as *mut c_void, bindings::GFP_KERNEL);
        xa_bug_on(xa_empty(xa));
        bindings::xa_destroy(xa);
        xa_bug_on(!xa_empty(xa));

        // multi-index entry — CONFIG_XARRAY_MULTI compiled in
        xa_store_order(xa, 1 << 11, 11, xa as usize, bindings::GFP_KERNEL);
        xa_bug_on(xa_empty(xa));
        bindings::xa_destroy(xa);
        xa_bug_on(!xa_empty(xa));
    }
}

// ---------------------------------------------------------------------------
// xarray_checks — exact upstream entry-point sequence.
// ---------------------------------------------------------------------------

unsafe fn xarray_checks() -> c_int {
    use core::sync::atomic::Ordering;
    unsafe {
        check_xa_err(array_ptr());
        check_xas_retry(array_ptr());
        check_xa_load(array_ptr());
        check_xa_mark(array_ptr());
        check_xa_shrink(array_ptr());
        check_xas_erase(array_ptr());
        check_insert(array_ptr());
        check_cmpxchg(array_ptr());
        check_cmpxchg_order(array_ptr());
        check_reserve(array_ptr());
        check_reserve(xa0_ptr());
        check_multi_store(array_ptr());
        check_multi_store_advanced(array_ptr());
        check_get_order(array_ptr());
        check_xas_get_order(array_ptr());
        check_xas_conflict_get_order(array_ptr());
        check_xa_alloc();
        check_find(array_ptr());
        check_find_entry(array_ptr());
        check_pause(array_ptr());
        check_account(array_ptr());
        check_destroy(array_ptr());
        check_move(array_ptr());
        check_create_range(array_ptr());
        check_store_range(array_ptr());
        check_store_iter(array_ptr());
        check_align(xa0_ptr());
        check_split(array_ptr());

        check_workingset(array_ptr(), 0);
        check_workingset(array_ptr(), 64);
        check_workingset(array_ptr(), 4096);

        let run = (*core::ptr::addr_of_mut!(TESTS_RUN)).load(Ordering::Relaxed);
        let failed = (*core::ptr::addr_of_mut!(TESTS_FAILED)).load(Ordering::Relaxed);
        let passed = run - failed;
        pr_info!("XArray: {} of {} tests passed\n", passed, run);
        if failed == 0 { 0 } else { -(bindings::EINVAL as c_int) }
    }
}

// ---------------------------------------------------------------------------
// Harness — established module+KUnit pattern (test_bitmap precedent).
// Module init initialises the static arrays and shadow-node list head,
// runs the full upstream sequence, then unloads (EAGAIN) exactly as the
// upstream kselftest module does; the KUnit wrapper re-runs and asserts
// zero failures for boot-visible validation reporting.
// ---------------------------------------------------------------------------

unsafe fn ensure_init() {
    unsafe {
        if !INIT_DONE {
            xa_init(array_ptr());
            xa_init_flags(xa0_ptr(), xa_flags_alloc() as bindings::gfp_t);
            xa_init_flags(xa1_ptr(), xa_flags_alloc1() as bindings::gfp_t);
            init_list_head(core::ptr::addr_of_mut!(SHADOW_NODES));
            INIT_DONE = true;
        }
    }
}

static mut INIT_DONE: bool = false;

// Cached-result adaptation: the upstream-scale suite (125M+ checks) runs
// exactly once per the upstream module_init semantics; the KUnit wrapper
// asserts the recorded outcome rather than re-executing, since double
// execution exceeds the boot-validation window. Documented adaptation.
static mut SUITE_RESULT: i32 = i32::MIN;

fn run_xarray_tests() -> c_int {
    unsafe {
        ensure_init();
        if SUITE_RESULT == i32::MIN {
            SUITE_RESULT = xarray_checks();
        }
        SUITE_RESULT
    }
}

struct TestXarrayRust;

impl kernel::Module for TestXarrayRust {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        let ret = run_xarray_tests();
        if ret != 0 {
            pr_err!("test_xarray: upstream checks reported failures\n");
        }
        // Upstream module pattern: complete at init, unload after —
        // nothing should stay resident.
        Err(kernel::error::Error::from_errno(-(bindings::EAGAIN as i32)))
    }
}

module! {
    type: TestXarrayRust,
    name: "test_xarray_rust",
    authors: ["Matthew Wilcox <willy@infradead.org>"],
    description: "XArray API test module — Rust transcription",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(test_xarray_rust)]
mod tests {
    use super::*;

    /// The upstream xarray validation suite must complete with zero
    /// failures across all check sections.
    #[test]
    fn upstream_xarray_checks_pass() {
        // The suite executes once at module init (upstream semantics);
        // this asserts the recorded upstream pass/fail outcome. If KUnit
        // runs before module init for any reason, this executes it here.
        let ret = run_xarray_tests();
        assert_eq!(ret, 0);
    }
}

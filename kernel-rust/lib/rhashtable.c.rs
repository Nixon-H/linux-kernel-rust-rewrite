// SPDX-License-Identifier: GPL-2.0-only
//!
//! Pure-Rust migration of `lib/rhashtable.c` (Linux 7.3.7).
//!
//! Implements the complete resizable, scalable, concurrent hash table core:
//! nested-table fallback allocation, the rehash engine (per-bucket bit-lock chain
//! migration with `future_tbl` publication), insertion with elasticity accounting,
//! unstable key iteration, the RCU walker engine, initialization/destruction, and
//! the exported nested-bucket indexing family. Primitive-only helpers expose exact
//! macro/static-inline expansions (RCU dereference flavors, bit-lock primitives,
//! allocation sites with alloc_hooks_tag, work/irq_work plumbing, hashing and
//! memory-ordering operations). There is no C implementation fallback, no C export
//! shim, and no module metadata.
//!
//! Key encoding invariants preserved exactly (see include/linux/rhashtable.h):
//! - end-of-chain is a nulls marker: bit0 set, upper bits store the bucket address
//!   shifted right by one and back (`NULLS_MARKER((ulong)ptr >> 1)`);
//! - bit0 of the pointer stored in a bucket is the bucket bit-lock;
//! - buckets are initialized to NULL and the nulls marker is synthesized at
//!   dereference time (`__rht_ptr` substitutes the marker when the masked
//!   pointer is zero).
#![allow(non_snake_case)]

use core::ffi::{c_int, c_long, c_uint, c_ulong, c_void};
use kernel::prelude::*;
use core::ptr;

use kernel::bindings;

/// File-local union (upstream `lib/rhashtable.c` lines 34-37). Both members are
/// pointers, so the union is exactly one pointer-sized slot.
#[repr(C)]
union NestedTable {
    table: *mut NestedTable,
    bucket: *mut c_void,
}

const HASH_MIN_SIZE: c_uint = 4;
const HASH_DEFAULT_SIZE: usize = 64;

// Primitive-only helpers: macros, static inlines, and exact allocation sites.
// Real exported functions (jhash, memcmp, atomic ops family where bindgen-visible)
// are called directly through kernel::bindings. The extern signatures pass kernel
// types (bucket_table, rhashtable, work_struct, irq_work, mutex, spinlock) only as
// opaque or bindgen-typed pointers; bindgen emits some inner members as empty
// structs, which trips improper_ctypes even though pointer FFI is exact.
#[allow(improper_ctypes)]
extern "C" {
    // ---- memory allocation sites (exact upstream macro invocations) ----
    fn rust_helper_rht_kvmalloc_table(
        ht: *mut bindings::rhashtable,
        nbuckets: usize,
        gfp: bindings::gfp_t,
    ) -> *mut c_void;
    fn rust_helper_rht_kmalloc_page_zeroed_atomic(ht: *mut bindings::rhashtable) -> *mut c_void;
    fn rust_helper_rht_kmalloc_nested_tblhdr(
        ht: *mut bindings::rhashtable,
        gfp: bindings::gfp_t,
    ) -> *mut c_void;
    fn rust_helper_rht_kfree(ptr: *const c_void);
    fn rust_helper_rht_kvfree(ptr: *const c_void);
    fn rust_helper_rht_kvfree_atomic(ptr: *const c_void);
    fn rust_helper_rht_gfpflags_allow_blocking(gfp: bindings::gfp_t) -> bool;

    // ---- RCU pointer flavors (slot address in, dereferenced pointer out) ----
    fn rust_helper_rht_rcu_dereference(slot: *mut c_void) -> *mut c_void;
    fn rust_helper_rht_rcu_dereference_raw(slot: *mut c_void) -> *mut c_void;
    fn rust_helper_rht_rcu_dereference_protected(slot: *mut c_void) -> *mut c_void;
    fn rust_helper_rht_rcu_dereference_all(slot: *mut c_void) -> *mut c_void;
    fn rust_helper_rht_rcu_access_pointer(slot: *mut c_void) -> *mut c_void;
    fn rust_helper_rht_rcu_assign_pointer(slot: *mut c_void, v: *mut c_void);
    fn rust_helper_rht_rcu_init_pointer(slot: *mut c_void, v: *mut c_void);

    // ---- typed rht dereferences (lockdep-checked flavors) ----
    fn rust_helper_rht_dereference(slot: *mut c_void, ht: *mut bindings::rhashtable) -> *mut c_void;
    fn rust_helper_rht_dereference_rcu(slot: *mut c_void, ht: *mut bindings::rhashtable) -> *mut c_void;
    fn rust_helper_rht_dereference_bucket(
        slot: *mut c_void,
        tbl: *mut bindings::bucket_table,
        hash: c_uint,
    ) -> *mut c_void;
    fn rust_helper_rht_dereference_bucket_rcu(
        slot: *mut c_void,
        tbl: *mut bindings::bucket_table,
        hash: c_uint,
    ) -> *mut c_void;

    // ---- bucket bit-lock primitives ----
    fn rust_helper_rht_lock(tbl: *mut bindings::bucket_table, bkt: *mut c_void) -> c_ulong;
    fn rust_helper_rht_lock_nested(
        tbl: *mut bindings::bucket_table,
        bkt: *mut c_void,
        subclass: c_uint,
    ) -> c_ulong;
    fn rust_helper_rht_unlock(tbl: *mut bindings::bucket_table, bkt: *mut c_void, flags: c_ulong);
    fn rust_helper_rht_assign_locked(bkt: *mut c_void, obj: *mut c_void);
    fn rust_helper_rht_assign_unlock(
        tbl: *mut bindings::bucket_table,
        bkt: *mut c_void,
        obj: *mut c_void,
        flags: c_ulong,
    );

    // ---- cmpxchg on pointer slots ----
    fn rust_helper_rht_cmpxchg_ptr(slot: *mut c_void, old: *mut c_void, new: *mut c_void) -> *mut c_void;

    // ---- memory ordering ----
    fn rust_helper_rht_smp_rmb();
    fn rust_helper_rht_barrier();
    fn rust_helper_rht_tbl_walker_add(tbl: *mut bindings::bucket_table, walker_list: *mut c_void);
    fn rust_helper_rht_tbl_off_rcu() -> usize;
    fn rust_helper_rht_rcu_dereference_protected_lockdep(slot: *mut c_void, lock: *mut bindings::spinlock_t) -> *mut c_void;

    // ---- hashing / math ----
    fn rust_helper_rht_jhash2(key: *const c_void, length: c_uint, initval: c_uint) -> c_uint;
    fn rust_helper_rht_ilog2(x: c_ulong) -> c_uint;
    fn rust_helper_rht_roundup_pow_of_two(x: c_ulong) -> c_ulong;
    fn rust_helper_rht_rounddown_pow_of_two(x: c_ulong) -> c_ulong;
    fn rust_helper_rht_page_shift() -> c_int;

    // ---- random / scheduling ----
    fn rust_helper_rht_cond_resched();

    // ---- work / irq_work ----
    fn rust_helper_rht_init_work(work: *mut bindings::work_struct, func: *mut c_void);
    fn rust_helper_rht_init_irq_work(iw: *mut bindings::irq_work, func: *mut c_void);
    fn rust_helper_rht_irq_work_queue(iw: *mut bindings::irq_work) -> bool;
    fn rust_helper_rht_irq_work_sync(iw: *mut bindings::irq_work);
    fn rust_helper_rht_schedule_work(work: *mut bindings::work_struct) -> bool;
    fn rust_helper_rht_cancel_work_sync(work: *mut bindings::work_struct) -> bool;

    // ---- rcu_head lifecycle ----
    fn rust_helper_rht_rcu_head_after_call_rcu(head: *mut c_void, func: *mut c_void) -> bool;
    fn rust_helper_rht_call_rcu(head: *mut c_void, func: *mut c_void);

    // ---- init-time primitives ----
    fn rust_helper_rht_mutex_init_with_key(
        lock: *mut bindings::mutex,
        key: *mut bindings::lock_class_key,
    );
    fn rust_helper_rht_alloc_tag_record(ht: *mut bindings::rhashtable);

    // ---- opaque bucket_table accessors ----
    fn rust_helper_rht_tbl_size(tbl: *const bindings::bucket_table) -> c_uint;
    fn rust_helper_rht_tbl_nest(tbl: *const bindings::bucket_table) -> c_uint;
    fn rust_helper_rht_tbl_hash_rnd(tbl: *const bindings::bucket_table) -> c_uint;
    fn rust_helper_rht_tbl_bucket_addr(tbl: *mut bindings::bucket_table, i: c_uint) -> *mut c_void;
    fn rust_helper_rht_tbl_init_after_alloc(tbl: *mut bindings::bucket_table, size: c_uint);
    fn rust_helper_rht_tbl_set_nest(tbl: *mut bindings::bucket_table, nest: c_uint);
    fn rust_helper_rht_tbl_rcu_head(tbl: *mut bindings::bucket_table) -> *mut c_void;
    fn rust_helper_rht_tbl_walkers_head(tbl: *mut bindings::bucket_table) -> *mut bindings::list_head;
    fn rust_helper_rht_tbl_future_cmpxchg(
        tbl: *mut bindings::bucket_table,
        old: *mut c_void,
        new: *mut c_void,
    ) -> *mut c_void;
    fn rust_helper_rht_tbl_future_slot(tbl: *mut bindings::bucket_table) -> *mut c_void;
    fn rust_helper_rht_ht_tbl_slot(ht: *mut bindings::rhashtable) -> *mut c_void;
    fn rust_helper_rht_tbl_first_slot(tbl: *mut bindings::bucket_table) -> *mut c_void;

    // ---- misc macro/static-inline primitives ----
    fn rust_helper_ERR_PTR(err: c_long) -> *mut c_void;
    fn rust_helper_PTR_ERR(ptr: *const c_void) -> c_long;
    fn rust_helper_IS_ERR(ptr: *const c_void) -> bool;
    fn rust_helper_rht_jhash(key: *const c_void, length: c_uint, initval: c_uint) -> c_uint;
    fn rust_helper_rcu_read_lock();
    fn rust_helper_rcu_read_unlock();
    fn rust_helper_spin_lock(lock: *mut bindings::spinlock_t);
    fn rust_helper_spin_unlock(lock: *mut bindings::spinlock_t);
    fn rust_helper_list_del(entry: *mut bindings::list_head);
    fn rust_helper_atomic_read(v: *mut bindings::atomic_t) -> c_int;
    fn rust_helper_atomic_inc(v: *mut bindings::atomic_t);
    fn rust_helper_atomic_set(v: *mut bindings::atomic_t, i: c_int);
    #[cfg(CONFIG_PROVE_LOCKING = "y")]
    fn rust_helper_lockdep_is_held(lock: *mut bindings::mutex) -> c_int;
    #[cfg(CONFIG_PROVE_LOCKING = "y")]
    fn rust_helper_debug_locks() -> c_int;
}

// ---------------------------------------------------------------------------
// Pure-Rust bit arithmetic for the nulls/lock-bit encoding. These are exact
// replications of the upstream macros/inlines; no memory-ordering operations
// are involved at this layer.
// ---------------------------------------------------------------------------

/// `NULLS_MARKER(value)` is `(1UL | ((long)value << 1))`; upstream applies it to
/// `(unsigned long)ptr >> 1`, yielding the end-of-chain marker for a bucket.
#[inline(always)]
fn rht_nulls_marker(bkt: usize) -> usize {
    ((((bkt as c_ulong) >> 1) << 1) | 1) as usize
}

/// `rht_is_a_nulls`: least significant bit set marks end-of-chain.
#[inline(always)]
fn rht_is_a_nulls(p: *mut bindings::rhash_head) -> bool {
    (p as usize) & 1 != 0
}

/// `__rht_ptr` with `RHT_LOOKUP_NORMAL`: clear the lock bit; substitute the
/// nulls marker for this bucket when the stored pointer is NULL.
#[inline(always)]
fn __rht_ptr(p: *mut c_void, bkt: *mut c_void) -> *mut bindings::rhash_head {
    let p_val = (p as usize) & !1usize;
    if p_val != 0 {
        p_val as *mut bindings::rhash_head
    } else {
        rht_nulls_marker(bkt as usize) as *mut bindings::rhash_head
    }
}

/// `rht_ptr_rcu`: `rcu_dereference_all(*bkt)` then decode.
#[inline(always)]
unsafe fn rht_ptr_rcu(bkt: *mut c_void) -> *mut bindings::rhash_head {
    unsafe { __rht_ptr(rust_helper_rht_rcu_dereference_all(bkt), bkt) }
}

/// `rht_ptr`: `rht_dereference_bucket(*bkt, tbl, hash)` then decode.
#[inline(always)]
unsafe fn rht_ptr(
    bkt: *mut c_void,
    tbl: *mut bindings::bucket_table,
    hash: c_uint,
) -> *mut bindings::rhash_head {
    unsafe { __rht_ptr(rust_helper_rht_dereference_bucket(bkt, tbl, hash), bkt) }
}

/// `rht_ptr_exclusive`: `rcu_dereference_protected(*bkt, 1)` then decode.
#[inline(always)]
unsafe fn rht_ptr_exclusive(bkt: *mut c_void) -> *mut bindings::rhash_head {
    unsafe { __rht_ptr(rust_helper_rht_rcu_dereference_protected(bkt), bkt) }
}

/// `rht_obj`: object pointer is the embedded head minus `head_offset`.
#[inline(always)]
unsafe fn rht_obj(
    ht: *const bindings::rhashtable,
    he: *const bindings::rhash_head,
) -> *mut c_void {
    unsafe { (he as *const u8).sub((*ht).p.head_offset as usize) as *mut c_void }
}

/// `rht_bucket_index`: fold hash into table size.
#[inline(always)]
unsafe fn rht_bucket_index(tbl: *const bindings::bucket_table, hash: c_uint) -> c_uint {
    unsafe { hash & (rust_helper_rht_tbl_size(tbl) - 1) }
}

// ---------------------------------------------------------------------------
// head_hashfn / compare machinery
// ---------------------------------------------------------------------------

/// Exact internal semantics of upstream `head_hashfn` (`rht_head_hashfn` with
/// `params == ht->p` by value). Because `ht->p` is never a compile-time constant
/// inside this file, `rht_key_get_hash` always takes the stored-hashfn branch
/// `ht->p.hashfn(key, ht->key_len, hash_rnd)`.
unsafe fn head_hashfn(
    ht: *mut bindings::rhashtable,
    tbl: *const bindings::bucket_table,
    he: *const bindings::rhash_head,
) -> c_uint {
    unsafe {
        let obj = rht_obj(ht as *const bindings::rhashtable, he);
        let hash_rnd = rust_helper_rht_tbl_hash_rnd(tbl);
        let hash = if let Some(obj_hashfn) = (*ht).p.obj_hashfn {
            obj_hashfn(obj as *const c_void, (*ht).p.key_len as c_uint, hash_rnd)
        } else {
            let key = (obj as *const u8).add((*ht).p.key_offset as usize) as *const c_void;
            ((*ht).p.hashfn.unwrap())(key, (*ht).key_len as c_uint, hash_rnd)
        };
        rht_bucket_index(tbl, hash)
    }
}

/// Exact replication of upstream `rhashtable_compare`:
/// `memcmp(ptr + key_offset, key, key_len)` — zero means equal.
unsafe fn rhashtable_compare(
    arg: *mut bindings::rhashtable_compare_arg,
    obj: *const c_void,
) -> c_int {
    unsafe {
        let ht = (*arg).ht;
        let ptr = obj as *const u8;
        bindings::memcmp(
            ptr.add((*ht).p.key_offset as usize) as *const c_void,
            (*arg).key,
            (*ht).p.key_len as usize,
        ) as c_int
    }
}

// ---------------------------------------------------------------------------
// lockdep exports (CONFIG_PROVE_LOCKING)
// ---------------------------------------------------------------------------

#[cfg(CONFIG_PROVE_LOCKING = "y")]
#[no_mangle]
pub unsafe extern "C" fn lockdep_rht_mutex_is_held(ht: *mut bindings::rhashtable) -> c_int {
    unsafe {
        if rust_helper_debug_locks() != 0 {
            rust_helper_lockdep_is_held(&mut (*ht).mutex)
        } else {
            1
        }
    }
}

#[cfg(CONFIG_PROVE_LOCKING = "y")]
#[no_mangle]
pub unsafe extern "C" fn lockdep_rht_bucket_is_held(
    tbl: *const bindings::bucket_table,
    hash: c_uint,
) -> c_int {
    unsafe {
        if rust_helper_debug_locks() == 0 {
            return 1;
        }
        if rust_helper_rht_tbl_nest(tbl) != 0 {
            return 1;
        }
        rust_helper_rht_bit_spin_is_locked(tbl as *mut bindings::bucket_table, hash)
    }
}

// ---------------------------------------------------------------------------
// Nested-table and bucket-table allocation machinery
// ---------------------------------------------------------------------------

/// `PAGE_SHIFT - ilog2(sizeof(void *))` — upstream shift constant.
#[inline(always)]
unsafe fn nested_shift() -> c_uint {
    unsafe { (rust_helper_rht_page_shift() as c_uint).wrapping_sub(rust_helper_rht_ilog2(core::mem::size_of::<usize>() as c_ulong)) }
}

/// `nested_table_top`: the top-level entry does not need RCU protection because
/// it is set at the same time as `tbl->nest`.
#[inline(always)]
unsafe fn nested_table_top(tbl: *const bindings::bucket_table) -> *mut NestedTable {
    unsafe {
        rust_helper_rht_rcu_dereference_protected(rust_helper_rht_tbl_first_slot(tbl as *mut bindings::bucket_table)) as *mut NestedTable
    }
}

unsafe fn nested_table_free(ntbl: *mut NestedTable, size: c_uint) {
    unsafe {
        let shift = nested_shift();
        let len: c_uint = 1 << shift;
        let mut size = size;

        let ntbl = rust_helper_rht_rcu_dereference_protected(core::ptr::addr_of_mut!((*ntbl).table) as *mut c_void) as *mut NestedTable;
        if ntbl.is_null() {
            return;
        }

        if size > len {
            size >>= shift;
            let mut i: c_uint = 0;
            while i < len {
                nested_table_free(ntbl.add(i as usize), size);
                i = i.wrapping_add(1);
            }
        }

        rust_helper_rht_kfree(ntbl as *const c_void);
    }
}

unsafe fn nested_bucket_table_free(tbl: *const bindings::bucket_table) {
    unsafe {
        let size = rust_helper_rht_tbl_size(tbl) >> rust_helper_rht_tbl_nest(tbl);
        let len: c_uint = 1 << rust_helper_rht_tbl_nest(tbl);

        let ntbl = nested_table_top(tbl);

        let mut i: c_uint = 0;
        while i < len {
            nested_table_free(ntbl.add(i as usize), size);
            i = i.wrapping_add(1);
        }

        rust_helper_rht_kfree(ntbl as *const c_void);
    }
}

unsafe fn bucket_table_free(tbl: *const bindings::bucket_table) {
    unsafe {
        if rust_helper_rht_tbl_nest(tbl) != 0 {
            nested_bucket_table_free(tbl);
        }

        rust_helper_rht_kvfree(tbl as *const c_void);
    }
}

unsafe fn bucket_table_free_atomic(tbl: *const bindings::bucket_table) {
    unsafe {
        if rust_helper_rht_tbl_nest(tbl) != 0 {
            nested_bucket_table_free(tbl);
        }

        rust_helper_rht_kvfree_atomic(tbl as *const c_void);
    }
}

unsafe fn nested_table_alloc(
    ht: *mut bindings::rhashtable,
    prev: *mut c_void,
    leaf: bool,
) -> *mut NestedTable {
    unsafe {
        let mut ntbl = rust_helper_rht_rcu_dereference(prev) as *mut NestedTable;
        if !ntbl.is_null() {
            return ntbl;
        }

        ntbl = rust_helper_rht_kmalloc_page_zeroed_atomic(ht) as *mut NestedTable;

        if !ntbl.is_null() && leaf {
            let page_shift = rust_helper_rht_page_shift();
            let count = (1usize << page_shift) / core::mem::size_of::<NestedTable>();
            let mut i = 0usize;
            while i < count {
                // INIT_RHT_NULLS_HEAD(ntbl[i].bucket) — a plain NULL store.
                ptr::write(core::ptr::addr_of_mut!((*(ntbl.add(i))).bucket), core::ptr::null_mut());
                i = i.wrapping_add(1);
            }
        }

        if rust_helper_rht_cmpxchg_ptr(prev, core::ptr::null_mut(), ntbl as *mut c_void).is_null() {
            return ntbl;
        }
        // Raced with another thread.
        rust_helper_rht_kfree(ntbl as *const c_void);
        rust_helper_rht_rcu_dereference(prev) as *mut NestedTable
    }
}

unsafe fn nested_bucket_table_alloc(
    ht: *mut bindings::rhashtable,
    nbuckets: usize,
    gfp: bindings::gfp_t,
) -> *mut bindings::bucket_table {
    unsafe {
        let shift = nested_shift();
        if nbuckets < (1usize << (shift + 1)) {
            return core::ptr::null_mut();
        }

        let tbl = rust_helper_rht_kmalloc_nested_tblhdr(ht, gfp) as *mut bindings::bucket_table;
        if tbl.is_null() {
            return core::ptr::null_mut();
        }

        if nested_table_alloc(ht, rust_helper_rht_tbl_first_slot(tbl), false).is_null() {
            rust_helper_rht_kfree(tbl as *const c_void);
            return core::ptr::null_mut();
        }

        rust_helper_rht_tbl_set_nest(
            tbl,
            ((rust_helper_rht_ilog2(nbuckets as c_ulong).wrapping_sub(1)) % shift).wrapping_add(1),
        );

        tbl
    }
}

unsafe fn bucket_table_alloc(
    ht: *mut bindings::rhashtable,
    nbuckets: usize,
    gfp: bindings::gfp_t,
) -> *mut bindings::bucket_table {
    unsafe {
        let mut nbuckets = nbuckets;

        let mut tbl = rust_helper_rht_kvmalloc_table(ht, nbuckets, gfp) as *mut bindings::bucket_table;

        let size = nbuckets;

        if tbl.is_null() && !rust_helper_rht_gfpflags_allow_blocking(gfp) {
            tbl = nested_bucket_table_alloc(ht, nbuckets, gfp);
            nbuckets = 0;
        }

        if tbl.is_null() {
            return core::ptr::null_mut();
        }

        rust_helper_rht_tbl_init_after_alloc(tbl, size as c_uint);

        let mut i: usize = 0;
        while i < nbuckets {
            // INIT_RHT_NULLS_HEAD(tbl->buckets[i]) — a plain NULL store.
            ptr::write(rust_helper_rht_tbl_bucket_addr(tbl, i as c_uint) as *mut *mut c_void, core::ptr::null_mut());
            i = i.wrapping_add(1);
        }

        tbl
    }
}

// ---------------------------------------------------------------------------
// Rehash machinery
// ---------------------------------------------------------------------------

/// `rht_dereference(ht->tbl, ht)` — the mutex/lock-protected flavor used by the
/// rehash engine and table teardown.
#[inline(always)]
unsafe fn ht_tbl(ht: *mut bindings::rhashtable) -> *mut bindings::bucket_table {
    unsafe { rust_helper_rht_dereference(rust_helper_rht_ht_tbl_slot(ht), ht) as *mut bindings::bucket_table }
}

/// `rht_dereference_rcu(ht->tbl, ht)`.
#[inline(always)]
unsafe fn ht_tbl_rcu(ht: *mut bindings::rhashtable) -> *mut bindings::bucket_table {
    unsafe { rust_helper_rht_dereference_rcu(rust_helper_rht_ht_tbl_slot(ht), ht) as *mut bindings::bucket_table }
}

/// `rht_dereference(tbl->future_tbl, ht)`.
#[inline(always)]
unsafe fn tbl_future(
    tbl: *mut bindings::bucket_table,
    ht: *mut bindings::rhashtable,
) -> *mut bindings::bucket_table {
    unsafe { rust_helper_rht_dereference(rust_helper_rht_tbl_future_slot(tbl), ht) as *mut bindings::bucket_table }
}

/// `rht_dereference_rcu(tbl->future_tbl, ht)`.
#[inline(always)]
unsafe fn tbl_future_rcu(
    tbl: *mut bindings::bucket_table,
    ht: *mut bindings::rhashtable,
) -> *mut bindings::bucket_table {
    unsafe { rust_helper_rht_dereference_rcu(rust_helper_rht_tbl_future_slot(tbl), ht) as *mut bindings::bucket_table }
}

unsafe fn rhashtable_last_table(
    ht: *mut bindings::rhashtable,
    tbl: *mut bindings::bucket_table,
) -> *mut bindings::bucket_table {
    unsafe {
        let mut tbl = tbl;
        let mut new_tbl;

        loop {
            new_tbl = tbl;
            tbl = tbl_future_rcu(tbl, ht);
            if tbl.is_null() {
                break;
            }
        }

        new_tbl
    }
}

/// Elasticity predicates — exact upstream arithmetic. `tbl->size / 4 * 3` is
/// `(size/4)*3` and `tbl->size * 3 / 10` is `(size*3)/10` by C precedence;
/// unsigned comparisons throughout.
#[inline(always)]
unsafe fn rht_grow_above_75(ht: *mut bindings::rhashtable, tbl: *mut bindings::bucket_table) -> bool {
    unsafe {
        let nelems = rust_helper_atomic_read(&mut (*ht).nelems) as c_uint;
        let size = rust_helper_rht_tbl_size(tbl);
        nelems > (size / 4).wrapping_mul(3) && ((*ht).p.max_size == 0 || size < (*ht).p.max_size)
    }
}

#[inline(always)]
unsafe fn rht_shrink_below_30(ht: *mut bindings::rhashtable, tbl: *mut bindings::bucket_table) -> bool {
    unsafe {
        let nelems = rust_helper_atomic_read(&mut (*ht).nelems) as c_uint;
        let size = rust_helper_rht_tbl_size(tbl);
        nelems < size.wrapping_mul(3) / 10 && size > (*ht).p.min_size as c_uint
    }
}

#[inline(always)]
unsafe fn rht_grow_above_100(ht: *mut bindings::rhashtable, tbl: *mut bindings::bucket_table) -> bool {
    unsafe {
        let nelems = rust_helper_atomic_read(&mut (*ht).nelems) as c_uint;
        let size = rust_helper_rht_tbl_size(tbl);
        nelems > size && ((*ht).p.max_size == 0 || size < (*ht).p.max_size)
    }
}

#[inline(always)]
unsafe fn rht_grow_above_max(ht: *mut bindings::rhashtable, _tbl: *mut bindings::bucket_table) -> bool {
    unsafe { (rust_helper_atomic_read(&mut (*ht).nelems) as c_uint) >= (*ht).max_elems }
}

/// `rht_for_each_from` loop advance: `rht_dereference_bucket((pos)->next, tbl, hash)`.
#[inline(always)]
unsafe fn chain_next(
    pos: *mut bindings::rhash_head,
    tbl: *mut bindings::bucket_table,
    hash: c_uint,
) -> *mut bindings::rhash_head {
    unsafe {
        rust_helper_rht_dereference_bucket(core::ptr::addr_of_mut!((*pos).next) as *mut c_void, tbl, hash)
            as *mut bindings::rhash_head
    }
}

unsafe fn rhashtable_rehash_one(
    ht: *mut bindings::rhashtable,
    bkt: *mut c_void,
    old_hash: c_uint,
) -> c_int {
    unsafe {
        let old_tbl = ht_tbl(ht);
        let new_tbl = rhashtable_last_table(ht, old_tbl);
        let mut err: c_int = -(bindings::EAGAIN as c_int);
        let mut pprev: *mut c_void = core::ptr::null_mut();

        if rust_helper_rht_tbl_nest(new_tbl) != 0 {
            return err;
        }

        err = -(bindings::ENOENT as c_int);

        // rht_for_each_from(entry, rht_ptr(bkt, old_tbl, old_hash), old_tbl, old_hash)
        let mut entry = rht_ptr(bkt, old_tbl, old_hash);
        let mut next: *mut bindings::rhash_head = core::ptr::null_mut();
        while !rht_is_a_nulls(entry) {
            err = 0;
            next = chain_next(entry, old_tbl, old_hash);

            if rht_is_a_nulls(next) {
                break;
            }

            pprev = core::ptr::addr_of_mut!((*entry).next) as *mut c_void;
            // Loop-advance re-reads entry->next exactly like the upstream macro
            // (identical to `next` under the held bucket bit-lock).
            entry = chain_next(entry, old_tbl, old_hash);
        }

        if err != 0 {
            return err;
        }

        let new_hash = head_hashfn(ht, new_tbl, entry);

        let new_bkt = rust_helper_rht_tbl_bucket_addr(new_tbl, new_hash);
        let flags = rust_helper_rht_lock_nested(new_tbl, new_bkt, bindings::SINGLE_DEPTH_NESTING as c_uint);

        let head = rht_ptr(new_bkt, new_tbl, new_hash);

        rust_helper_rht_rcu_init_pointer(
            core::ptr::addr_of_mut!((*entry).next) as *mut c_void,
            head as *mut c_void,
        );

        rust_helper_rht_assign_unlock(new_tbl, new_bkt, entry as *mut c_void, flags);

        if !pprev.is_null() {
            rust_helper_rht_rcu_assign_pointer(pprev, next as *mut c_void);
        } else {
            // Need to preserve the bit lock.
            rust_helper_rht_assign_locked(bkt, next as *mut c_void);
        }

        err
    }
}

unsafe fn rhashtable_rehash_chain(ht: *mut bindings::rhashtable, old_hash: c_uint) -> c_int {
    unsafe {
        let old_tbl = ht_tbl(ht);
        let bkt = rht_bucket_var(old_tbl, old_hash);
        if bkt.is_null() {
            return 0;
        }
        let flags = rust_helper_rht_lock(old_tbl, bkt);

        let mut err = rhashtable_rehash_one(ht, bkt, old_hash);
        while err == 0 {
            err = rhashtable_rehash_one(ht, bkt, old_hash);
        }

        if err == -(bindings::ENOENT as c_int) {
            err = 0;
        }
        rust_helper_rht_unlock(old_tbl, bkt, flags);

        err
    }
}

unsafe fn rhashtable_rehash_attach(
    ht: *mut bindings::rhashtable,
    old_tbl: *mut bindings::bucket_table,
    new_tbl: *mut bindings::bucket_table,
) -> c_int {
    unsafe {
        let _ = ht;
        // cmpxchg provides strong barriers: no rcu_assign_pointer needed.
        if !rust_helper_rht_tbl_future_cmpxchg(old_tbl, core::ptr::null_mut(), new_tbl as *mut c_void).is_null() {
            return -(bindings::EEXIST as c_int);
        }

        0
    }
}

/// `rht_bucket_var` — `unlikely(tbl->nest) ? __rht_bucket_nested(tbl, hash) : &tbl->buckets[hash]`.
#[inline(always)]
unsafe fn rht_bucket_var(tbl: *mut bindings::bucket_table, hash: c_uint) -> *mut c_void {
    unsafe {
        if rust_helper_rht_tbl_nest(tbl) != 0 {
            __rht_bucket_nested(tbl, hash) as *mut c_void
        } else {
            rust_helper_rht_tbl_bucket_addr(tbl, hash)
        }
    }
}

/// `rht_bucket` — read-only variant using `rht_bucket_nested`.
#[inline(always)]
unsafe fn rht_bucket(tbl: *mut bindings::bucket_table, hash: c_uint) -> *mut c_void {
    unsafe {
        if rust_helper_rht_tbl_nest(tbl) != 0 {
            rht_bucket_nested(tbl, hash) as *mut c_void
        } else {
            rust_helper_rht_tbl_bucket_addr(tbl, hash)
        }
    }
}

/// `rht_bucket_insert` — allocating variant.
#[inline(always)]
unsafe fn rht_bucket_insert(
    ht: *mut bindings::rhashtable,
    tbl: *mut bindings::bucket_table,
    hash: c_uint,
) -> *mut c_void {
    unsafe {
        if rust_helper_rht_tbl_nest(tbl) != 0 {
            rht_bucket_nested_insert(ht, tbl, hash) as *mut c_void
        } else {
            rust_helper_rht_tbl_bucket_addr(tbl, hash)
        }
    }
}

// Forward references: nested-bucket exported family is defined at the end of
// this file, exactly mirroring upstream ordering.
unsafe fn rhashtable_rehash_table(ht: *mut bindings::rhashtable) -> c_int {
    unsafe {
        let old_tbl = ht_tbl(ht);

        let new_tbl = tbl_future(old_tbl, ht);
        if new_tbl.is_null() {
            return 0;
        }

        let mut old_hash: c_uint = 0;
        while old_hash < rust_helper_rht_tbl_size(old_tbl) {
            let err = rhashtable_rehash_chain(ht, old_hash);
            if err != 0 {
                return err;
            }
            rust_helper_rht_cond_resched();
            old_hash = old_hash.wrapping_add(1);
        }

        // Publish the new table pointer.
        rust_helper_rht_rcu_assign_pointer(rust_helper_rht_ht_tbl_slot(ht), new_tbl as *mut c_void);

        rust_helper_spin_lock(&mut (*ht).lock);
        // list_for_each_entry(walker, &old_tbl->walkers, list) walker->tbl = NULL
        let head = rust_helper_rht_tbl_walkers_head(old_tbl);
        let mut pos = (*head).next;
        while pos != head {
            let walker = (pos as *mut u8)
                .sub(core::mem::offset_of!(bindings::rhashtable_walker, list))
                as *mut bindings::rhashtable_walker;
            (*walker).tbl = core::ptr::null_mut();
            pos = (*pos).next;
        }

        // Wait for readers. Done inside the locked region so that
        // rhashtable_walk_stop() can use rcu_head_after_call_rcu() to check if
        // it should not re-link the table.
        rust_helper_rht_call_rcu(
            rust_helper_rht_tbl_rcu_head(old_tbl),
            bucket_table_free_rcu as *mut c_void,
        );
        rust_helper_spin_unlock(&mut (*ht).lock);

        if !tbl_future(new_tbl, ht).is_null() {
            -(bindings::EAGAIN as c_int)
        } else {
            0
        }
    }
}

unsafe fn rhashtable_rehash_alloc(
    ht: *mut bindings::rhashtable,
    old_tbl: *mut bindings::bucket_table,
    size: c_uint,
) -> c_int {
    unsafe {
        // ASSERT_RHT_MUTEX(ht) — debug-only assertion, see notes.
        let new_tbl = bucket_table_alloc(ht, size as usize, bindings::GFP_KERNEL as bindings::gfp_t);
        if new_tbl.is_null() {
            return -(bindings::ENOMEM as c_int);
        }

        let err = rhashtable_rehash_attach(ht, old_tbl, new_tbl);
        if err != 0 {
            bucket_table_free(new_tbl);
        }

        err
    }
}

unsafe fn rhashtable_shrink(ht: *mut bindings::rhashtable) -> c_int {
    unsafe {
        let old_tbl = ht_tbl(ht);
        let nelems = rust_helper_atomic_read(&mut (*ht).nelems) as c_uint;
        let mut size: c_uint = 0;

        if nelems != 0 {
            size = rust_helper_rht_roundup_pow_of_two((nelems.wrapping_mul(3) / 2) as c_ulong) as c_uint;
        }
        if size < (*ht).p.min_size as c_uint {
            size = (*ht).p.min_size as c_uint;
        }

        if rust_helper_rht_tbl_size(old_tbl) <= size {
            return 0;
        }

        if !tbl_future(old_tbl, ht).is_null() {
            return -(bindings::EEXIST as c_int);
        }

        rhashtable_rehash_alloc(ht, old_tbl, size)
    }
}

unsafe extern "C" fn rht_deferred_worker(work: *mut bindings::work_struct) {
    unsafe {
        let ht = (work as *mut u8)
            .sub(core::mem::offset_of!(bindings::rhashtable, run_work))
            as *mut bindings::rhashtable;
        bindings::mutex_lock(&mut (*ht).mutex);

        let mut tbl = ht_tbl(ht);
        tbl = rhashtable_last_table(ht, tbl);

        let mut err: c_int = 0;
        if rht_grow_above_75(ht, tbl) {
            err = rhashtable_rehash_alloc(ht, tbl, rust_helper_rht_tbl_size(tbl).wrapping_mul(2));
        } else if (*ht).p.automatic_shrinking && rht_shrink_below_30(ht, tbl) {
            err = rhashtable_shrink(ht);
        } else if rust_helper_rht_tbl_nest(tbl) != 0 {
            err = rhashtable_rehash_alloc(ht, tbl, rust_helper_rht_tbl_size(tbl));
        }

        if err == 0 || err == -(bindings::EEXIST as c_int) {
            let nerr = rhashtable_rehash_table(ht);
            if err == 0 {
                err = nerr;
            }
        }

        bindings::mutex_unlock(&mut (*ht).mutex);

        // Re-arm via run_work, not run_irq_work — cancel_work_sync natively
        // handles self-requeue on run_work; see upstream comment.
        if err != 0 {
            rust_helper_rht_schedule_work(&mut (*ht).run_work);
        }
    }
}

unsafe extern "C" fn rht_deferred_irq_work(irq_work: *mut bindings::irq_work) {
    unsafe {
        let ht = (irq_work as *mut u8)
            .sub(core::mem::offset_of!(bindings::rhashtable, run_irq_work))
            as *mut bindings::rhashtable;

        rust_helper_rht_schedule_work(&mut (*ht).run_work);
    }
}

unsafe fn rhashtable_insert_rehash(
    ht: *mut bindings::rhashtable,
    tbl: *mut bindings::bucket_table,
) -> c_int {
    unsafe {
        let old_tbl = ht_tbl_rcu(ht);

        let mut size = rust_helper_rht_tbl_size(tbl);

        let mut err: c_int = -(bindings::EBUSY as c_int);

        if rht_grow_above_75(ht, tbl) {
            size = size.wrapping_mul(2);
        } else if old_tbl != tbl {
            // Do not schedule more than one rehash.
            // fail:
            if !rust_helper_rht_rcu_access_pointer(rust_helper_rht_tbl_future_slot(tbl)).is_null() {
                return 0;
            }
            return err;
        }

        err = -(bindings::ENOMEM as c_int);

        let new_tbl = bucket_table_alloc(
            ht,
            size as usize,
            ((bindings::GFP_ATOMIC as u32) | (bindings::__GFP_NOWARN as u32)) as bindings::gfp_t,
        );
        if new_tbl.is_null() {
            // fail:
            if !rust_helper_rht_rcu_access_pointer(rust_helper_rht_tbl_future_slot(tbl)).is_null() {
                return 0;
            }
            if err == -(bindings::ENOMEM as c_int) {
                rust_helper_rht_irq_work_queue(&mut (*ht).run_irq_work);
            }
            return err;
        }

        err = rhashtable_rehash_attach(ht, tbl, new_tbl);
        if err != 0 {
            bucket_table_free_atomic(new_tbl);
            if err == -(bindings::EEXIST as c_int) {
                err = 0;
            }
        } else {
            rust_helper_rht_irq_work_queue(&mut (*ht).run_irq_work);
        }

        err
    }
}

// ---------------------------------------------------------------------------
// Lookup and insertion machinery
// ---------------------------------------------------------------------------

const RHT_ELASTICITY: c_int = 16;

unsafe fn rhashtable_lookup_one(
    ht: *mut bindings::rhashtable,
    bkt: *mut c_void,
    tbl: *mut bindings::bucket_table,
    hash: c_uint,
    key: *const c_void,
    obj: *mut bindings::rhash_head,
) -> *mut c_void {
    unsafe {
        let mut arg: bindings::rhashtable_compare_arg = core::mem::zeroed();
        arg.ht = ht;
        arg.key = key;

        let mut pprev: *mut c_void = core::ptr::null_mut();
        let mut elasticity: c_int = RHT_ELASTICITY;

        // rht_for_each_from(head, rht_ptr(bkt, tbl, hash), tbl, hash)
        let mut head = rht_ptr(bkt, tbl, hash);
        while !rht_is_a_nulls(head) {
            elasticity -= 1;
            let mismatch = if key.is_null() {
                true
            } else if let Some(obj_cmpfn) = (*ht).p.obj_cmpfn {
                obj_cmpfn(&mut arg as *mut bindings::rhashtable_compare_arg, rht_obj(ht, head)) != 0
            } else {
                rhashtable_compare(&mut arg as *mut bindings::rhashtable_compare_arg, rht_obj(ht, head)) != 0
            };
            if mismatch {
                pprev = core::ptr::addr_of_mut!((*head).next) as *mut c_void;
                head = chain_next(head, tbl, hash);
                continue;
            }

            if !(*ht).rhlist {
                return rht_obj(ht, head);
            }

            // rhlist splice: obj takes head's chain position; head becomes its sibling.
            let list = (obj as *mut u8)
                .sub(core::mem::offset_of!(bindings::rhlist_head, rhead))
                as *mut bindings::rhlist_head;
            let plist = (head as *mut u8)
                .sub(core::mem::offset_of!(bindings::rhlist_head, rhead))
                as *mut bindings::rhlist_head;

            rust_helper_rht_rcu_init_pointer(
                core::ptr::addr_of_mut!((*list).next) as *mut c_void,
                plist as *mut c_void,
            );
            let next_head = chain_next(head, tbl, hash);
            rust_helper_rht_rcu_init_pointer(
                core::ptr::addr_of_mut!((*list).rhead.next) as *mut c_void,
                next_head as *mut c_void,
            );
            if !pprev.is_null() {
                rust_helper_rht_rcu_assign_pointer(pprev, obj as *mut c_void);
            } else {
                // Need to preserve the bit lock.
                rust_helper_rht_assign_locked(bkt, obj as *mut c_void);
            }

            return core::ptr::null_mut();
        }

        if elasticity <= 0 && !(*ht).p.insecure_elasticity {
            return rust_helper_ERR_PTR(-(bindings::EAGAIN as c_long));
        }

        rust_helper_ERR_PTR(-(bindings::ENOENT as c_long))
    }
}

unsafe fn rhashtable_insert_one(
    ht: *mut bindings::rhashtable,
    bkt: *mut c_void,
    tbl: *mut bindings::bucket_table,
    hash: c_uint,
    obj: *mut bindings::rhash_head,
    data: *mut c_void,
) -> *mut c_void {
    unsafe {
        // !IS_ERR_OR_NULL(data) -> -EEXIST
        if !rust_helper_IS_ERR(data) && !data.is_null() {
            return rust_helper_ERR_PTR(-(bindings::EEXIST as c_long));
        }

        let pdata = rust_helper_PTR_ERR(data);
        if pdata != -(bindings::EAGAIN as c_long) && pdata != -(bindings::ENOENT as c_long) {
            return data;
        }

        let new_tbl = tbl_future_rcu(tbl, ht);
        if !new_tbl.is_null() {
            return new_tbl as *mut c_void;
        }

        if pdata != -(bindings::ENOENT as c_long) {
            return data;
        }

        if rht_grow_above_max(ht, tbl) {
            return rust_helper_ERR_PTR(-(bindings::E2BIG as c_long));
        }

        if rht_grow_above_100(ht, tbl) && !(*ht).p.insecure_elasticity {
            return rust_helper_ERR_PTR(-(bindings::EAGAIN as c_long));
        }

        let head = rht_ptr(bkt, tbl, hash);

        rust_helper_rht_rcu_init_pointer(
            core::ptr::addr_of_mut!((*obj).next) as *mut c_void,
            head as *mut c_void,
        );
        if (*ht).rhlist {
            let list = (obj as *mut u8)
                .sub(core::mem::offset_of!(bindings::rhlist_head, rhead))
                as *mut bindings::rhlist_head;
            rust_helper_rht_rcu_init_pointer(
                core::ptr::addr_of_mut!((*list).next) as *mut c_void,
                core::ptr::null_mut(),
            );
        }

        // bkt is always the head of the list, so it holds the lock, which we
        // need to preserve.
        rust_helper_rht_assign_locked(bkt, obj as *mut c_void);

        core::ptr::null_mut()
    }
}

unsafe fn rhashtable_try_insert(
    ht: *mut bindings::rhashtable,
    key: *const c_void,
    obj: *mut bindings::rhash_head,
) -> *mut c_void {
    unsafe {
        let mut new_tbl = rust_helper_rht_rcu_dereference(rust_helper_rht_ht_tbl_slot(ht)) as *mut bindings::bucket_table;
        let mut tbl;
        let mut data: *mut c_void;

        loop {
            tbl = new_tbl;
            let hash = head_hashfn(ht, tbl, obj);
            let bkt = if !rust_helper_rht_rcu_access_pointer(rust_helper_rht_tbl_future_slot(tbl)).is_null() {
                // Failure is OK.
                rht_bucket_var(tbl, hash)
            } else {
                rht_bucket_insert(ht, tbl, hash)
            };
            if bkt.is_null() {
                new_tbl = tbl_future_rcu(tbl, ht);
                data = rust_helper_ERR_PTR(-(bindings::EAGAIN as c_long));
            } else {
                let flags = rust_helper_rht_lock(tbl, bkt);
                data = rhashtable_lookup_one(ht, bkt, tbl, hash, key, obj);
                new_tbl = rhashtable_insert_one(ht, bkt, tbl, hash, obj, data) as *mut bindings::bucket_table;
                let inserted = !data.is_null() && new_tbl.is_null();
                if inserted {
                    rust_helper_atomic_inc(&mut (*ht).nelems);
                }
                if rust_helper_PTR_ERR(new_tbl as *const c_void) != -(bindings::EEXIST as c_long) {
                    data = new_tbl as *mut c_void;
                }

                rust_helper_rht_unlock(tbl, bkt, flags);

                if inserted && rht_grow_above_75(ht, tbl) {
                    rust_helper_rht_irq_work_queue(&mut (*ht).run_irq_work);
                }
            }

            // } while (!IS_ERR_OR_NULL(new_tbl));
            if rust_helper_IS_ERR(new_tbl as *const c_void) || new_tbl.is_null() {
                break;
            }
        }

        if rust_helper_PTR_ERR(data) == -(bindings::EAGAIN as c_long) {
            let rc = rhashtable_insert_rehash(ht, tbl);
            data = rust_helper_ERR_PTR(if rc != 0 { rc as c_long } else { -(bindings::EAGAIN as c_long) });
        }

        data
    }
}

/// upstream `rhashtable_insert_slow` — insert with duplicate-chain semantics (see upstream comment block).
#[no_mangle]
pub unsafe extern "C" fn rhashtable_insert_slow(
    ht: *mut bindings::rhashtable,
    key: *const c_void,
    obj: *mut bindings::rhash_head,
) -> *mut c_void {
    unsafe {
        let mut data;
        loop {
            rust_helper_rcu_read_lock();
            data = rhashtable_try_insert(ht, key, obj);
            rust_helper_rcu_read_unlock();
            if rust_helper_PTR_ERR(data) != -(bindings::EAGAIN as c_long) {
                break;
            }
        }
        data
    }
}

// ---------------------------------------------------------------------------
// next_key: unstable best-effort iteration
// ---------------------------------------------------------------------------

/// `rht_for_each_rcu` chain advance: `rcu_dereference_all(pos->next)`.
/// Note this is NOT the bucket-lockdep flavor — the rcu iteration macros use
/// plain rcu_dereference_all on chain next pointers (which never carry the
/// bucket lock bit).
#[inline(always)]
unsafe fn chain_next_rcu(pos: *mut bindings::rhash_head) -> *mut bindings::rhash_head {
    unsafe {
        rust_helper_rht_rcu_dereference_all(core::ptr::addr_of_mut!((*pos).next) as *mut c_void)
            as *mut bindings::rhash_head
    }
}

/// `__rhashtable_next_in_table` — scan one element forward from prev_key's
/// position in tbl.
unsafe fn __rhashtable_next_in_table(
    ht: *mut bindings::rhashtable,
    tbl: *mut bindings::bucket_table,
    prev_key: *const c_void,
) -> *mut bindings::rhash_head {
    unsafe {
        let mut arg: bindings::rhashtable_compare_arg = core::mem::zeroed();
        arg.ht = ht;
        arg.key = prev_key;

        let mut b: c_uint = 0;
        let mut found = false;

        if !prev_key.is_null() {
            b = rht_key_hashfn(ht, tbl, prev_key);
            // rht_for_each_rcu(he, tbl, b): barrier(); start at bucket head.
            rust_helper_rht_barrier();
            let mut he = rht_ptr_rcu(rht_bucket(tbl, b));
            while !rht_is_a_nulls(he) {
                let matched = if let Some(obj_cmpfn) = (*ht).p.obj_cmpfn {
                    obj_cmpfn(&mut arg as *mut bindings::rhashtable_compare_arg, rht_obj(ht, he)) == 0
                } else {
                    rhashtable_compare(&mut arg as *mut bindings::rhashtable_compare_arg, rht_obj(ht, he)) == 0
                };
                if found {
                    if matched {
                        he = chain_next_rcu(he);
                        continue;
                    }
                    return he;
                }
                if matched {
                    found = true;
                }
                he = chain_next_rcu(he);
            }
            if !found {
                return rust_helper_ERR_PTR(-(bindings::ENOENT as c_long)) as *mut bindings::rhash_head;
            }
            b = b.wrapping_add(1);
        }

        while b < rust_helper_rht_tbl_size(tbl) {
            rust_helper_rht_barrier();
            let he = rht_ptr_rcu(rht_bucket(tbl, b));
            if !rht_is_a_nulls(he) {
                return he;
            }
            b = b.wrapping_add(1);
        }
        core::ptr::null_mut()
    }
}

/// `rht_key_hashfn` internal semantics: key is hashed with the stored hashfn
/// using `ht->key_len` (the non-constant branch of `rht_key_get_hash`), then
/// folded by bucket_index.
#[inline(always)]
unsafe fn rht_key_hashfn(
    ht: *mut bindings::rhashtable,
    tbl: *const bindings::bucket_table,
    key: *const c_void,
) -> c_uint {
    unsafe {
        let hash_rnd = rust_helper_rht_tbl_hash_rnd(tbl);
        let hash = ((*ht).p.hashfn.unwrap())(key, (*ht).key_len as c_uint, hash_rnd);
        hash & (rust_helper_rht_tbl_size(tbl) - 1)
    }
}

/// upstream `rhashtable_next_key` — key-following iterator for sorted-table walk.
#[no_mangle]
pub unsafe extern "C" fn rhashtable_next_key(
    ht: *mut bindings::rhashtable,
    prev_key: *const c_void,
) -> *mut c_void {
    unsafe {
        if (*ht).rhlist {
            return rust_helper_ERR_PTR(-(bindings::EOPNOTSUPP as c_long));
        }

        let mut prev_key = prev_key;
        let mut tbl = ht_tbl_rcu(ht);
        loop {
            let he = __rhashtable_next_in_table(ht, tbl, prev_key);
            if !(rust_helper_IS_ERR(he as *const c_void) || he.is_null()) {
                return rht_obj(ht, he);
            }
            if he.is_null() {
                prev_key = core::ptr::null();
            }
            // See any new future_tbl attached during a rehash.
            rust_helper_rht_smp_rmb();
            tbl = tbl_future_rcu(tbl, ht);
            if tbl.is_null() {
                return he as *mut c_void;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Walker engine
// ---------------------------------------------------------------------------

/// Plain `rcu_dereference` chain advance — used by walk_next/peek inline
/// advances (distinct from the `rcu_dereference_all` flavor used by the
/// rht_for_each_rcu macro in validation/scan loops).
#[inline(always)]
unsafe fn chain_next_plain_rcu(pos: *mut bindings::rhash_head) -> *mut bindings::rhash_head {
    unsafe {
        rust_helper_rht_rcu_dereference(core::ptr::addr_of_mut!((*pos).next) as *mut c_void)
            as *mut bindings::rhash_head
    }
}

#[inline(always)]
unsafe fn rhlist_next_plain_rcu(list: *mut bindings::rhlist_head) -> *mut bindings::rhlist_head {
    unsafe {
        rust_helper_rht_rcu_dereference(core::ptr::addr_of_mut!((*list).next) as *mut c_void)
            as *mut bindings::rhlist_head
    }
}

#[inline(always)]
unsafe fn rhlist_of(p: *mut bindings::rhash_head) -> *mut bindings::rhlist_head {
    // Exact container_of arithmetic done on the address value: upstream computes
    // this even for nulls-marker pointers (result unused in that case), and raw
    // pointer arithmetic on such invalid addresses would be UB in Rust.
    ((p as usize).wrapping_sub(core::mem::offset_of!(bindings::rhlist_head, rhead))) as *mut bindings::rhlist_head
}

/// upstream `rhashtable_walk_enter` — enter RCU read side and prepare walk.
#[no_mangle]
pub unsafe extern "C" fn rhashtable_walk_enter(
    ht: *mut bindings::rhashtable,
    iter: *mut bindings::rhashtable_iter,
) {
    unsafe {
        (*iter).ht = ht;
        (*iter).p = core::ptr::null_mut();
        (*iter).slot = 0;
        (*iter).skip = 0;
        (*iter).end_of_table = false;

        rust_helper_spin_lock(&mut (*ht).lock);
        // rcu_dereference_protected(ht->tbl, lockdep_is_held(&ht->lock))
        (*iter).walker.tbl = rust_helper_rht_rcu_dereference_protected_lockdep(
            rust_helper_rht_ht_tbl_slot(ht),
            &mut (*ht).lock,
        ) as *mut bindings::bucket_table;
        rust_helper_rht_tbl_walker_add(
            (*iter).walker.tbl,
            &mut (*iter).walker.list as *mut bindings::list_head as *mut c_void,
        );
        rust_helper_spin_unlock(&mut (*ht).lock);
    }
}

/// upstream `rhashtable_walk_exit` — end walk session.
#[no_mangle]
pub unsafe extern "C" fn rhashtable_walk_exit(iter: *mut bindings::rhashtable_iter) {
    unsafe {
        rust_helper_spin_lock(&mut (*(*iter).ht).lock);
        if !(*iter).walker.tbl.is_null() {
            rust_helper_list_del(&mut (*iter).walker.list);
        }
        rust_helper_spin_unlock(&mut (*(*iter).ht).lock);
    }
}

/// upstream `rhashtable_walk_start_check` — restart-resilient walk iteration.
#[no_mangle]
pub unsafe extern "C" fn rhashtable_walk_start_check(iter: *mut bindings::rhashtable_iter) -> c_int {
    unsafe {
        let ht = (*iter).ht;
        let rhlist = (*ht).rhlist;

        rust_helper_rcu_read_lock();

        rust_helper_spin_lock(&mut (*ht).lock);
        if !(*iter).walker.tbl.is_null() {
            rust_helper_list_del(&mut (*iter).walker.list);
        }
        rust_helper_spin_unlock(&mut (*ht).lock);

        if (*iter).end_of_table {
            return 0;
        }
        if (*iter).walker.tbl.is_null() {
            (*iter).walker.tbl = tbl_future_rcu_null_never(ht);
            (*iter).slot = 0;
            (*iter).skip = 0;
            (*iter).p = core::ptr::null_mut();
            return -(bindings::EAGAIN as c_int);
        }

        if !(*iter).p.is_null() && !rhlist {
            // Validate that 'p' is still in the table; if so, update 'skip'.
            let mut skip: c_int = 0;
            rust_helper_rht_barrier();
            let mut p = rht_ptr_rcu(rht_bucket((*iter).walker.tbl, (*iter).slot));
            while !rht_is_a_nulls(p) {
                skip += 1;
                if p == (*iter).p {
                    (*iter).skip = skip as c_uint;
                    return 0;
                }
                p = chain_next_rcu(p);
            }
            (*iter).p = core::ptr::null_mut();
        } else if !(*iter).p.is_null() && rhlist {
            // Validate that 'list' is still in the table; update 'skip' and 'p'.
            let mut skip: c_int = 0;
            rust_helper_rht_barrier();
            let mut p = rht_ptr_rcu(rht_bucket((*iter).walker.tbl, (*iter).slot));
            while !rht_is_a_nulls(p) {
                let mut list = rhlist_of(p);
                while !list.is_null() {
                    skip += 1;
                    if list == (*iter).list {
                        (*iter).p = p;
                        (*iter).skip = skip as c_uint;
                        return 0;
                    }
                    list = rhlist_next_plain_rcu(list);
                }
                p = chain_next_rcu(p);
            }
            (*iter).p = core::ptr::null_mut();
        }

        0
    }
}

/// `rht_dereference_rcu(ht->tbl, ht)` for the walker restart path.
#[inline(always)]
unsafe fn tbl_future_rcu_null_never(ht: *mut bindings::rhashtable) -> *mut bindings::bucket_table {
    unsafe { ht_tbl_rcu(ht) }
}

unsafe fn __rhashtable_walk_find_next(iter: *mut bindings::rhashtable_iter) -> *mut c_void {
    unsafe {
        let tbl = (*iter).walker.tbl;
        let mut list: *mut bindings::rhlist_head = (*iter).list;
        let ht = (*iter).ht;
        let mut p: *mut bindings::rhash_head;
        let rhlist = (*ht).rhlist;

        if tbl.is_null() {
            return core::ptr::null_mut();
        }

        while (*iter).slot < rust_helper_rht_tbl_size(tbl) {
            let mut skip: c_int = (*iter).skip as c_int;

            rust_helper_rht_barrier();
            p = rht_ptr_rcu(rht_bucket(tbl, (*iter).slot));
            while !rht_is_a_nulls(p) {
                if rhlist {
                    list = rhlist_of(p);
                    // Exact do-while: the skip==0 exit carries the current p/list
                    // to the return path (upstream `goto next`); the list-null exit
                    // continues the outer chain scan (advances p).
                    let mut goto_next = false;
                    loop {
                        if skip == 0 {
                            goto_next = true;
                            break;
                        }
                        skip -= 1;
                        list = rhlist_next_plain_rcu(list);
                        if list.is_null() {
                            break;
                        }
                    }
                    if goto_next {
                        break;
                    }
                    p = chain_next_rcu(p);
                    continue;
                }
                if skip == 0 {
                    break;
                }
                skip -= 1;
                p = chain_next_rcu(p);
            }

            if !rht_is_a_nulls(p) {
                (*iter).skip = (*iter).skip.wrapping_add(1);
                (*iter).p = p;
                (*iter).list = list;
                return rht_obj(ht, if rhlist { core::ptr::addr_of_mut!((*list).rhead) } else { p });
            }

            (*iter).skip = 0;
            (*iter).slot = (*iter).slot.wrapping_add(1);
        }

        (*iter).p = core::ptr::null_mut();

        // Ensure we see any new tables.
        rust_helper_rht_smp_rmb();

        (*iter).walker.tbl = tbl_future_rcu(tbl, ht);
        if !(*iter).walker.tbl.is_null() {
            (*iter).slot = 0;
            (*iter).skip = 0;
            return rust_helper_ERR_PTR(-(bindings::EAGAIN as c_long));
        } else {
            (*iter).end_of_table = true;
        }

        core::ptr::null_mut()
    }
}

/// upstream `rhashtable_walk_next` — advance walk, driving rehash migration forward.
#[no_mangle]
pub unsafe extern "C" fn rhashtable_walk_next(iter: *mut bindings::rhashtable_iter) -> *mut c_void {
    unsafe {
        let mut list: *mut bindings::rhlist_head = (*iter).list;
        let ht = (*iter).ht;
        let mut p: *mut bindings::rhash_head = (*iter).p;
        let rhlist = (*ht).rhlist;

        if !p.is_null() {
            let mut advance_chain = true;
            if rhlist {
                list = rhlist_next_plain_rcu(list);
                if !list.is_null() {
                    advance_chain = false;
                }
            }
            if advance_chain {
                p = chain_next_plain_rcu(p);
                list = rhlist_of(p);
            }
            if !rht_is_a_nulls(p) {
                (*iter).skip = (*iter).skip.wrapping_add(1);
                (*iter).p = p;
                (*iter).list = list;
                return rht_obj(ht, if rhlist { core::ptr::addr_of_mut!((*list).rhead) } else { p });
            }

            // At the end of this slot, switch to next one and then find next
            // entry from that point.
            (*iter).skip = 0;
            (*iter).slot = (*iter).slot.wrapping_add(1);
        }

        __rhashtable_walk_find_next(iter)
    }
}

/// upstream `rhashtable_walk_peek` — return current object without advancing.
#[no_mangle]
pub unsafe extern "C" fn rhashtable_walk_peek(iter: *mut bindings::rhashtable_iter) -> *mut c_void {
    unsafe {
        let list: *mut bindings::rhlist_head = (*iter).list;
        let ht = (*iter).ht;
        let p: *mut bindings::rhash_head = (*iter).p;

        if !p.is_null() {
            return rht_obj(ht, if (*ht).rhlist { core::ptr::addr_of_mut!((*list).rhead) } else { p });
        }

        // No object found in current iter, find next one in the table.
        if (*iter).skip != 0 {
            (*iter).skip = (*iter).skip.wrapping_sub(1);
        }

        __rhashtable_walk_find_next(iter)
    }
}

/// RCU-free callback, exact replication of upstream `bucket_table_free_rcu`:
/// container_of inversion on the opaque table's rcu member offset.
#[no_mangle]
pub unsafe extern "C" fn bucket_table_free_rcu(head: *mut c_void) {
    unsafe {
        let tbl = (head as *mut u8).sub(rust_helper_rht_tbl_off_rcu()) as *mut bindings::bucket_table;
        bucket_table_free(tbl);
    }
}

/// upstream `rhashtable_walk_stop` — publish walker removal with RCU-synced table handoff.
#[no_mangle]
pub unsafe extern "C" fn rhashtable_walk_stop(iter: *mut bindings::rhashtable_iter) {
    unsafe {
        let tbl = (*iter).walker.tbl;

        if !tbl.is_null() {
            let ht = (*iter).ht;

            rust_helper_spin_lock(&mut (*ht).lock);
            if rust_helper_rht_rcu_head_after_call_rcu(
                rust_helper_rht_tbl_rcu_head(tbl),
                bucket_table_free_rcu as *mut c_void,
            ) {
                // This bucket table is being freed, don't re-link it.
                (*iter).walker.tbl = core::ptr::null_mut();
            } else {
                rust_helper_rht_tbl_walker_add(
                    tbl,
                    &mut (*iter).walker.list as *mut bindings::list_head as *mut c_void,
                );
            }
            rust_helper_spin_unlock(&mut (*ht).lock);
        }

        rust_helper_rcu_read_unlock();
    }
}

// ---------------------------------------------------------------------------
// Initialization / destruction
// ---------------------------------------------------------------------------

unsafe fn rounded_hashtable_size(params: *const bindings::rhashtable_params) -> usize {
    unsafe {
        // nelem_hint/min_size are u16; upstream arithmetic promotes to int for
        // `nelem_hint * 4 / 3` (no overflow possible) and roundup_pow_of_two
        // computes in unsigned long.
        if (*params).nelem_hint != 0 {
            let scaled = (((*params).nelem_hint as c_int) * 4 / 3) as c_ulong;
            let rounded = rust_helper_rht_roundup_pow_of_two(scaled);
            if rounded > (*params).min_size as c_ulong {
                rounded as usize
            } else {
                (*params).min_size as usize
            }
        } else {
            if (HASH_DEFAULT_SIZE as c_ulong) > (*params).min_size as c_ulong {
                HASH_DEFAULT_SIZE
            } else {
                (*params).min_size as usize
            }
        }
    }
}

/// Exact pass-through wrapper upstream installs for u32-aligned keys.
unsafe extern "C" fn rhashtable_jhash2(key: *const c_void, length: c_uint, seed: c_uint) -> c_uint {
    unsafe { rust_helper_rht_jhash2(key, length, seed) }
}

/// Mirror of upstream's `ht->p.hashfn = jhash`: upstream takes the address of
/// its compilation unit's local copy of the header-inline jhash; jhash is
/// inline-only in 7.3.7 (no linkable global), so we store this wrapper whose
/// hash output is bit-identical via the C helper.
unsafe extern "C" fn rhashtable_jhash(key: *const c_void, length: c_uint, seed: c_uint) -> c_uint {
    unsafe { rust_helper_rht_jhash(key, length, seed) }
}

/// upstream `__rhashtable_init_noprof` — table construction with exact upstream parameter validation.
#[no_mangle]
pub unsafe extern "C" fn __rhashtable_init_noprof(
    ht: *mut bindings::rhashtable,
    params: *const bindings::rhashtable_params,
    key: *mut bindings::lock_class_key,
) -> c_int {
    unsafe {
        if (((*params).key_len == 0) && (*params).obj_hashfn.is_none())
            || ((*params).obj_hashfn.is_some() && (*params).obj_cmpfn.is_none())
        {
            return -(bindings::EINVAL as c_int);
        }

        ptr::write_bytes(ht as *mut u8, 0, core::mem::size_of::<bindings::rhashtable>());
        rust_helper_rht_mutex_init_with_key(&mut (*ht).mutex, key);
        bindings::__spin_lock_init(&mut (*ht).lock, b"&ht->lock\0".as_ptr().cast(), kernel::static_lock_class!().as_ptr());
        ptr::copy_nonoverlapping(
            params as *const u8,
            &mut (*ht).p as *mut bindings::rhashtable_params as *mut u8,
            core::mem::size_of::<bindings::rhashtable_params>(),
        );

        rust_helper_rht_alloc_tag_record(ht);

        if (*params).min_size != 0 {
            // roundup computes in unsigned long; assignment truncates to u16 exactly.
            (*ht).p.min_size = rust_helper_rht_roundup_pow_of_two((*params).min_size as c_ulong) as u16;
        }

        // Cap total entries at 2^31 to avoid nelems overflow.
        (*ht).max_elems = 1u32 << 31;

        if (*params).max_size != 0 {
            (*ht).p.max_size = rust_helper_rht_rounddown_pow_of_two((*params).max_size as c_ulong) as c_uint;
            if (*ht).p.max_size < (*ht).max_elems / 2 {
                (*ht).max_elems = (*ht).p.max_size.wrapping_mul(2);
            }
        }

        // max_t(u16, ht->p.min_size, HASH_MIN_SIZE)
        if ((*ht).p.min_size as u16) < (HASH_MIN_SIZE as u16) {
            (*ht).p.min_size = HASH_MIN_SIZE as u16;
        }

        let mut size = rounded_hashtable_size(&(*ht).p as *const bindings::rhashtable_params);

        (*ht).key_len = (*ht).p.key_len as c_uint;
        if (*params).hashfn.is_none() {
            (*ht).p.hashfn = Some(rhashtable_jhash);

            if ((*ht).key_len & ((core::mem::size_of::<u32>() as c_uint).wrapping_sub(1))) == 0 {
                (*ht).key_len /= core::mem::size_of::<u32>() as c_uint;
                (*ht).p.hashfn = Some(rhashtable_jhash2);
            }
        }

        // Guaranteed initial allocation: retry at minimum size with __GFP_NOFAIL.
        let mut tbl = bucket_table_alloc(ht, size, bindings::GFP_KERNEL as bindings::gfp_t);
        if tbl.is_null() {
            size = if ((*ht).p.min_size as u16) > (HASH_MIN_SIZE as u16) {
                (*ht).p.min_size as usize
            } else {
                HASH_MIN_SIZE as usize
            };
            tbl = bucket_table_alloc(
                ht,
                size,
                ((bindings::GFP_KERNEL as u32) | (1u32 << (bindings::___GFP_NOFAIL_BIT as u32))) as bindings::gfp_t,
            );
        }

        rust_helper_atomic_set(&mut (*ht).nelems, 0);

        rust_helper_rht_rcu_init_pointer(rust_helper_rht_ht_tbl_slot(ht), tbl as *mut c_void);

        rust_helper_rht_init_work(&mut (*ht).run_work, rht_deferred_worker as *mut c_void);
        rust_helper_rht_init_irq_work(&mut (*ht).run_irq_work, rht_deferred_irq_work as *mut c_void);

        0
    }
}

/// upstream `__rhltable_init_noprof` — rhlist variant construction.
#[no_mangle]
pub unsafe extern "C" fn __rhltable_init_noprof(
    hlt: *mut bindings::rhltable,
    params: *const bindings::rhashtable_params,
    key: *mut bindings::lock_class_key,
) -> c_int {
    unsafe {
        let err = __rhashtable_init_noprof(&mut (*hlt).ht, params, key);
        (*hlt).ht.rhlist = true;
        err
    }
}

unsafe fn rhashtable_free_one(
    ht: *mut bindings::rhashtable,
    obj: *mut bindings::rhash_head,
    free_fn: unsafe extern "C" fn(*mut c_void, *mut c_void),
    arg: *mut c_void,
) {
    unsafe {
        if !(*ht).rhlist {
            free_fn(rht_obj(ht, obj), arg);
            return;
        }

        let mut list = rhlist_of(obj);
        loop {
            // First iteration cur == obj by container_of identity (upstream
            // assigns obj = &list->rhead unconditionally).
            let cur = core::ptr::addr_of_mut!((*list).rhead);
            list = rust_helper_rht_rcu_dereference_raw(
                core::ptr::addr_of_mut!((*list).next) as *mut c_void,
            ) as *mut bindings::rhlist_head;
            free_fn(rht_obj(ht, cur), arg);
            if list.is_null() {
                break;
            }
        }
    }
}

/// upstream `rhashtable_free_and_destroy` — destroy with per-object free callback.
#[no_mangle]
pub unsafe extern "C" fn rhashtable_free_and_destroy(
    ht: *mut bindings::rhashtable,
    free_fn: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    arg: *mut c_void,
) {
    unsafe {
        rust_helper_rht_irq_work_sync(&mut (*ht).run_irq_work);
        rust_helper_rht_cancel_work_sync(&mut (*ht).run_work);

        // Do NOT take ht->mutex here: the rehash worker establishes
        // ht->mutex -> fs_reclaim via GFP_KERNEL bucket allocation under the
        // mutex; callers on the reclaim path would otherwise close a circular
        // dependency fs_reclaim -> ht->mutex. See upstream comment.
        let mut tbl = rust_helper_rht_rcu_dereference_raw(rust_helper_rht_ht_tbl_slot(ht))
            as *mut bindings::bucket_table;
        loop {
            if let Some(free_cb) = free_fn {
                let mut i: c_uint = 0;
                while i < rust_helper_rht_tbl_size(tbl) {
                    rust_helper_rht_cond_resched();

                    let mut pos = rht_ptr_exclusive(rht_bucket(tbl, i));
                    let mut next = if !rht_is_a_nulls(pos) {
                        rust_helper_rht_rcu_dereference_raw(
                            core::ptr::addr_of_mut!((*pos).next) as *mut c_void,
                        ) as *mut bindings::rhash_head
                    } else {
                        core::ptr::null_mut()
                    };

                    while !rht_is_a_nulls(pos) {
                        rhashtable_free_one(ht, pos, free_cb, arg);
                        pos = next;
                        next = if !rht_is_a_nulls(pos) {
                            rust_helper_rht_rcu_dereference_raw(
                                core::ptr::addr_of_mut!((*pos).next) as *mut c_void,
                            ) as *mut bindings::rhash_head
                        } else {
                            core::ptr::null_mut()
                        };
                    }

                    i = i.wrapping_add(1);
                }
            }

            let next_tbl = rust_helper_rht_rcu_dereference_raw(rust_helper_rht_tbl_future_slot(tbl))
                as *mut bindings::bucket_table;
            bucket_table_free(tbl);
            if next_tbl.is_null() {
                break;
            }
            tbl = next_tbl;
        }
    }
}

/// upstream `rhashtable_destroy` — free all bucket tables and reinitialize.
#[no_mangle]
pub unsafe extern "C" fn rhashtable_destroy(ht: *mut bindings::rhashtable) {
    unsafe {
        rhashtable_free_and_destroy(ht, None, core::ptr::null_mut());
    }
}

// ---------------------------------------------------------------------------
// Nested-bucket exported indexing family
// ---------------------------------------------------------------------------

/// upstream `__rht_bucket_nested` — nested-table bucket dereference.
#[no_mangle]
pub unsafe extern "C" fn __rht_bucket_nested(
    tbl: *const bindings::bucket_table,
    hash: c_uint,
) -> *mut c_void {
    unsafe {
        let shift = nested_shift();
        let nest = rust_helper_rht_tbl_nest(tbl);
        let mut index = hash & ((1u32 << nest).wrapping_sub(1));
        let mut size = rust_helper_rht_tbl_size(tbl) >> nest;
        let mut subhash = hash;

        let mut ntbl = nested_table_top(tbl);
        ntbl = rust_helper_rht_dereference_bucket_rcu(
            core::ptr::addr_of_mut!((*(ntbl.add(index as usize))).table) as *mut c_void,
            tbl as *mut bindings::bucket_table,
            hash,
        ) as *mut NestedTable;
        subhash >>= nest;

        while !ntbl.is_null() && size > (1u32 << shift) {
            index = subhash & ((1u32 << shift).wrapping_sub(1));
            ntbl = rust_helper_rht_dereference_bucket_rcu(
                core::ptr::addr_of_mut!((*(ntbl.add(index as usize))).table) as *mut c_void,
                tbl as *mut bindings::bucket_table,
                hash,
            ) as *mut NestedTable;
            size >>= shift;
            subhash >>= shift;
        }

        if ntbl.is_null() {
            return core::ptr::null_mut();
        }

        core::ptr::addr_of_mut!((*(ntbl.add(subhash as usize))).bucket) as *mut c_void
    }
}

// Fallback slot backing storage for `rht_bucket_nested`. Upstream uses a
// function-local static initialized with INIT_RHT_NULLS_HEAD (a NULL store)
// on first use. Because the static is zero-initialized and the initializer
// only ever writes NULL, the initialization is a semantic no-op; the value
// is never written again. What matters is that the ADDRESS of this storage
// is stable and the slot reads as NULL (end-of-chain) forever.
static mut RHT_RHNULL_STORAGE: *mut c_void = core::ptr::null_mut();

/// upstream `rht_bucket_nested` — nested bucket accessor wrapper.
#[no_mangle]
pub unsafe extern "C" fn rht_bucket_nested(
    tbl: *const bindings::bucket_table,
    hash: c_uint,
) -> *mut c_void {
    unsafe {
        let r = __rht_bucket_nested(tbl, hash);
        if !r.is_null() {
            r
        } else {
            &raw mut RHT_RHNULL_STORAGE as *mut c_void
        }
    }
}

/// upstream `rht_bucket_nested_insert` — insert into nested sub-table bucket.
#[no_mangle]
pub unsafe extern "C" fn rht_bucket_nested_insert(
    ht: *mut bindings::rhashtable,
    tbl: *mut bindings::bucket_table,
    hash: c_uint,
) -> *mut c_void {
    unsafe {
        let shift = nested_shift();
        let nest = rust_helper_rht_tbl_nest(tbl);
        let mut index = hash & ((1u32 << nest).wrapping_sub(1));
        let mut size = rust_helper_rht_tbl_size(tbl) >> nest;
        let mut hash = hash;

        let mut ntbl = nested_table_top(tbl);
        hash >>= nest;
        ntbl = nested_table_alloc(
            ht,
            core::ptr::addr_of_mut!((*(ntbl.add(index as usize))).table) as *mut c_void,
            size <= (1u32 << shift),
        );

        while !ntbl.is_null() && size > (1u32 << shift) {
            index = hash & ((1u32 << shift).wrapping_sub(1));
            size >>= shift;
            hash >>= shift;
            ntbl = nested_table_alloc(
                ht,
                core::ptr::addr_of_mut!((*(ntbl.add(index as usize))).table) as *mut c_void,
                size <= (1u32 << shift),
            );
        }

        if ntbl.is_null() {
            return core::ptr::null_mut();
        }

        core::ptr::addr_of_mut!((*(ntbl.add(hash as usize))).bucket) as *mut c_void
    }
}

// ---------------------------------------------------------------------------
// Export matrix: 15 unconditional EXPORT_SYMBOL_GPL plus 2 conditional on
// CONFIG_PROVE_LOCKING — exactly matching upstream.
// ---------------------------------------------------------------------------
#[cfg(CONFIG_PROVE_LOCKING = "y")]
kernel::export_c_symbol_gpl!(lockdep_rht_mutex_is_held);
#[cfg(CONFIG_PROVE_LOCKING = "y")]
kernel::export_c_symbol_gpl!(lockdep_rht_bucket_is_held);
kernel::export_c_symbol_gpl!(rhashtable_insert_slow);
kernel::export_c_symbol_gpl!(rhashtable_next_key);
kernel::export_c_symbol_gpl!(rhashtable_walk_enter);
kernel::export_c_symbol_gpl!(rhashtable_walk_exit);
kernel::export_c_symbol_gpl!(rhashtable_walk_start_check);
kernel::export_c_symbol_gpl!(rhashtable_walk_next);
kernel::export_c_symbol_gpl!(rhashtable_walk_peek);
kernel::export_c_symbol_gpl!(rhashtable_walk_stop);

// ---------------------------------------------------------------------------
// Embedded KUnit smoke tests. The authoritative stress validation is upstream
// lib/test_rhashtable.c (threaded insert/lookup/remove/walk); these tests cover
// the Rust-implemented machinery that the harness exercises only indirectly:
// the nulls-marker encoding, insert_slow insertion, the walk engine, next_key,
// duplicate rejection, and teardown paths.
// ---------------------------------------------------------------------------

#[kunit_tests(rhashtable_rust)]
mod tests {
    use super::*;

    #[repr(C)]
        pub(crate) struct TestObj {
            pub value: c_int,
            pub node: bindings::rhash_head,
        }

        pub(crate) unsafe fn init_test_table(ht: *mut bindings::rhashtable) -> c_int {
            unsafe {
                let mut params: bindings::rhashtable_params = core::mem::zeroed();
                params.head_offset = core::mem::offset_of!(TestObj, node) as u16;
                params.key_offset = core::mem::offset_of!(TestObj, value) as u16;
                params.key_len = core::mem::size_of::<c_int>() as u16;
                let mut key: bindings::lock_class_key = core::mem::zeroed();
                __rhashtable_init_noprof(ht, &params, &mut key)
            }
        }

    #[test]
    fn nulls_marker_encoding_exact() {
        // NULLS_MARKER(v) = 1 | (v << 1) applied to (ptr >> 1); for aligned
        // bucket addresses this degenerates to ptr | 1.
        assert_eq!(rht_nulls_marker(0x1000), 0x1001);
        assert_eq!(rht_nulls_marker(0x0), 1);
        assert!(rht_is_a_nulls(0x1001 as *mut bindings::rhash_head));
        assert!(!rht_is_a_nulls(0x1002 as *mut bindings::rhash_head));
        assert!(!rht_is_a_nulls(core::ptr::null_mut()));
    }

    #[test]
    fn rht_ptr_decodes_null_to_marker() {
        // A NULL bucket slot decodes to RHT_NULLS_MARKER(bkt); a live pointer
        // with the lock bit set decodes with bit 0 cleared.
        let bkt = 0x2000usize as *mut c_void;
        let decoded = __rht_ptr(core::ptr::null_mut(), bkt);
        assert_eq!(decoded as usize, 0x2001);
        let live = 0x4001usize as *mut c_void; // lock bit set
        let decoded = __rht_ptr(live, bkt);
        assert_eq!(decoded as usize, 0x4000);
    }

    #[test]
    fn init_and_destroy_roundtrip() {
        let mut ht: bindings::rhashtable = unsafe { core::mem::zeroed() };
        let rc = unsafe { init_test_table(&mut ht) };
        assert_eq!(rc, 0);
        assert!(!unsafe { rust_helper_rht_rcu_access_pointer(rust_helper_rht_ht_tbl_slot(&mut ht)) }.is_null());
        unsafe { rhashtable_destroy(&mut ht) };
    }

    #[test]
    fn insert_slow_duplicate_rejected() {
        let mut ht: bindings::rhashtable = unsafe { core::mem::zeroed() };
        assert_eq!(unsafe { init_test_table(&mut ht) }, 0);

        let mut obj: TestObj = unsafe { core::mem::zeroed() };
        obj.value = 42;
        let key = core::ptr::addr_of!(obj.value) as *const c_void;
        let node = core::ptr::addr_of_mut!(obj.node);

        let first = unsafe { rhashtable_insert_slow(&mut ht, key, node) };
        assert!(first.is_null());

        let mut dup: TestObj = unsafe { core::mem::zeroed() };
        dup.value = 42;
        let dup_node = core::ptr::addr_of_mut!(dup.node);
        // insert_slow duplicate semantics (unique-key table): returns the
        // pointer to the EXISTING object, not an error — the -EEXIST
        // conversion happens in the header-inline insert_fast wrapper.
        let second = unsafe { rhashtable_insert_slow(&mut ht, key, dup_node) };
        assert!(!second.is_null());
        assert!(!unsafe { rust_helper_IS_ERR(second) });
        assert_eq!(second as usize, core::ptr::addr_of!(obj) as usize);

        unsafe { rhashtable_free_and_destroy(&mut ht, None, core::ptr::null_mut()) };
    }

    #[test]
    fn insert_walk_finds_all_objects() {
        let mut ht: bindings::rhashtable = unsafe { core::mem::zeroed() };
        assert_eq!(unsafe { init_test_table(&mut ht) }, 0);

        let mut objs: [TestObj; 5] = unsafe { core::mem::zeroed() };
        let values = [10i32, 20, 30, 40, 50];
        for (i, v) in values.iter().enumerate() {
            objs[i].value = *v as c_int;
            let key = core::ptr::addr_of!(objs[i].value) as *const c_void;
            let node = core::ptr::addr_of_mut!(objs[i].node);
            let rc = unsafe { rhashtable_insert_slow(&mut ht, key, node) };
            assert!(rc.is_null());
        }

        // Walk the table and collect values, exact upstream protocol:
        // enter -> start (retry -EAGAIN) -> walk_next loop -> stop -> exit.
        let mut iter: bindings::rhashtable_iter = unsafe { core::mem::zeroed() };
        let mut seen = [false; 5];
        let mut count = 0usize;
        unsafe { rhashtable_walk_enter(&mut ht, &mut iter) };
        // Upstream rhashtable_walk_start() inline calls walk_start_check exactly
        // once and discards the result: -EAGAIN is advisory (possible duplicates),
        // and each invocation takes the RCU read lock — retrying would unbalance it.
        let _start_rc = unsafe { rhashtable_walk_start_check(&mut iter) };
        let mut steps = 0;
        loop {
            let cur = unsafe { rhashtable_walk_next(&mut iter) };
            if cur.is_null() {
                break;
            }
            if unsafe { rust_helper_IS_ERR(cur) } {
                assert_eq!(unsafe { rust_helper_PTR_ERR(cur) }, -(bindings::EAGAIN as c_long));
                steps += 1;
                if steps > 256 { break; }
                continue;
            }
            let val = unsafe { *(cur as *const c_int) };
            for (i, v) in values.iter().enumerate() {
                if val == *v as c_int {
                    seen[i] = true;
                    count += 1;
                }
            }
            steps += 1;
            if steps > 256 { break; }
        }
        unsafe { rhashtable_walk_stop(&mut iter) };
        unsafe { rhashtable_walk_exit(&mut iter) };

        assert_eq!(count, 5);
        assert!(seen.iter().all(|&s| s));

        unsafe { rhashtable_free_and_destroy(&mut ht, None, core::ptr::null_mut()) };
    }

    #[test]
    fn next_key_iterates_all_objects() {
        let mut ht: bindings::rhashtable = unsafe { core::mem::zeroed() };
        assert_eq!(unsafe { init_test_table(&mut ht) }, 0);

        let mut objs: [TestObj; 4] = unsafe { core::mem::zeroed() };
        let values = [7i32, 21, 35, 99];
        for (i, v) in values.iter().enumerate() {
            objs[i].value = *v as c_int;
            let key = core::ptr::addr_of!(objs[i].value) as *const c_void;
            let node = core::ptr::addr_of_mut!(objs[i].node);
            assert!(unsafe { rhashtable_insert_slow(&mut ht, key, node) }.is_null());
        }

        unsafe { rust_helper_rcu_read_lock() };
        let mut seen = [false; 4];
        let mut count = 0usize;
        let mut cur = unsafe { rhashtable_next_key(&mut ht, core::ptr::null()) };
        let mut steps = 0;
        while !cur.is_null() && steps < 64 {
            assert!(!unsafe { rust_helper_IS_ERR(cur) });
            let val = unsafe { *(cur as *const c_int) };
            for (i, v) in values.iter().enumerate() {
                if val == *v as c_int && !seen[i] {
                    seen[i] = true;
                    count += 1;
                }
            }
            cur = unsafe { rhashtable_next_key(&mut ht, cur as *const c_void) };
            steps += 1;
        }
        unsafe { rust_helper_rcu_read_unlock() };

        assert_eq!(count, 4);
        assert!(seen.iter().all(|&s| s));

        unsafe { rhashtable_free_and_destroy(&mut ht, None, core::ptr::null_mut()) };
    }
}

kernel::export_c_symbol_gpl!(__rhashtable_init_noprof);
kernel::export_c_symbol_gpl!(__rhltable_init_noprof);
kernel::export_c_symbol_gpl!(rhashtable_free_and_destroy);
kernel::export_c_symbol_gpl!(rhashtable_destroy);
kernel::export_c_symbol_gpl!(__rht_bucket_nested);
kernel::export_c_symbol_gpl!(rht_bucket_nested);
kernel::export_c_symbol_gpl!(rht_bucket_nested_insert);

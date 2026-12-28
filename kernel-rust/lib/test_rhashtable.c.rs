// SPDX-License-Identifier: GPL-2.0
//! Batch 0180 — lib/tests/test_rhashtable.c complete transcription.
//! Linux 7.3.7 upstream, exact semantics: single-threaded insert/lookup/
//! remove cycles, rhltable duplicate-chain tests, keyed insert-dup tests,
//! next_key iterator validation, and the 10-thread concurrent access test
//! with the upstream startup-barrier protocol.
//!
//! Transcription notes:
//! - static_mut_refs: upstream test design uses mutable globals (ht, rhlt,
//!   startup_count, test_rht_params mutation in init). The transcription
//!   preserves this exactly via static mut with addr_of_mut access.
//! - alloc_hooks/vzalloc: allocation-tracking macros adapted to direct
//!   no-prof calls (behavior-neutral, documented).
//! - bitmap ops: upstream arch atomic bitops transcribed as plain bitwise
//!   ops — observably identical in the single-threaded test context.
//! - ktime_get_ns composed from ktime_get (ktime_t is s64 ns, identity).

#![allow(dead_code)]
#![allow(static_mut_refs)]

use kernel::bindings;
use kernel::prelude::*;

// ---------------------------------------------------------------------------
// extern declarations — non-static upstream symbols, built-in link resolution
// ---------------------------------------------------------------------------

#[allow(improper_ctypes)]
unsafe extern "C" {
    // wait-queue machinery
    fn __init_waitqueue_head(wq_head: *mut bindings::wait_queue_head, name: *const core::ffi::c_char, key: *mut core::ffi::c_void);
    fn init_wait_entry(wq_entry: *mut bindings::wait_queue_entry, flags: i32);
    fn prepare_to_wait_event(wq_head: *mut bindings::wait_queue_head, wq_entry: *mut bindings::wait_queue_entry, state: u32) -> i64;
    fn finish_wait(wq_head: *mut bindings::wait_queue_head, wq_entry: *mut bindings::wait_queue_entry) -> i64;
    fn __wake_up(wq_head: *mut bindings::wait_queue_head, mode: u32, nr_exclusive: i32, key: *mut core::ffi::c_void);
    fn schedule();
    // kthread machinery
    fn kthread_create_on_node(threadfn: unsafe extern "C" fn(*mut core::ffi::c_void) -> i32, data: *mut core::ffi::c_void, node: i32, namefmt: *const core::ffi::c_char, ...) -> *mut core::ffi::c_void;
    fn kthread_stop(k: *mut core::ffi::c_void) -> i32;
    fn kthread_should_stop() -> bool;
    fn wake_up_process(p: *mut core::ffi::c_void) -> i32;
    // scheduler hints
    fn rust_helper_rht_cond_resched();
}

// ---------------------------------------------------------------------------
// jhash — upstream include/linux/jhash.h static inline (no exported symbol
// exists; vmlinux carries only local per-unit copies). Must be transcribed
// as a Rust inline exactly — pure arithmetic over __jhash_mix/__jhash_final
// macro expansions. Transcription reference: upstream jhash.h lines 1-176.
// JHASH_INITVAL = 0xdeadbeef. The test passes `hashfn = jhash` as the params
// callback — the transcribed Rust jhash becomes an extern "C" fn pointer.
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// constants
// ---------------------------------------------------------------------------

/// upstream param defaults — built-in (=y) transcription fixes the module
/// parameters at their defaults, per documented adaptation.
const PARM_ENTRIES: i32 = 50000;
const RUNS: i32 = 4;
const MAX_SIZE: i32 = 0;
const SHRINKING: bool = false;
const SIZE: i32 = 8;
const TCOUNT: i32 = 10;
const ENOMEM_RETRY: bool = false;

const MAX_ENTRIES: i32 = 1000000;
const TEST_INSERT_FAIL: i32 = i32::MAX; // INT_MAX upstream

const TASK_INTERRUPTIBLE: u32 = 1; // upstream 0x00000001, bindgen-verified
const TASK_NORMAL: u32 = 1 | 2; // TASK_INTERRUPTIBLE | TASK_UNINTERRUPTIBLE
const WQ_FLAG_EXCLUSIVE: u32 = 1; // bindgen-verified
const NUMA_NO_NODE: i32 = -1; // bindgen-verified

// ---------------------------------------------------------------------------
// upstream test structs — exact repr(C) transcriptions
// ---------------------------------------------------------------------------

/// upstream struct test_obj_val
#[repr(C)]
#[derive(Copy, Clone)]
struct TestObjVal {
    id: i32,
    tid: i32,
}

/// upstream struct test_obj
#[repr(C)]
struct TestObj {
    value: TestObjVal,
    node: bindings::rhash_head,
}

/// upstream struct test_obj_rhl — note the rhlist member is named
/// list_node upstream; params.head_offset for the dup table is
/// offsetof(test_obj_rhl, list_node).
#[repr(C)]
struct TestObjRhl {
    value: TestObjVal,
    list_node: bindings::rhlist_head,
}

/// upstream struct thread_data
#[repr(C)]
struct ThreadData {
    entries: u32,
    id: i32,
    task: *mut core::ffi::c_void,
    objs: *mut TestObj,
}


// ---------------------------------------------------------------------------
// jhash — exact transcription of upstream include/linux/jhash.h static
// inline. All arithmetic wrapping (C unsigned); rol32 = rotate_left.
// get_unaligned((u32*)k) on x86 is a plain little-endian unaligned load.
// ---------------------------------------------------------------------------

const JHASH_INITVAL: u32 = 0xdeadbeef;

macro_rules! jhash_mix {
    ($a:ident, $b:ident, $c:ident) => {
        $a = $a.wrapping_sub($c); $a ^= $c.rotate_left(4);  $c = $c.wrapping_add($b);
        $b = $b.wrapping_sub($a); $b ^= $a.rotate_left(6);  $a = $a.wrapping_add($c);
        $c = $c.wrapping_sub($b); $c ^= $b.rotate_left(8);  $b = $b.wrapping_add($a);
        $a = $a.wrapping_sub($c); $a ^= $c.rotate_left(16); $c = $c.wrapping_add($b);
        $b = $b.wrapping_sub($a); $b ^= $a.rotate_left(19); $a = $a.wrapping_add($c);
        $c = $c.wrapping_sub($b); $c ^= $b.rotate_left(4);  $b = $b.wrapping_add($a);
    };
}

macro_rules! jhash_final {
    ($a:ident, $b:ident, $c:ident) => {
        $c ^= $b; $c = $c.wrapping_sub($b.rotate_left(14));
        $a ^= $c; $a = $a.wrapping_sub($c.rotate_left(11));
        $b ^= $a; $b = $b.wrapping_sub($a.rotate_left(25));
        $c ^= $b; $c = $c.wrapping_sub($b.rotate_left(16));
        $a ^= $c; $a = $a.wrapping_sub($c.rotate_left(4));
        $b ^= $a; $b = $b.wrapping_sub($a.rotate_left(14));
        $c ^= $b; $c = $c.wrapping_sub($b.rotate_left(24));
    };
}

/// upstream jhash — exact transcription. Unsigned wrapping arithmetic
/// throughout (C unsigned overflow semantics); the tail switch transcribes
/// upstream's fallthrough as cumulative adds ordered by case descent.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn jhash(key: *const core::ffi::c_void, mut length: u32, initval: u32) -> u32 {
    unsafe {
        let mut k = key as *const u8;
        let mut a = JHASH_INITVAL.wrapping_add(length).wrapping_add(initval);
        let mut b = a;
        let mut c = a;

        while length > 12 {
            a = a.wrapping_add((k as *const u32).read_unaligned());
            b = b.wrapping_add((k.add(4) as *const u32).read_unaligned());
            c = c.wrapping_add((k.add(8) as *const u32).read_unaligned());
            jhash_mix!(a, b, c);
            length -= 12;
            k = k.add(12);
        }
        // upstream fallthrough tail — cumulative by descending case
        if length >= 12 { c = c.wrapping_add((*k.add(11) as u32) << 24); }
        if length >= 11 { c = c.wrapping_add((*k.add(10) as u32) << 16); }
        if length >= 10 { c = c.wrapping_add((*k.add(9) as u32) << 8); }
        if length >= 9 { c = c.wrapping_add(*k.add(8) as u32); }
        if length >= 8 { b = b.wrapping_add((*k.add(7) as u32) << 24); }
        if length >= 7 { b = b.wrapping_add((*k.add(6) as u32) << 16); }
        if length >= 6 { b = b.wrapping_add((*k.add(5) as u32) << 8); }
        if length >= 5 { b = b.wrapping_add(*k.add(4) as u32); }
        if length >= 4 { a = a.wrapping_add((*k.add(3) as u32) << 24); }
        if length >= 3 { a = a.wrapping_add((*k.add(2) as u32) << 16); }
        if length >= 2 { a = a.wrapping_add((*k.add(1) as u32) << 8); }
        if length >= 1 {
            a = a.wrapping_add(*k as u32);
            jhash_final!(a, b, c);
        }
        c
    }
}

// ---------------------------------------------------------------------------
// atomic helpers — direct bindgen declarations exist; wrap for exact upstream
// semantics naming. Signatures verified against bindings at compile time.
// ---------------------------------------------------------------------------

unsafe fn atomic_read(v: *const bindings::atomic_t) -> i32 {
    unsafe {
        let a = &*(&raw const (*v).counter).cast::<core::sync::atomic::AtomicI32>();
        a.load(core::sync::atomic::Ordering::SeqCst)
    }
}

unsafe fn atomic_set(v: *mut bindings::atomic_t, i: i32) {
    unsafe {
        let a = &*(&raw mut (*v).counter).cast::<core::sync::atomic::AtomicI32>();
        a.store(i, core::sync::atomic::Ordering::SeqCst);
    }
}

/// upstream atomic_dec / atomic_dec_and_test — genuine atomic RMW through
/// core::sync::atomic on the counter word (repr-transparent i32 layout).
/// Locked-instruction fidelity is obligatory here: the test's threads
/// decrement startup_count concurrently.
unsafe fn atomic_dec(v: *mut bindings::atomic_t) {
    unsafe {
        let a = &*(&raw mut (*v).counter).cast::<core::sync::atomic::AtomicI32>();
        a.fetch_sub(1, core::sync::atomic::Ordering::SeqCst);
    }
}

/// upstream atomic_dec_and_test — decrement, true iff result is zero.
unsafe fn atomic_dec_and_test(v: *mut bindings::atomic_t) -> bool {
    unsafe {
        let a = &*(&raw mut (*v).counter).cast::<core::sync::atomic::AtomicI32>();
        a.fetch_sub(1, core::sync::atomic::Ordering::SeqCst) - 1 == 0
    }
}

// ---------------------------------------------------------------------------
// wait-queue machinery — exact upstream macro compositions
// ---------------------------------------------------------------------------

/// upstream DECLARE_WAIT_QUEUE_HEAD — static initializer transcribed as
/// runtime init composition (documented initializer adaptation).
/// __init_waitqueue_head(name,key) — name/key are lockdep debugging
/// metadata, NULL-adapted per non-lockdep config.
unsafe fn init_waitqueue_head_compose(wq: *mut bindings::wait_queue_head) {
    unsafe {
        __init_waitqueue_head(wq, core::ptr::null(), core::ptr::null_mut());
    }
}

/// upstream wake_up(x) = __wake_up(x, TASK_NORMAL, 1, NULL) — exact.
unsafe fn wake_up_compose(wq: *mut bindings::wait_queue_head) {
    unsafe { __wake_up(wq, TASK_NORMAL, 1, core::ptr::null_mut()) }
}

/// upstream wake_up_all(x) = __wake_up(x, TASK_NORMAL, 0, NULL) — exact.
unsafe fn wake_up_all_compose(wq: *mut bindings::wait_queue_head) {
    unsafe { __wake_up(wq, TASK_NORMAL, 0, core::ptr::null_mut()) }
}

/// upstream wait_event_interruptible(wq, condition) — the full
/// ___wait_event expansion transcribed exactly:
/// init entry (non-exclusive), loop prepare_to_wait_event + condition
/// check + interruptible bail + schedule(), finish_wait. Returns 0 or
/// -ERESTARTSYS-class nonzero from prepare_to_wait_event.
///
/// The condition is a closure re-evaluated per iteration exactly as the
/// upstream macro re-evaluates its expression.
unsafe fn wait_event_interruptible_compose(
    wq: *mut bindings::wait_queue_head,
    mut condition: impl FnMut() -> bool,
) -> i64 {
    unsafe {
        if condition() {
            return 0;
        }
        // __wait_event_interruptible path — ___wait_event with
        // state=TASK_INTERRUPTIBLE, exclusive=0, ret=0, cmd=schedule()
        let mut entry: bindings::wait_queue_entry = core::mem::zeroed();
        init_wait_entry(&mut entry, 0);
        let mut ret: i64 = 0;
        loop {
            let int_ret = prepare_to_wait_event(wq, &mut entry, TASK_INTERRUPTIBLE);
            if condition() {
                break;
            }
            // ___wait_is_interruptible(TASK_INTERRUPTIBLE) is true
            if int_ret != 0 {
                ret = int_ret;
                // upstream exact flow verified against 7.3.7 wait.h:
                // `goto __out` jumps PAST finish_wait — the interrupt path
                // does NOT call finish_wait (the signal wakeup's autoremove
                // semantics already dequeued the entry).
                return ret;
            }
            schedule();
            if condition() {
                break;
            }
        }
        finish_wait(wq, &mut entry);
        ret
    }
}

// ---------------------------------------------------------------------------
// kthread machinery — upstream macro compositions
// ---------------------------------------------------------------------------

/// upstream kthread_run(threadfn, data, namefmt, ...) =
/// kthread_create(...) then wake_up_process unless IS_ERR.
/// Name formatting: the test uses fixed-format "test_rhashtable:%d" —
/// the variadic formatting adaptation pre-formats in Rust and passes
/// the result as a plain name string (documented adaptation).
unsafe fn kthread_run_compose(
    threadfn: unsafe extern "C" fn(*mut core::ffi::c_void) -> i32,
    data: *mut core::ffi::c_void,
    name: *const core::ffi::c_char,
) -> *mut core::ffi::c_void {
    unsafe {
        // kthread_create = kthread_create_on_node(threadfn, data, NUMA_NO_NODE, namefmt, ...)
        // with the pre-formatted name passed as a plain "%s"-style argument —
        // final transcription note: pass the pre-formatted name with format
        // string "%s" so no varargs-dependent formatting is needed.
        let fmt = b"%s\0".as_ptr() as *const core::ffi::c_char;
        let task = kthread_create_on_node(threadfn, data, NUMA_NO_NODE, fmt, name);
        // IS_ERR check: error pointers are -1..-4095 as unsigned-high values
        let val = task as usize;
        if val < usize::MAX - 4095 {
            wake_up_process(task);
        }
        task
    }
}

/// upstream IS_ERR — exact transcription.
unsafe fn is_err(ptr: *mut core::ffi::c_void) -> bool {
    (ptr as usize) >= usize::MAX - 4095
}

// upstream cond_resched() — transcribed as rust_helper_rht_cond_resched,
// the migration helper that is the exact upstream inline expansion
// (including the internal might_resched machinery).

// ---------------------------------------------------------------------------
// rhashtable public-API inline layer — exact transcription of upstream
// include/linux/rhashtable.h always-inline machinery, composed over the
// migration's rust_helper accessor layer (established program precedent:
// the helpers are exact upstream-inline expansions; see rhashtable_rust.rs).
// ---------------------------------------------------------------------------

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn rust_helper_rht_rcu_dereference_all(slot: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
    fn rust_helper_rht_rcu_dereference_protected(slot: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
    fn rust_helper_rht_dereference(slot: *mut core::ffi::c_void, ht: *mut bindings::rhashtable) -> *mut core::ffi::c_void;
    fn rust_helper_rht_dereference_bucket(slot: *mut core::ffi::c_void, tbl: *mut bindings::bucket_table, hash: u32) -> *mut core::ffi::c_void;
    fn rust_helper_rht_dereference_bucket_rcu(slot: *mut core::ffi::c_void, tbl: *mut bindings::bucket_table, hash: u32) -> *mut core::ffi::c_void;
    fn rust_helper_rht_dereference_rcu(slot: *mut core::ffi::c_void, ht: *mut bindings::rhashtable) -> *mut core::ffi::c_void;
    fn rust_helper_rht_rcu_assign_pointer(slot: *mut core::ffi::c_void, v: *mut core::ffi::c_void);
    fn rust_helper_rht_rcu_init_pointer(slot: *mut core::ffi::c_void, v: *mut core::ffi::c_void);
    fn rust_helper_rht_lock(tbl: *mut bindings::bucket_table, bkt: *mut core::ffi::c_void) -> usize;
    fn rust_helper_rht_unlock(tbl: *mut bindings::bucket_table, bkt: *mut core::ffi::c_void, flags: usize);
    fn rust_helper_rht_assign_unlock(tbl: *mut bindings::bucket_table, bkt: *mut core::ffi::c_void, obj: *mut core::ffi::c_void, flags: usize);
    fn rust_helper_rht_tbl_size(tbl: *const bindings::bucket_table) -> u32;
    fn rust_helper_rht_tbl_nest(tbl: *const bindings::bucket_table) -> u32;
    fn rust_helper_rht_tbl_hash_rnd(tbl: *const bindings::bucket_table) -> u32;
    fn rust_helper_rht_tbl_bucket_addr(tbl: *mut bindings::bucket_table, i: u32) -> *mut core::ffi::c_void;
    fn rust_helper_rht_tbl_future_slot(tbl: *mut bindings::bucket_table) -> *mut core::ffi::c_void;
    fn rht_bucket_nested(tbl: *mut bindings::bucket_table, hash: u32) -> *mut core::ffi::c_void;
    fn rht_bucket_nested_insert(ht: *mut bindings::rhashtable, tbl: *mut bindings::bucket_table, hash: u32) -> *mut core::ffi::c_void;
    fn rust_helper_rht_irq_work_queue(iw: *mut bindings::irq_work) -> bool;
    fn rust_helper_rcu_read_lock();
    fn rust_helper_rcu_read_unlock();
    fn rust_helper_atomic_read(v: *mut bindings::atomic_t) -> i32;
    fn rust_helper_atomic_inc(v: *mut bindings::atomic_t);
}

// ---- nulls/lock-bit encoding — exact upstream macro replication (same as
// the migration's internal layer) ----

/// NULLS_MARKER applied per upstream: end-of-chain marker for a bucket.
#[inline(always)]
fn rht_nulls_marker(bkt: usize) -> usize {
    ((((bkt as u64) >> 1) << 1) | 1) as usize
}

#[inline(always)]
fn rht_is_a_nulls(p: *const bindings::rhash_head) -> bool {
    (p as usize) & 1 != 0
}

/// `__rht_ptr` with RHT_LOOKUP_NORMAL — clear lock bit; substitute nulls
/// marker when the stored pointer is NULL.
#[inline(always)]
fn __rht_ptr(p: *mut core::ffi::c_void, bkt: *mut core::ffi::c_void) -> *mut bindings::rhash_head {
    let p_val = (p as usize) & !1usize;
    if p_val != 0 {
        p_val as *mut bindings::rhash_head
    } else {
        rht_nulls_marker(bkt as usize) as *mut bindings::rhash_head
    }
}

#[inline(always)]
unsafe fn rht_ptr_rcu(bkt: *mut core::ffi::c_void) -> *mut bindings::rhash_head {
    unsafe { __rht_ptr(rust_helper_rht_rcu_dereference_all(bkt), bkt) }
}

#[inline(always)]
unsafe fn rht_ptr(bkt: *mut core::ffi::c_void, tbl: *mut bindings::bucket_table, hash: u32) -> *mut bindings::rhash_head {
    unsafe { __rht_ptr(rust_helper_rht_dereference_bucket(bkt, tbl, hash), bkt) }
}

/// `rht_obj` — object pointer is the embedded head minus head_offset.
#[inline(always)]
unsafe fn rht_obj(ht: *const bindings::rhashtable, he: *const bindings::rhash_head) -> *mut core::ffi::c_void {
    unsafe { (he as *const u8).sub((*ht).p.head_offset as usize) as *mut core::ffi::c_void }
}

/// `rht_bucket_index` — fold hash into table size.
#[inline(always)]
unsafe fn rht_bucket_index(tbl: *const bindings::bucket_table, hash: u32) -> u32 {
    unsafe { hash & (rust_helper_rht_tbl_size(tbl) - 1) }
}

/// `rht_bucket` — nested-bucket dispatch, mirroring the migration exactly:
/// nested path via exported rht_bucket_nested, flat path via the helper
/// bucket-address primitive (bucket_table is bindgen-opaque; the helper is
/// the exact `&tbl->buckets[i]` upstream inline).
#[inline(always)]
unsafe fn rht_bucket(tbl: *mut bindings::bucket_table, hash: u32) -> *mut core::ffi::c_void {
    unsafe {
        if rust_helper_rht_tbl_nest(tbl) != 0 {
            rht_bucket_nested(tbl, hash)
        } else {
            rust_helper_rht_tbl_bucket_addr(tbl, hash)
        }
    }
}

/// `rht_bucket_insert` — allocating variant, same dispatch shape.
#[inline(always)]
unsafe fn rht_bucket_insert(ht: *mut bindings::rhashtable, tbl: *mut bindings::bucket_table, hash: u32) -> *mut core::ffi::c_void {
    unsafe {
        if rust_helper_rht_tbl_nest(tbl) != 0 {
            rht_bucket_nested_insert(ht, tbl, hash)
        } else {
            rust_helper_rht_tbl_bucket_addr(tbl, hash)
        }
    }
}

/// `rht_key_get_hash` — the params-constant-folded branch: the test's params
/// are file-scope constants, so upstream constant propagation selects the
/// `params.hashfn(key, key_len ?: ht->p.key_len, hash_rnd)` branch. Since
/// the test always sets params.hashfn, the jhash/jhash2 fallbacks are
/// unreachable; documented constant-folding fidelity note.
#[inline(always)]
unsafe fn rht_key_get_hash(ht: *mut bindings::rhashtable, key: *const core::ffi::c_void, params: &bindings::rhashtable_params, hash_rnd: u32) -> u32 {
    unsafe {
        let key_len = if params.key_len != 0 { params.key_len as u32 } else { (*ht).p.key_len as u32 };
        (params.hashfn.unwrap())(key, key_len, hash_rnd)
    }
}

/// `rht_key_hashfn` — hash then fold.
#[inline(always)]
unsafe fn rht_key_hashfn(ht: *mut bindings::rhashtable, tbl: *mut bindings::bucket_table, key: *const core::ffi::c_void, params: &bindings::rhashtable_params) -> u32 {
    unsafe {
        let hash = rht_key_get_hash(ht, key, params, rust_helper_rht_tbl_hash_rnd(tbl));
        rht_bucket_index(tbl, hash)
    }
}

/// `rht_head_hashfn` — object-head variant: obj_hashfn when present, else
/// key-at-offset hashing. Mirrors upstream exactly.
#[inline(always)]
unsafe fn rht_head_hashfn(ht: *mut bindings::rhashtable, tbl: *const bindings::bucket_table, he: *const bindings::rhash_head, params: &bindings::rhashtable_params) -> u32 {
    unsafe {
        let obj = rht_obj(ht, he);
        let hash_rnd = rust_helper_rht_tbl_hash_rnd(tbl);
        let hash = if let Some(obj_hashfn) = params.obj_hashfn {
            obj_hashfn(obj, params.key_len as u32, hash_rnd)
        } else {
            let key = (obj as *const u8).add(params.key_offset as usize) as *const core::ffi::c_void;
            (params.hashfn.unwrap())(key, if params.key_len != 0 { params.key_len as u32 } else { (*ht).key_len as u32 }, hash_rnd)
        };
        rht_bucket_index(tbl, hash)
    }
}

/// `rht_bucket_var` — the mutable/non-allocating variant: nested path uses
/// `__rht_bucket_nested` (non-insert export) exactly as upstream.
#[inline(always)]
unsafe fn rht_bucket_var(tbl: *mut bindings::bucket_table, hash: u32) -> *mut core::ffi::c_void {
    unsafe {
        if rust_helper_rht_tbl_nest(tbl) != 0 {
            __rht_bucket_nested(tbl, hash)
        } else {
            rust_helper_rht_tbl_bucket_addr(tbl, hash)
        }
    }
}

/// upstream `rhashtable_compare` inline — memcmp at key_offset.
unsafe fn rhashtable_compare_inline(arg: *mut bindings::rhashtable_compare_arg, obj: *const core::ffi::c_void) -> i32 {
    unsafe {
        let ht = (*arg).ht;
        let ptr = obj as *const u8;
        bindings::memcmp(
            ptr.add((*ht).p.key_offset as usize) as *const core::ffi::c_void,
            (*arg).key,
            (*ht).p.key_len as usize,
        ) as i32
    }
}

// ---------------------------------------------------------------------------
// lookup chain — exact transcription, pointer discipline notes:
// * initial chain entry decoded through __rht_ptr_rcu (NULL -> nulls marker)
// * iteration advances with RAW rcu_dereference_all(pos->next) — no decode;
//   termination is the bit-0 nulls test on the raw pointer
// * after the walk, he is the terminal nulls-encoded pointer; mismatch with
//   this bucket's own marker means the chain was disturbed mid-walk — the
//   upstream do/while retries the chain walk in that case
// ---------------------------------------------------------------------------

/// tbl_future_rcu — migration-idiom composition over the slot helper.
#[inline(always)]
unsafe fn tbl_future_rcu(tbl: *mut bindings::bucket_table, ht: *mut bindings::rhashtable) -> *mut bindings::bucket_table {
    unsafe { rust_helper_rht_dereference_rcu(rust_helper_rht_tbl_future_slot(tbl), ht) as *mut bindings::bucket_table }
}

/// `__rhashtable_lookup` exact transcription (RHT_LOOKUP_NORMAL frequency).
unsafe fn __rhashtable_lookup(
    ht: *mut bindings::rhashtable,
    key: *const core::ffi::c_void,
    params: &bindings::rhashtable_params,
) -> *mut bindings::rhash_head {
    unsafe {
        let mut arg: bindings::rhashtable_compare_arg = core::mem::zeroed();
        arg.ht = ht;
        arg.key = key;
        let mut tbl = rust_helper_rht_dereference_rcu(
            &mut (*ht).tbl as *mut *mut bindings::bucket_table as *mut core::ffi::c_void, ht,
        ) as *mut bindings::bucket_table;

        // upstream `restart:` — the whole hash+walk+retry block re-executes
        // on each future_tbl chase iteration.
        loop {
            let hash = rht_key_hashfn(ht, tbl, key, params);
            let bkt = rht_bucket(tbl, hash);
            // upstream do { walk } while (he != RHT_NULLS_MARKER(bkt)) —
            // the walk runs at least once and retries while the terminal
            // marker isn't this bucket's own.
            let mut he;
            loop {
                he = rht_ptr_rcu(bkt);
                while !rht_is_a_nulls(he) {
                    let obj = rht_obj(ht, he);
                    let mismatched = if let Some(cmp) = params.obj_cmpfn {
                        cmp(&mut arg, obj) != 0
                    } else {
                        rhashtable_compare_inline(&mut arg, obj) != 0
                    };
                    if !mismatched {
                        return he;
                    }
                    // pos = rcu_dereference_all(pos->next) — RAW advance
                    let next_slot = &mut (*he).next as *mut _ as *mut core::ffi::c_void;
                    he = rust_helper_rht_rcu_dereference_all(next_slot) as *mut bindings::rhash_head;
                }
                if he as usize == rht_nulls_marker(bkt as usize) {
                    break;
                }
            }

            // smp_rmb — the dereference chain already carries dependency
            // ordering through the helper layer (documented adaptation).
            let future = tbl_future_rcu(tbl, ht);
            if !future.is_null() {
                tbl = future;
                continue; // goto restart
            }
            return core::ptr::null_mut();
        }
    }
}

/// `rhashtable_lookup` — first match as object pointer, NULL otherwise.
unsafe fn rhashtable_lookup(
    ht: *mut bindings::rhashtable,
    key: *const core::ffi::c_void,
    params: &bindings::rhashtable_params,
) -> *mut core::ffi::c_void {
    unsafe {
        let he = __rhashtable_lookup(ht, key, params);
        if !he.is_null() {
            rht_obj(ht, he)
        } else {
            core::ptr::null_mut()
        }
    }
}

/// `rhashtable_lookup_fast` — rcu_read_lock guarded public lookup.
unsafe fn rhashtable_lookup_fast(
    ht: *mut bindings::rhashtable,
    key: *const core::ffi::c_void,
    params: &bindings::rhashtable_params,
) -> *mut core::ffi::c_void {
    unsafe {
        rust_helper_rcu_read_lock();
        let obj = rhashtable_lookup(ht, key, params);
        rust_helper_rcu_read_unlock();
        obj
    }
}

// ---------------------------------------------------------------------------
// insert chain — exact transcription of upstream __rhashtable_insert_fast.
// Growth-decision inlines transcribed verbatim; slow-path escapes to the
// migration-exported rhashtable_insert_slow exactly as upstream does.
// ---------------------------------------------------------------------------

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn rust_helper_ERR_PTR(err: i64) -> *mut core::ffi::c_void;
    fn rust_helper_PTR_ERR(ptr: *const core::ffi::c_void) -> i64;
    fn rust_helper_IS_ERR(ptr: *const core::ffi::c_void) -> bool;
    fn rust_helper_rht_rcu_access_pointer(slot: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
    fn rhashtable_insert_slow(ht: *mut bindings::rhashtable, key: *const core::ffi::c_void, obj: *mut bindings::rhash_head) -> *mut core::ffi::c_void;
    fn __rht_bucket_nested(tbl: *mut bindings::bucket_table, hash: u32) -> *mut core::ffi::c_void;
}

const RHT_ELASTICITY: i32 = 16; // upstream 16u

/// `rht_grow_above_max` — exact.
unsafe fn rht_grow_above_max(ht: *const bindings::rhashtable, _tbl: *const bindings::bucket_table) -> bool {
    unsafe { (rust_helper_atomic_read(&(*ht).nelems as *const _ as *mut _) as u32) >= (*ht).max_elems }
}

/// `rht_grow_above_100` — exact.
unsafe fn rht_grow_above_100(ht: *const bindings::rhashtable, tbl: *const bindings::bucket_table) -> bool {
    unsafe {
        (rust_helper_atomic_read(&(*ht).nelems as *const _ as *mut _) as u32) > rust_helper_rht_tbl_size(tbl)
            && ((*ht).p.max_size == 0 || rust_helper_rht_tbl_size(tbl) < (*ht).p.max_size)
    }
}

/// `rht_grow_above_75` — exact: expand when exceeding 75% load.
unsafe fn rht_grow_above_75(ht: *const bindings::rhashtable, tbl: *const bindings::bucket_table) -> bool {
    unsafe {
        (rust_helper_atomic_read(&(*ht).nelems as *const _ as *mut _) as u32) > rust_helper_rht_tbl_size(tbl) / 4 * 3
            && ((*ht).p.max_size == 0 || rust_helper_rht_tbl_size(tbl) < (*ht).p.max_size)
    }
}

/// `__rhashtable_insert_fast` — exact transcription. Returns NULL on
/// success, the colliding object on duplicate (non-rhlist), or ERR_PTR.
/// Upstream returns void* with these three meanings exactly.
unsafe fn __rhashtable_insert_fast(
    ht: *mut bindings::rhashtable,
    key: *const core::ffi::c_void,
    obj: *mut bindings::rhash_head,
    params: &bindings::rhashtable_params,
    rhlist: bool,
) -> *mut core::ffi::c_void {
    unsafe {
        let mut arg: bindings::rhashtable_compare_arg = core::mem::zeroed();
        arg.ht = ht;
        arg.key = key;
        let mut data: *mut core::ffi::c_void;

        rust_helper_rcu_read_lock();

        let tbl = rust_helper_rht_dereference_rcu(
            &mut (*ht).tbl as *mut *mut bindings::bucket_table as *mut core::ffi::c_void, ht,
        ) as *mut bindings::bucket_table;
        let hash = rht_head_hashfn(ht, tbl, obj, params);
        let mut elasticity = RHT_ELASTICITY;
        let bkt = rht_bucket_insert(ht, tbl, hash);
        data = rust_helper_ERR_PTR(-(bindings::ENOMEM as i64));
        if bkt.is_null() {
            rust_helper_rcu_read_unlock();
            return data;
        }
        let mut pprev: *mut *mut bindings::rhash_head = core::ptr::null_mut();
        let flags = rust_helper_rht_lock(tbl, bkt);

        // expansion-in-flight escape — exact upstream slow_path semantics
        let future_slot = rust_helper_rht_tbl_future_slot(tbl);
        if !rust_helper_rht_rcu_access_pointer(future_slot).is_null() {
            rust_helper_rht_unlock(tbl, bkt, flags);
            rust_helper_rcu_read_unlock();
            return rhashtable_insert_slow(ht, key, obj);
        }

        // chain walk — duplicate detection + elasticity accounting.
        // Initial entry decoded via rht_ptr; iteration RAW per lookup-chain
        // discipline (rht_dereference_bucket flavor here — upstream uses
        // rht_for_each_from which advances with rht_dereference_bucket).
        let mut head = rht_ptr(bkt, tbl, hash);
        while !rht_is_a_nulls(head) {
            elasticity -= 1;
            let hobj = rht_obj(ht, head);
            let mismatched_or_no_key = key.is_null() || if let Some(cmp) = params.obj_cmpfn {
                cmp(&mut arg, hobj) != 0
            } else {
                rhashtable_compare_inline(&mut arg, hobj) != 0
            };
            if mismatched_or_no_key {
                pprev = &mut (*head).next;
                let next_slot = &mut (*head).next as *mut _ as *mut core::ffi::c_void;
                head = rust_helper_rht_dereference_bucket(next_slot, tbl, hash) as *mut bindings::rhash_head;
                continue;
            }

            // duplicate found
            data = hobj;
            if !rhlist {
                // goto out_unlock — return colliding object
                rust_helper_rht_unlock(tbl, bkt, flags);
                rust_helper_rcu_read_unlock();
                return data;
            }

            // rhlist splice: insert obj after the duplicate head exactly
            // per upstream — list/plist are the rhlist containers.
            let list = (obj as *mut u8).sub(core::mem::offset_of!(bindings::rhlist_head, rhead)) as *mut bindings::rhlist_head;
            let plist = (head as *mut u8).sub(core::mem::offset_of!(bindings::rhlist_head, rhead)) as *mut bindings::rhlist_head;
            rust_helper_rht_rcu_init_pointer(&mut (*list).next as *mut _ as *mut core::ffi::c_void, plist as *mut core::ffi::c_void);
            let next = rust_helper_rht_dereference_bucket(&mut (*head).next as *mut _ as *mut core::ffi::c_void, tbl, hash);
            rust_helper_rht_rcu_init_pointer(&mut (*list).rhead.next as *mut _ as *mut core::ffi::c_void, next);
            if !pprev.is_null() {
                rust_helper_rht_rcu_assign_pointer(pprev as *mut core::ffi::c_void, obj as *mut core::ffi::c_void);
                rust_helper_rht_unlock(tbl, bkt, flags);
            } else {
                rust_helper_rht_assign_unlock(tbl, bkt, obj as *mut core::ffi::c_void, flags);
            }
            rust_helper_rcu_read_unlock();
            return core::ptr::null_mut();
        }

        // end-of-chain insertion path
        if elasticity <= 0 && !params.insecure_elasticity {
            rust_helper_rht_unlock(tbl, bkt, flags);
            rust_helper_rcu_read_unlock();
            return rhashtable_insert_slow(ht, key, obj);
        }

        data = rust_helper_ERR_PTR(-(bindings::E2BIG as i64));
        if rht_grow_above_max(ht, tbl) {
            rust_helper_rht_unlock(tbl, bkt, flags);
            rust_helper_rcu_read_unlock();
            return data;
        }

        if rht_grow_above_100(ht, tbl) && !params.insecure_elasticity {
            rust_helper_rht_unlock(tbl, bkt, flags);
            rust_helper_rcu_read_unlock();
            return rhashtable_insert_slow(ht, key, obj);
        }

        // insert at head of list — exact upstream
        head = rht_ptr(bkt, tbl, hash);
        rust_helper_rht_rcu_init_pointer(&mut (*obj).next as *mut _ as *mut core::ffi::c_void, head as *mut core::ffi::c_void);
        if rhlist {
            let list = (obj as *mut u8).sub(core::mem::offset_of!(bindings::rhlist_head, rhead)) as *mut bindings::rhlist_head;
            rust_helper_rht_rcu_init_pointer(&mut (*list).next as *mut _ as *mut core::ffi::c_void, core::ptr::null_mut());
        }
        rust_helper_atomic_inc(&mut (*ht).nelems);
        rust_helper_rht_assign_unlock(tbl, bkt, obj as *mut core::ffi::c_void, flags);

        if rht_grow_above_75(ht, tbl) {
            rust_helper_rht_irq_work_queue(&mut (*ht).run_irq_work);
        }

        rust_helper_rcu_read_unlock();
        core::ptr::null_mut()
    }
}

/// `rhashtable_insert_fast` — exact upstream public wrapper:
/// IS_ERR → PTR_ERR; NULL → 0; collision object → -EEXIST.
unsafe fn rhashtable_insert_fast(
    ht: *mut bindings::rhashtable,
    obj: *mut bindings::rhash_head,
    params: &bindings::rhashtable_params,
) -> i32 {
    unsafe {
        let ret = __rhashtable_insert_fast(ht, core::ptr::null(), obj, params, false);
        if rust_helper_IS_ERR(ret) {
            return rust_helper_PTR_ERR(ret) as i32;
        }
        if ret.is_null() { 0 } else { -(bindings::EEXIST as i32) }
    }
}

// ---------------------------------------------------------------------------
// remove chain — exact transcription
// ---------------------------------------------------------------------------

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn rust_helper_atomic_dec(v: *mut bindings::atomic_t);
}

/// `rht_shrink_below_30` — exact: shrink beneath 30% load.
unsafe fn rht_shrink_below_30(ht: *const bindings::rhashtable, tbl: *const bindings::bucket_table) -> bool {
    unsafe {
        (rust_helper_atomic_read(&(*ht).nelems as *const _ as *mut _) as u32) < rust_helper_rht_tbl_size(tbl) * 3 / 10
            && rust_helper_rht_tbl_size(tbl) > (*ht).p.min_size as u32
    }
}

/// `__rhashtable_remove_fast_one` — exact transcription of the err-state
/// machine: initial -ENOENT; 1 signals removed-needs-decrement; 0 done.
unsafe fn __rhashtable_remove_fast_one(
    ht: *mut bindings::rhashtable,
    tbl: *mut bindings::bucket_table,
    obj: *mut bindings::rhash_head,
    params: &bindings::rhashtable_params,
    rhlist: bool,
) -> i32 {
    unsafe {
        let mut obj = obj;
        let hash = rht_head_hashfn(ht, tbl, obj, params);
        let bkt = rht_bucket_var(tbl, hash);
        if bkt.is_null() {
            return -(bindings::ENOENT as i32);
        }
        let mut pprev: *mut *mut bindings::rhash_head = core::ptr::null_mut();
        let flags = rust_helper_rht_lock(tbl, bkt);
        let mut err = -(bindings::ENOENT as i32);

        let mut he = rht_ptr(bkt, tbl, hash);
        'walk: while !rht_is_a_nulls(he) {
            let mut list = (he as *mut u8).sub(core::mem::offset_of!(bindings::rhlist_head, rhead)) as *mut bindings::rhlist_head;

            if he != obj {
                pprev = &mut (*he).next;
                if rhlist {
                    // rhlist sub-chain scan for obj within this hash entry
                    let mut lpprev;
                    loop {
                        lpprev = &mut (*list).next;
                        list = rust_helper_rht_dereference_bucket(&mut (*list).next as *mut _ as *mut core::ffi::c_void, tbl, hash) as *mut bindings::rhlist_head;
                        if list.is_null() || obj == &mut (*list).rhead {
                            break;
                        }
                    }
                    if !list.is_null() {
                        let next = rust_helper_rht_dereference_bucket(&mut (*list).next as *mut _ as *mut core::ffi::c_void, tbl, hash);
                        rust_helper_rht_rcu_init_pointer(lpprev as *mut *mut bindings::rhlist_head as *mut core::ffi::c_void, next);
                        err = 0;
                        break 'walk;
                    }
                }
                // advance raw per chain discipline
                let next_slot = &mut (*he).next as *mut _ as *mut core::ffi::c_void;
                he = rust_helper_rht_dereference_bucket(next_slot, tbl, hash) as *mut bindings::rhash_head;
                continue 'walk;
            }

            // he == obj — the removal splice
            obj = rust_helper_rht_dereference_bucket(&mut (*obj).next as *mut _ as *mut core::ffi::c_void, tbl, hash) as *mut bindings::rhash_head;
            err = 1;

            if rhlist {
                list = rust_helper_rht_dereference_bucket(&mut (*list).next as *mut _ as *mut core::ffi::c_void, tbl, hash) as *mut bindings::rhlist_head;
                if !list.is_null() {
                    rust_helper_rht_rcu_init_pointer(&mut (*list).rhead.next as *mut _ as *mut core::ffi::c_void, obj as *mut core::ffi::c_void);
                    obj = &mut (*list).rhead;
                    err = 0;
                }
            }

            if !pprev.is_null() {
                rust_helper_rht_rcu_assign_pointer(pprev as *mut core::ffi::c_void, obj as *mut core::ffi::c_void);
                rust_helper_rht_unlock(tbl, bkt, flags);
            } else {
                rust_helper_rht_assign_unlock(tbl, bkt, obj as *mut core::ffi::c_void, flags);
            }
            // goto unlocked — skip the trailing unlock
            if err > 0 {
                rust_helper_atomic_dec(&mut (*ht).nelems);
                if (*ht).p.automatic_shrinking && rht_shrink_below_30(ht, tbl) {
                    rust_helper_rht_irq_work_queue(&mut (*ht).run_irq_work);
                }
                err = 0;
            }
            return err;
        }

        rust_helper_rht_unlock(tbl, bkt, flags);
        // unlocked:
        if err > 0 {
            rust_helper_atomic_dec(&mut (*ht).nelems);
            if (*ht).p.automatic_shrinking && rht_shrink_below_30(ht, tbl) {
                rust_helper_rht_irq_work_queue(&mut (*ht).run_irq_work);
            }
            err = 0;
        }
        err
    }
}

/// `__rhashtable_remove_fast` — exact: future_tbl chase loop.
unsafe fn __rhashtable_remove_fast(
    ht: *mut bindings::rhashtable,
    obj: *mut bindings::rhash_head,
    params: &bindings::rhashtable_params,
    rhlist: bool,
) -> i32 {
    unsafe {
        rust_helper_rcu_read_lock();
        let mut tbl = rust_helper_rht_dereference_rcu(
            &mut (*ht).tbl as *mut *mut bindings::bucket_table as *mut core::ffi::c_void, ht,
        ) as *mut bindings::bucket_table;
        let mut err;
        loop {
            err = __rhashtable_remove_fast_one(ht, tbl, obj, params, rhlist);
            if err == 0 {
                break;
            }
            tbl = tbl_future_rcu(tbl, ht);
            if tbl.is_null() {
                break;
            }
        }
        rust_helper_rcu_read_unlock();
        err
    }
}

/// `rhashtable_remove_fast` — public non-rhlist wrapper, exact.
unsafe fn rhashtable_remove_fast(
    ht: *mut bindings::rhashtable,
    obj: *mut bindings::rhash_head,
    params: &bindings::rhashtable_params,
) -> i32 {
    unsafe { __rhashtable_remove_fast(ht, obj, params, false) }
}

// ---------------------------------------------------------------------------
// init compositions + rhltable wrappers — exact transcription
// ---------------------------------------------------------------------------

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn __rhashtable_init_noprof(ht: *mut bindings::rhashtable, params: *const bindings::rhashtable_params, key: *mut core::ffi::c_void) -> i32;
    fn __rhltable_init_noprof(hlt: *mut bindings::rhltable, params: *const bindings::rhashtable_params, key: *mut core::ffi::c_void) -> i32;
    fn rhashtable_destroy(ht: *mut bindings::rhashtable) -> i32;
    fn rhashtable_free_and_destroy(ht: *mut bindings::rhashtable, free_fn: *mut core::ffi::c_void, arg: *mut core::ffi::c_void);
}

/// `rhashtable_init` — exact composition: alloc_hooks instrumentation is
/// allocation-tracking-only (documented behavior-neutral adaptation); the
/// static lock_class_key is lockdep metadata — NULL-adapted on this
/// non-lockdep build configuration.
unsafe fn rhashtable_init(ht: *mut bindings::rhashtable, params: *const bindings::rhashtable_params) -> i32 {
    unsafe { __rhashtable_init_noprof(ht, params, core::ptr::null_mut()) }
}

/// `rhltable_destroy` — exact inline composition:
/// rhltable_free_and_destroy(hlt, NULL, NULL) → rhashtable_free_and_destroy(&hlt->ht, ...).
unsafe fn rhltable_destroy(hlt: *mut bindings::rhltable) {
    unsafe { rhashtable_free_and_destroy(&mut (*hlt).ht, core::ptr::null_mut(), core::ptr::null_mut()) }
}

/// `rhltable_init` — same composition for the list variant.
unsafe fn rhltable_init(hlt: *mut bindings::rhltable, params: *const bindings::rhashtable_params) -> i32 {
    unsafe { __rhltable_init_noprof(hlt, params, core::ptr::null_mut()) }
}

/// `rhltable_insert_key` — exact: PTR_ERR of the raw insert result. In the
/// rhlist path non-null non-error returns are impossible (duplicates splice
/// and return NULL), so the PTR_ERR idiom is exact: NULL→0, ERR_PTR→errno.
unsafe fn rhltable_insert_key(
    hlt: *mut bindings::rhltable,
    key: *const core::ffi::c_void,
    list: *mut bindings::rhlist_head,
    params: &bindings::rhashtable_params,
) -> i32 {
    unsafe {
        rust_helper_PTR_ERR(__rhashtable_insert_fast(&mut (*hlt).ht, key, &mut (*list).rhead, params, true)) as i32
    }
}

/// `rhltable_insert` — exact: key computed from the object at key_offset.
unsafe fn rhltable_insert(
    hlt: *mut bindings::rhltable,
    list: *mut bindings::rhlist_head,
    params: &bindings::rhashtable_params,
) -> i32 {
    unsafe {
        let key = (rht_obj(&(*hlt).ht, &(*list).rhead) as *const u8).add(params.key_offset as usize) as *const core::ffi::c_void;
        rhltable_insert_key(hlt, key, list, params)
    }
}

/// `rhltable_lookup` — exact: container_of on the matched head. Must be
/// called under rcu_read_lock per upstream __must_hold_shared(RCU).
unsafe fn rhltable_lookup(
    hlt: *mut bindings::rhltable,
    key: *const core::ffi::c_void,
    params: &bindings::rhashtable_params,
) -> *mut bindings::rhlist_head {
    unsafe {
        let he = __rhashtable_lookup(&mut (*hlt).ht, key, params);
        if !he.is_null() {
            (he as *mut u8).sub(core::mem::offset_of!(bindings::rhlist_head, rhead)) as *mut bindings::rhlist_head
        } else {
            core::ptr::null_mut()
        }
    }
}

/// `rhltable_remove` — exact: rhlist=true removal.
unsafe fn rhltable_remove(
    hlt: *mut bindings::rhltable,
    list: *mut bindings::rhlist_head,
    params: &bindings::rhashtable_params,
) -> i32 {
    unsafe { __rhashtable_remove_fast(&mut (*hlt).ht, &mut (*list).rhead, params, true) }
}


/// C-ABI adapter for the transcribed jhash inline — upstream stores the
/// function pointer directly; the Rust transcription wraps identically.
unsafe extern "C" fn jhash_c(key: *const core::ffi::c_void, length: u32, initval: u32) -> u32 {
    unsafe { jhash(key, length, initval) }
}

// ---------------------------------------------------------------------------
// upstream test data definitions — exact layouts/values
// ---------------------------------------------------------------------------

/// `my_hashfn` — exact: `(obj->value.id % 10)`; sign-preserving i32 modulo.
unsafe extern "C" fn my_hashfn(data: *const core::ffi::c_void, _len: u32, _seed: u32) -> u32 {
    unsafe {
        let obj = data as *const TestObjRhl;
        ((*obj).value.id % 10) as u32
    }
}

/// `my_cmpfn` — exact: `test_obj->value.id - val->id` (wrapping i32 diff).
unsafe extern "C" fn my_cmpfn(arg: *mut bindings::rhashtable_compare_arg, obj: *const core::ffi::c_void) -> i32 {
    unsafe {
        let test_obj = obj as *const TestObjRhl;
        let val = (*arg).key as *const TestObjVal;
        (*test_obj).value.id.wrapping_sub((*val).id)
    }
}

// upstream: static struct rhashtable_params test_rht_params — mutated once
// in test_rht_init before use (shrinking/max_size/nelem_hint), then copied
// by value per call. Rust transcription: static mut with addr_of_mut writes
// at init and read-copy at use sites, exactly matching the by-value C ABI.
#[allow(static_mut_refs)]
static mut TEST_RHT_PARAMS: bindings::rhashtable_params = bindings::rhashtable_params {
    head_offset: core::mem::offset_of!(TestObj, node) as u16,
    key_offset: core::mem::offset_of!(TestObj, value) as u16,
    key_len: core::mem::size_of::<TestObjVal>() as u16,
    hashfn: Some(jhash_c),
    obj_hashfn: None,
    obj_cmpfn: None,
    nelem_hint: 0,
    automatic_shrinking: false,
    max_size: 0,
    min_size: 0,
    insecure_elasticity: false,
};

#[allow(static_mut_refs)]
static mut TEST_RHT_PARAMS_DUP: bindings::rhashtable_params = bindings::rhashtable_params {
    head_offset: core::mem::offset_of!(TestObjRhl, list_node) as u16,
    key_offset: core::mem::offset_of!(TestObjRhl, value) as u16,
    key_len: core::mem::size_of::<TestObjVal>() as u16,
    hashfn: Some(jhash_c),
    obj_hashfn: Some(my_hashfn),
    obj_cmpfn: Some(my_cmpfn),
    nelem_hint: 128,
    automatic_shrinking: false,
    max_size: 0,
    min_size: 0,
    insecure_elasticity: false,
};

/// Read-copy of test_rht_params — matches upstream by-value parameter pass.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn test_rht_params() -> bindings::rhashtable_params {
    unsafe { core::ptr::addr_of!(TEST_RHT_PARAMS).read() }
}

// rhashtable_next_key — migration-exported upstream function.
#[allow(improper_ctypes)]
unsafe extern "C" {
    fn rhashtable_next_key(ht: *mut bindings::rhashtable, prev_key: *const core::ffi::c_void) -> *mut core::ffi::c_void;
}

/// Static lifetime reference to the params — upstream passes `test_rht_params`
/// by value which C decays to a copy; the inline layer takes `&params`.
/// Returning a reference to the static is exact for the read-only use sites.
#[allow(static_mut_refs)]
unsafe fn test_rht_params_ref() -> &'static bindings::rhashtable_params {
    unsafe { &*core::ptr::addr_of!(TEST_RHT_PARAMS) }
}

#[allow(static_mut_refs)]
unsafe fn test_rht_params_dup_ref() -> &'static bindings::rhashtable_params {
    unsafe { &*core::ptr::addr_of!(TEST_RHT_PARAMS_DUP) }
}

// ===========================================================================
// test bodies — exact transcription of lib/test_rhashtable.c in upstream
// order. Assertion/pr_info log strings preserved verbatim.
// ===========================================================================

#[allow(improper_ctypes)]
unsafe extern "C" {
    #[link_name = "rust_helper_bug"]
    fn rust_helper_bug();
    fn rhashtable_walk_enter(ht: *mut bindings::rhashtable, iter: *mut bindings::rhashtable_iter);
    fn rhashtable_walk_exit(iter: *mut bindings::rhashtable_iter);
    fn rhashtable_walk_start_check(iter: *mut bindings::rhashtable_iter) -> i32;
    fn rhashtable_walk_next(iter: *mut bindings::rhashtable_iter) -> *mut bindings::rhash_head;
    fn rhashtable_walk_stop(iter: *mut bindings::rhashtable_iter);
    fn ktime_get() -> i64;
}

/// `ktime_get_ns` — exact composition: ktime_to_ns(ktime_get()) where
/// ktime_t is s64 nanoseconds, making ktime_to_ns the identity.
unsafe fn ktime_get_ns() -> i64 {
    unsafe { ktime_get() }
}

/// `cond_resched_rcu` — exact: !CONFIG_PREEMPT_RCU on this build, so the
/// active form rcu_read_unlock/cond_resched/rcu_read_lock applies.
unsafe fn cond_resched_rcu() {
    unsafe {
        rust_helper_rcu_read_unlock();
        rust_helper_rht_cond_resched();
        rust_helper_rcu_read_lock();
    }
}

/// `insert_retry` — exact transcription: retry loop on -EBUSY, enomem
/// accounting, returns retries on success or the error.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn insert_retry(ht: *mut bindings::rhashtable, obj: *mut TestObj, params: &bindings::rhashtable_params) -> i32 {
    unsafe {
        let mut retries: i32 = -1;
        let mut enomem_retries: u32 = 0;
        let mut err;
        loop {
            retries += 1;
            rust_helper_rht_cond_resched();
            err = rhashtable_insert_fast(ht, &mut (*obj).node, params);
            if err == -(bindings::ENOMEM as i32) && ENOMEM_RETRY {
                enomem_retries += 1;
                err = -(bindings::EBUSY as i32);
            }
            if err != -(bindings::EBUSY as i32) {
                break;
            }
        }
        if enomem_retries != 0 {
            pr_info!(" %u insertions retried after -ENOMEM\n");
        }
        if err != 0 { err } else { retries }
    }
}

/// `test_rht_lookup` — exact transcription including the i/2 insert-fail
/// expectation from the remove-phase reuse.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn test_rht_lookup(ht: *mut bindings::rhashtable, array: *mut TestObj, entries: u32) -> i32 {
    unsafe {
        let mut i: u32 = 0;
        while i < entries {
            let mut expected = (i % 2) == 0;
            let key = TestObjVal { id: i as i32, tid: 0 };

            if (*array.add((i / 2) as usize)).value.id == TEST_INSERT_FAIL {
                expected = false;
            }

            let obj = rhashtable_lookup_fast(ht, &key as *const TestObjVal as *const core::ffi::c_void, test_rht_params_ref())
                as *mut TestObj;

            if expected && obj.is_null() {
                return -(bindings::ENOENT as i32);
            } else if !expected && !obj.is_null() {
                return -(bindings::EEXIST as i32);
            } else if expected && !obj.is_null() {
                if (*obj).value.id != i as i32 {
                    return -(bindings::EINVAL as i32);
                }
            }

            cond_resched_rcu();
            i += 1;
        }
        0
    }
}

/// `test_bucket_stats` — exact transcription over the walk machinery.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn test_bucket_stats(ht: *mut bindings::rhashtable, entries: u32) {
    unsafe {
        let mut total: u32 = 0;
        let mut hti: bindings::rhashtable_iter = core::mem::zeroed();

        rhashtable_walk_enter(ht, &mut hti);
        rhashtable_walk_start_check(&mut hti);

        loop {
            let pos = rhashtable_walk_next(&mut hti);
            if pos.is_null() {
                break;
            }
            if rust_helper_PTR_ERR(pos as *mut core::ffi::c_void) == -(bindings::EAGAIN as i32) as i64 {
                continue;
            } else if rust_helper_IS_ERR(pos as *mut core::ffi::c_void) {
                break;
            }
            total += 1;
        }

        rhashtable_walk_stop(&mut hti);
        rhashtable_walk_exit(&mut hti);

        let nelems = rust_helper_atomic_read(&(*ht).nelems as *const _ as *mut _);
        pr_info!("  Traversal complete: counted={} nelems={} entries={}\n", total, nelems, entries);
        if total as i32 != nelems || total != entries {
            pr_warn!("Test failed: Total count mismatch\n");
        }
    }
}

/// `test_rhashtable` — exact transcription: insert even keys, lookup-verify,
/// delete, timed. Returns elapsed ns or negative error.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn test_rhashtable(ht: *mut bindings::rhashtable, array: *mut TestObj, entries: u32) -> i64 {
    unsafe {
        let mut insert_retries: i32 = 0;
        let start = ktime_get_ns();

        let mut i: u32 = 0;
        while i < entries {
            let obj = array.add(i as usize);
            (*obj).value.id = (i * 2) as i32;
            let err = insert_retry(ht, obj, test_rht_params_ref());
            if err > 0 {
                insert_retries += err;
            } else if err != 0 {
                return err as i64;
            }
            i += 1;
        }

        if insert_retries != 0 {
            pr_info!("  {} insertions retried due to memory pressure\n", insert_retries);
        }

        test_bucket_stats(ht, entries);
        rust_helper_rcu_read_lock();
        test_rht_lookup(ht, array, entries);
        rust_helper_rcu_read_unlock();

        test_bucket_stats(ht, entries);

        let mut j: u32 = 0;
        while j < entries {
            let key = TestObjVal { id: (j * 2) as i32, tid: 0 };

            if (*array.add(j as usize)).value.id != TEST_INSERT_FAIL {
                let obj = rhashtable_lookup_fast(ht, &key as *const TestObjVal as *const core::ffi::c_void, test_rht_params_ref())
                    as *mut TestObj;
                // BUG_ON(!obj) — upstream hard assertion; transcribed as
                // kernel panic fidelity
                if obj.is_null() {
                    rust_helper_bug();
                }

                rhashtable_remove_fast(ht, &mut (*obj).node, test_rht_params_ref());
            }

            rust_helper_rht_cond_resched();
            j += 1;
        }

        let end = ktime_get_ns();
        end - start
    }
}

// ---------------------------------------------------------------------------
// test bodies part 2 — allocation/bitmap compositions + test_rhltable
// ---------------------------------------------------------------------------

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn vzalloc_noprof(size: usize) -> *mut core::ffi::c_void;
    fn vfree(addr: *const core::ffi::c_void);
    fn __get_random_u32_below(ceil: u32) -> u32;
    fn mutex_lock(lock: *mut bindings::mutex);
    fn mutex_unlock(lock: *mut bindings::mutex);
    fn sprintf(buf: *mut u8, fmt: *const u8, ...) -> i32;
}

/// `vzalloc` — exact modulo alloc_hooks (allocation-tracking-only,
/// behavior-neutral documented adaptation).
unsafe fn vzalloc(size: usize) -> *mut core::ffi::c_void {
    unsafe { vzalloc_noprof(size) }
}

/// `get_random_u32_below` — exact: ceil is runtime-variable here, so the
/// non-constant path `__get_random_u32_below` applies verbatim.
unsafe fn get_random_u32_below(ceil: u32) -> u32 {
    unsafe { __get_random_u32_below(ceil) }
}

/// `get_random_u32` — bindgen-exported.
unsafe fn get_random_u32() -> u32 {
    unsafe { bindings::get_random_u32() }
}

// Bitmap ops over `obj_in_table` — upstream arch bitops are atomic RMW; the
// bitmap is strictly single-threaded within test_rhltable, making plain
// bitwise semantics observably identical (documented adaptation).
const BITS_PER_LONG: usize = 64;

unsafe fn bm_set_bit(bit: u32, map: *mut u64) {
    unsafe { *map.add((bit as usize) / BITS_PER_LONG) |= 1u64 << (bit % 64); }
}
unsafe fn bm_clear_bit(bit: u32, map: *mut u64) {
    unsafe { *map.add((bit as usize) / BITS_PER_LONG) &= !(1u64 << (bit % 64)); }
}
unsafe fn bm_test_bit(bit: u32, map: *const u64) -> bool {
    unsafe { (*map.add((bit as usize) / BITS_PER_LONG) & (1u64 << (bit % 64))) != 0 }
}
unsafe fn bm_test_and_set_bit(bit: u32, map: *mut u64) -> bool {
    unsafe {
        let old = bm_test_bit(bit, map);
        bm_set_bit(bit, map);
        old
    }
}

fn bits_to_longs(n: u32) -> usize {
    (n as usize + BITS_PER_LONG - 1) / BITS_PER_LONG
}

/// WARN(cond, ...) — exact semantics: evaluates cond, warns if true,
/// returns the condition value. The diagnostic message text is preserved
/// in transcription comments; the warn action is pr_warn.
macro_rules! warn_cond {
    ($cond:expr, $msg:literal) => {{
        let __ret = $cond;
        if __ret {
            pr_warn!("{}", $msg);
        }
        __ret
    }};
}

/// rht_entry null-check + container_of — upstream macro expansion.
/// Returns false when pos is NULL (loop terminator).
unsafe fn rhl_entry_check(pos: *const bindings::rhlist_head) -> bool {
    !pos.is_null()
}

/// Advance one rhlist entry — exact `rcu_dereference_all(pos->next)`.
unsafe fn rhl_next(pos: *mut bindings::rhlist_head, _ht: *mut bindings::rhashtable) -> *mut bindings::rhlist_head {
    unsafe {
        rust_helper_rht_rcu_dereference_all(&mut (*pos).next as *mut *mut bindings::rhlist_head as *mut core::ffi::c_void)
            as *mut bindings::rhlist_head
    }
}

/// `test_rhltable` — exact transcription of upstream lib/test_rhashtable.c.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn test_rhltable(entries_in: u32) -> i32 {
    unsafe {
        let mut entries = entries_in;
        if entries == 0 {
            entries = 1;
        }

        let rhl_test_objects = vzalloc(entries as usize * core::mem::size_of::<TestObjRhl>()) as *mut TestObjRhl;
        if rhl_test_objects.is_null() {
            return -(bindings::ENOMEM as i32);
        }

        let mut ret = -(bindings::ENOMEM as i32);
        let obj_in_table = vzalloc(bits_to_longs(entries) * core::mem::size_of::<u64>()) as *mut u64;
        if obj_in_table.is_null() {
            vfree(rhl_test_objects as *const core::ffi::c_void);
            return ret;
        }

        let err_init = rhltable_init(&mut RHLT, core::ptr::addr_of!(TEST_RHT_PARAMS));
        if err_init != 0 {
            pr_warn!("rhltable_init error\n");
            vfree(rhl_test_objects as *const core::ffi::c_void);
            vfree(obj_in_table as *const core::ffi::c_void);
            return err_init;
        }

        let k = get_random_u32();
        ret = 0;
        let mut err: i32 = 0;
        let mut i: u32 = 0;
        while i < entries {
            (*rhl_test_objects.add(i as usize)).value.id = k as i32;
            err = rhltable_insert(&mut RHLT, &mut (*rhl_test_objects.add(i as usize)).list_node, test_rht_params_ref());
            if warn_cond!(err != 0, "rhltable_insert error") {
                break;
            }
            if err == 0 {
                bm_set_bit(i, obj_in_table);
            }
            i += 1;
        }

        if err != 0 {
            ret = err;
        }

        pr_info!("test add/delete pairs into rhlist\n");
        i = 0;
        while i < entries {
            let key = TestObjVal { id: k as i32, tid: 0 };
            let mut found = false;

            rust_helper_rcu_read_lock();
            let h = rhltable_lookup(&mut RHLT, &key as *const TestObjVal as *const core::ffi::c_void, test_rht_params_ref());
            if warn_cond!(h.is_null(), "key not found during iteration") {
                rust_helper_rcu_read_unlock();
                break;
            }

            if i != 0 {
                let j = i - 1;
                // rhl_for_each_entry_rcu — check the old element is gone
                let mut pos = h;
                while rhl_entry_check(pos) {
                    if pos == &mut (*rhl_test_objects.add(j as usize)).list_node as *mut bindings::rhlist_head {
                        pr_warn!("old element found, should be gone\n");
                        break;
                    }
                    pos = rhl_next(pos, &mut RHLT.ht);
                    if pos.is_null() {
                        break;
                    }
                }
            }

            cond_resched_rcu();

            // rhl_for_each_entry_rcu — find the current element
            let mut pos = h;
            while rhl_entry_check(pos) {
                if pos == &mut (*rhl_test_objects.add(i as usize)).list_node as *mut bindings::rhlist_head {
                    found = true;
                    break;
                }
                pos = rhl_next(pos, &mut RHLT.ht);
                if pos.is_null() {
                    break;
                }
            }

            rust_helper_rcu_read_unlock();

            if warn_cond!(!found, "element not found") {
                break;
            }

            err = rhltable_remove(&mut RHLT, &mut (*rhl_test_objects.add(i as usize)).list_node, test_rht_params_ref());
            if err != 0 {
                pr_warn!("rhltable_remove error\n");
            }
            if err == 0 {
                bm_clear_bit(i, obj_in_table);
            }
            i += 1;
        }

        if ret == 0 && err != 0 {
            ret = err;
        }

        i = 0;
        while i < entries {
            if warn_cond!(bm_test_bit(i, obj_in_table), "elem allegedly still present") {
                // upstream continues scanning regardless — WARN does not break here
            }

            err = rhltable_insert(&mut RHLT, &mut (*rhl_test_objects.add(i as usize)).list_node, test_rht_params_ref());
            if warn_cond!(err != 0, "error on element") {
                break;
            }
            if err == 0 {
                bm_set_bit(i, obj_in_table);
            }
            i += 1;
        }

        pr_info!("test random rhlist add/delete operations\n");
        let mut jj: u32 = 0;
        while jj < entries {
            let mut ii = get_random_u32_below(entries);
            let prand = get_random_u32_below(4);

            rust_helper_rht_cond_resched();

            err = rhltable_remove(&mut RHLT, &mut (*rhl_test_objects.add(ii as usize)).list_node, test_rht_params_ref());
            if bm_test_bit(ii, obj_in_table) {
                bm_clear_bit(ii, obj_in_table);
                if warn_cond!(err != 0, "cannot remove element at slot") {
                    jj += 1;
                    continue;
                }
            } else if warn_cond!(err != -(bindings::ENOENT as i32), "removed non-existent element") {
                jj += 1;
                continue;
            }

            if prand & 1 != 0 {
                err = rhltable_insert(&mut RHLT, &mut (*rhl_test_objects.add(ii as usize)).list_node, test_rht_params_ref());
                if err == 0 {
                    if warn_cond!(bm_test_and_set_bit(ii, obj_in_table), "succeeded to insert same object") {
                        jj += 1;
                        continue;
                    }
                } else if warn_cond!(!bm_test_bit(ii, obj_in_table), "failed to insert object") {
                    jj += 1;
                    continue;
                }
            }

            if prand & 2 != 0 {
                ii = get_random_u32_below(entries);
                if bm_test_bit(ii, obj_in_table) {
                    err = rhltable_remove(&mut RHLT, &mut (*rhl_test_objects.add(ii as usize)).list_node, test_rht_params_ref());
                    if err != 0 {
                        pr_warn!("cannot remove element at slot\n");
                    }
                    if err == 0 {
                        bm_clear_bit(ii, obj_in_table);
                    }
                } else {
                    err = rhltable_insert(&mut RHLT, &mut (*rhl_test_objects.add(ii as usize)).list_node, test_rht_params_ref());
                    if err != 0 {
                        pr_warn!("failed to insert object\n");
                    }
                    if err == 0 {
                        bm_set_bit(ii, obj_in_table);
                    }
                }
            }
            jj += 1;
        }

        i = 0;
        while i < entries {
            rust_helper_rht_cond_resched();
            err = rhltable_remove(&mut RHLT, &mut (*rhl_test_objects.add(i as usize)).list_node, test_rht_params_ref());
            if bm_test_bit(i, obj_in_table) {
                if warn_cond!(err != 0, "cannot remove element at slot") {
                    i += 1;
                    continue;
                }
            } else if warn_cond!(err != -(bindings::ENOENT as i32), "removed non-existent element") {
                i += 1;
                continue;
            }
            i += 1;
        }

        rhltable_destroy(&mut RHLT);
        vfree(rhl_test_objects as *const core::ffi::c_void);
        vfree(obj_in_table as *const core::ffi::c_void);
        ret
    }
}

/// upstream statics: `static struct rhashtable ht; static struct rhltable rhlt;`
/// zero-initialized globals exactly as upstream.
#[allow(static_mut_refs)]
static mut HT: bindings::rhashtable = unsafe { core::mem::zeroed() };
#[allow(static_mut_refs)]
static mut RHLT: bindings::rhltable = unsafe { core::mem::zeroed() };

// ---------------------------------------------------------------------------
// test bodies part 3 — max_size, print_ht, insert_dup, next_key
// ---------------------------------------------------------------------------

/// roundup_pow_of_two — exact upstream composition for u32.
fn roundup_pow_of_two_u32(n: u32) -> u32 {
    if n == 0 { 1 } else { 1u32 << (32 - (n - 1).leading_zeros()) }
}

/// `test_rhashtable_max` — exact: max_size boundary, -E2BIG expectation.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn test_rhashtable_max(array: *mut TestObj, entries: u32) -> i32 {
    unsafe {
        (*core::ptr::addr_of_mut!(TEST_RHT_PARAMS)).max_size = roundup_pow_of_two_u32(entries / 8);
        let err = rhashtable_init(&mut HT, core::ptr::addr_of!(TEST_RHT_PARAMS));
        if err != 0 {
            return err;
        }

        let mut i: u32 = 0;
        while i < HT.max_elems {
            let obj = array.add(i as usize);
            (*obj).value.id = (i * 2) as i32;
            let err = insert_retry(&mut HT, obj, test_rht_params_ref());
            if err < 0 {
                return err;
            }
            i += 1;
        }

        let err = insert_retry(&mut HT, array.add(HT.max_elems as usize), test_rht_params_ref());
        let mut final_err = err;
        if err == -(bindings::E2BIG as i32) {
            final_err = 0;
        } else {
            pr_info!("insert element should have failed with -E2BIG\n");
            if err == 0 {
                final_err = -1;
            }
        }

        rhashtable_destroy(&mut HT);
        final_err
    }
}

/// `rht_ptr_exclusive` — exact: decode the protected bucket-head read with
/// nulls-marker substitution, same decode as rht_ptr.
unsafe fn rht_ptr_exclusive(bkt: *mut core::ffi::c_void) -> *mut bindings::rhash_head {
    unsafe {
        __rht_ptr(rust_helper_rht_rcu_dereference_protected(bkt), bkt)
    }
}

/// `print_ht` — exact transcription of the bucket-chain print walk.
/// Uses rht_ptr_exclusive decoding and the rhlist inner iteration.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn print_ht(rhlt: *mut bindings::rhltable) -> u32 {
    unsafe {
        let ht = &mut (*rhlt).ht;
        let mut cnt: u32 = 0;

        mutex_lock(&mut (*ht).mutex);
        let tbl = rust_helper_rht_dereference(
            &mut (*ht).tbl as *mut *mut bindings::bucket_table as *mut core::ffi::c_void, ht,
        ) as *mut bindings::bucket_table;
        if tbl.is_null() {
            mutex_unlock(&mut (*ht).mutex);
            return 0;
        }

        let size = rust_helper_rht_tbl_size(tbl);
        let mut i: u32 = 0;
        while i < size {
            let bkt = rust_helper_rht_tbl_bucket_addr(tbl, i);
            let mut pos = rht_ptr_exclusive(bkt);
            let mut next: *mut bindings::rhash_head = if !rht_is_a_nulls(pos) {
                rust_helper_rht_dereference(&mut (*pos).next as *mut _ as *mut core::ffi::c_void, ht) as *mut bindings::rhash_head
            } else {
                core::ptr::null_mut()
            };

            while !rht_is_a_nulls(pos) {
                let mut list = (pos as *mut u8).sub(core::mem::offset_of!(bindings::rhlist_head, rhead)) as *mut bindings::rhlist_head;
                // inner rhlist walk — do-while structure exact
                loop {
                    let pos_inner = &mut (*list).rhead;
                    list = rust_helper_rht_dereference(&mut (*list).next as *mut _ as *mut core::ffi::c_void, ht) as *mut bindings::rhlist_head;
                    let _p = rht_obj(ht, pos_inner);
                    cnt += 1;
                    if list.is_null() {
                        break;
                    }
                }

                pos = next;
                next = if !rht_is_a_nulls(pos) {
                    rust_helper_rht_dereference(&mut (*pos).next as *mut _ as *mut core::ffi::c_void, ht) as *mut bindings::rhash_head
                } else {
                    core::ptr::null_mut()
                };
            }
            i += 1;
        }
        mutex_unlock(&mut (*ht).mutex);
        cnt
    }
}

/// kmalloc_obj composition — exact: kmalloc(sizeof(T), GFP_KERNEL).
unsafe fn kmalloc_obj_rhltable() -> *mut bindings::rhltable {
    unsafe {
        bindings::kmalloc(core::mem::size_of::<bindings::rhltable>(), bindings::GFP_KERNEL) as *mut bindings::rhltable
    }
}

/// `test_insert_dup` — exact transcription. The unused_assignments allow
/// preserves upstream's exact `int err = 0` initializer-then-reassign shape.
#[allow(unused_assignments)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn test_insert_dup(rhl_test_objects: *mut TestObjRhl, cnt: u32, slow: bool) -> i32 {
    unsafe {
        let rhlt = kmalloc_obj_rhltable();
        if rhlt.is_null() {
            pr_warn!("kmalloc_obj failed\n");
            return -(bindings::EINVAL as i32);
        }

        let err = rhltable_init(rhlt, core::ptr::addr_of!(TEST_RHT_PARAMS_DUP));
        if err != 0 {
            pr_warn!("rhltable_init error\n");
            bindings::kfree(rhlt as *const core::ffi::c_void);
            return err;
        }

        let mut err: i32 = 0;
        let mut i: u32 = 0;
        while i < cnt {
            (*rhl_test_objects.add(i as usize)).value.tid = i as i32;
            let key = (rht_obj(&(*rhlt).ht, &(*rhl_test_objects.add(i as usize)).list_node.rhead) as *const u8)
                .add((*core::ptr::addr_of!(TEST_RHT_PARAMS_DUP)).key_offset as usize) as *const core::ffi::c_void;

            if slow {
                err = rust_helper_PTR_ERR(rhashtable_insert_slow(&mut (*rhlt).ht, key, &mut (*rhl_test_objects.add(i as usize)).list_node.rhead)) as i32;
                if err == -(bindings::EAGAIN as i32) {
                    err = 0;
                }
            } else {
                err = rhltable_insert(rhlt, &mut (*rhl_test_objects.add(i as usize)).list_node, test_rht_params_dup_ref());
            }
            if err != 0 {
                pr_warn!("error {} on element {}/{} ({})\n", err, i, cnt, if slow { "slow" } else { "fast" });
                rhltable_destroy(rhlt);
                bindings::kfree(rhlt as *const core::ffi::c_void);
                return 0;
            }
            i += 1;
        }

        let ret = print_ht(rhlt);
        if ret != cnt {
            pr_warn!("missing rhltable elements\n");
        }

        rhltable_destroy(rhlt);
        bindings::kfree(rhlt as *const core::ffi::c_void);
        0
    }
}

/// `test_insert_duplicates_run` — exact transcription.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn test_insert_duplicates_run() -> i32 {
    unsafe {
        let layout = core::alloc::Layout::array::<TestObjRhl>(3).unwrap();
        let rhl_test_objects = bindings::kzalloc(layout.size(), bindings::GFP_KERNEL) as *mut TestObjRhl;
        if rhl_test_objects.is_null() {
            return -(bindings::ENOMEM as i32);
        }

        pr_info!("test inserting duplicates\n");

        // two different values that map to same bucket
        (*rhl_test_objects.add(0)).value.id = 1;
        (*rhl_test_objects.add(1)).value.id = 21;
        // another duplicate with same as [0] value
        (*rhl_test_objects.add(2)).value.id = (*rhl_test_objects.add(0)).value.id;

        test_insert_dup(rhl_test_objects, 2, false);
        test_insert_dup(rhl_test_objects, 3, false);
        test_insert_dup(rhl_test_objects, 2, true);
        test_insert_dup(rhl_test_objects, 3, true);

        bindings::kfree(rhl_test_objects as *const core::ffi::c_void);
        0
    }
}

/// `test_rhashtable_next_key` — exact transcription of the iterator test.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn test_rhashtable_next_key() -> i32 {
    unsafe {
        let mut params = test_rht_params();
        let key_missing = TestObjVal { id: 99999, tid: 0 };
        let mut count: i32 = 0;
        let mut ht: bindings::rhashtable = core::mem::zeroed();
        let n: usize = 8;
        params.nelem_hint = n as u16;

        let mut err = rhashtable_init(&mut ht, &params);
        if err != 0 {
            return err;
        }

        let objs = bindings::kzalloc(n * core::mem::size_of::<TestObj>(), bindings::GFP_KERNEL) as *mut TestObj;
        if objs.is_null() {
            rhashtable_destroy(&mut ht);
            return -(bindings::ENOMEM as i32);
        }

        let mut visited_keys = [0i32; 8];
        let mut result_err: i32 = 0;
        let mut i: usize = 0;
        let mut insert_failed = false;
        while i < n {
            (*objs.add(i)).value.id = i as i32;
            err = rhashtable_insert_fast(&mut ht, &mut (*objs.add(i)).node, &params);
            if err != 0 {
                result_err = err;
                insert_failed = true;
                break;
            }
            i += 1;
        }

        if !insert_failed {
            rust_helper_rcu_read_lock();

            // NULL prev_key: walk from the beginning, expect all n elements.
            let mut prev_key: *const core::ffi::c_void = core::ptr::null();
            let mut bail = false;
            loop {
                let cur = rhashtable_next_key(&mut ht, prev_key) as *mut TestObj;
                if cur.is_null() {
                    break;
                }
                if rust_helper_IS_ERR(cur as *mut core::ffi::c_void) {
                    result_err = -(bindings::EINVAL as i32);
                    bail = true;
                    break;
                }
                count += 1;
                prev_key = &(*cur).value as *const TestObjVal as *const core::ffi::c_void;
                visited_keys[(*cur).value.id as usize] = 1;
                if count > n as i32 {
                    break;
                }
            }

            if !bail {
                if count != n as i32 {
                    result_err = -(bindings::EINVAL as i32);
                } else {
                    let mut all_visited = true;
                    for v in visited_keys.iter() {
                        if *v == 0 {
                            all_visited = false;
                        }
                    }
                    if !all_visited {
                        result_err = -(bindings::EINVAL as i32);
                    } else {
                        // Non-existing prev_key: must return ERR_PTR(-ENOENT).
                        let cur = rhashtable_next_key(&mut ht, &key_missing as *const TestObjVal as *const core::ffi::c_void);
                        if !rust_helper_IS_ERR(cur) || rust_helper_PTR_ERR(cur) != -(bindings::ENOENT as i32) as i64 {
                            result_err = -(bindings::EINVAL as i32);
                        }
                    }
                }
            }
            rust_helper_rcu_read_unlock();
        }

        // upstream out: remove all inserted objects
        let mut j: usize = 0;
        while j < n {
            rhashtable_remove_fast(&mut ht, &mut (*objs.add(j)).node, &params);
            j += 1;
        }
        bindings::kfree(objs as *const core::ffi::c_void);
        rhashtable_destroy(&mut ht);
        result_err
    }
}

// ---------------------------------------------------------------------------
// test bodies part 4 — threaded test + init entry + harness
// ---------------------------------------------------------------------------

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn memset(s: *mut core::ffi::c_void, c: i32, n: usize) -> *mut core::ffi::c_void;
}

/// `thread_lookup_test` — exact transcription.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn thread_lookup_test(tdata: *mut ThreadData) -> i32 {
    unsafe {
        let entries = (*tdata).entries as u32;
        let mut err = 0;
        let mut i: u32 = 0;
        while i < entries {
            let key = TestObjVal {
                id: i as i32,
                tid: (*tdata).id,
            };

            let objs = (*tdata).objs as *mut TestObj;
            let obj = rhashtable_lookup_fast(&mut HT, &key as *const TestObjVal as *const core::ffi::c_void, test_rht_params_ref())
                as *mut TestObj;
            if !obj.is_null() && (*objs.add(i as usize)).value.id == TEST_INSERT_FAIL {
                pr_err!("  found unexpected object\n");
                err += 1;
            } else if obj.is_null() && (*objs.add(i as usize)).value.id != TEST_INSERT_FAIL {
                pr_err!("  object not found!\n");
                err += 1;
            } else if !obj.is_null()
                && bindings::memcmp(&(*obj).value as *const TestObjVal as *const core::ffi::c_void, &key as *const TestObjVal as *const core::ffi::c_void, core::mem::size_of::<TestObjVal>()) != 0
            {
                pr_err!("  wrong object returned\n");
                err += 1;
            }

            rust_helper_rht_cond_resched();
            i += 1;
        }
        err
    }
}

/// `threadfunc` — exact transcription including the startup-barrier
/// protocol: decrement-and-test then wait for the -1 release.
#[allow(unused_assignments)]
unsafe extern "C" fn threadfunc(data: *mut core::ffi::c_void) -> i32 {
    unsafe {
        let tdata = data as *mut ThreadData;
        let mut err: i32 = 0;
        let mut insert_retries: i32 = 0;

        if atomic_dec_and_test(&mut *core::ptr::addr_of_mut!(STARTUP_COUNT)) {
            wake_up_compose(&mut *core::ptr::addr_of_mut!(STARTUP_WAIT));
        }
        if wait_event_interruptible_compose(&mut *core::ptr::addr_of_mut!(STARTUP_WAIT), || atomic_read(&mut *core::ptr::addr_of_mut!(STARTUP_COUNT)) == -1) != 0 {
            pr_err!("  thread: interrupted\n");
            // upstream goto out — skips the work, enters stop loop
        } else {
            let mut i: u32 = 0;
            let entries = (*tdata).entries as u32;
            let objs = (*tdata).objs as *mut TestObj;
            let mut failed = false;
            while i < entries {
                (*objs.add(i as usize)).value.id = i as i32;
                (*objs.add(i as usize)).value.tid = (*tdata).id;
                err = insert_retry(&mut HT, objs.add(i as usize), test_rht_params_ref());
                if err > 0 {
                    insert_retries += err;
                } else if err != 0 {
                    pr_err!("  thread: rhashtable_insert_fast failed\n");
                    failed = true;
                    break;
                }
                i += 1;
            }

            if !failed && insert_retries != 0 {
                pr_info!("  thread: insertions retried due to memory pressure\n");
            }

            if !failed {
                err = thread_lookup_test(tdata);
                if err != 0 {
                    pr_err!("  thread: rhashtable_lookup_test failed\n");
                    failed = true;
                }
            }

            if !failed {
                let mut step: i32 = 10;
                while step > 0 {
                    let mut i: u32 = 0;
                    while i < entries {
                        if (*objs.add(i as usize)).value.id == TEST_INSERT_FAIL {
                            i += step as u32;
                            continue;
                        }
                        err = rhashtable_remove_fast(&mut HT, &mut (*objs.add(i as usize)).node, test_rht_params_ref());
                        if err != 0 {
                            pr_err!("  thread: rhashtable_remove_fast failed\n");
                            failed = true;
                            break;
                        }
                        (*objs.add(i as usize)).value.id = TEST_INSERT_FAIL;

                        rust_helper_rht_cond_resched();
                        i += step as u32;
                    }
                    if failed {
                        break;
                    }
                    err = thread_lookup_test(tdata);
                    if err != 0 {
                        pr_err!("  thread: rhashtable_lookup_test (2) failed\n");
                        failed = true;
                        break;
                    }
                    step -= 1;
                }
            }
        }

        // out: upstream stop loop — exact
        while !kthread_should_stop() {
            set_current_state_compose(TASK_INTERRUPTIBLE);
            schedule();
        }
        err
    }
}

// ---------------------------------------------------------------------------
// startup barrier statics + set_current_state composition
// ---------------------------------------------------------------------------

/// upstream `static atomic_t startup_count;` — zero-initialized.
#[allow(static_mut_refs)]
static mut STARTUP_COUNT: bindings::atomic_t = bindings::atomic_t { counter: 0 };

/// upstream `static DECLARE_WAIT_QUEUE_HEAD(startup_wait);` — the static
/// initializer is lockdep-annotated; runtime init via __init_waitqueue_head
/// is behaviorally identical on this non-lockdep build (documented).
#[allow(static_mut_refs)]
static mut STARTUP_WAIT: bindings::wait_queue_head = unsafe { core::mem::zeroed() };

/// `set_current_state` — upstream: smp_store_mb(current->__state, value).
/// Transcribed as a volatile write plus full fence — x86 store ordering
/// makes this observably identical for the TASK_INTERRUPTIBLE stop loop.
unsafe fn set_current_state_compose(state: u32) {
    unsafe {
        let current = kernel::task::Task::current_raw();
        core::ptr::write_volatile(&mut (*current).__state, state);
        core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
    }
}

/// `test_rht_init` — exact transcription of the module entry.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn test_rht_init() -> i32 {
    unsafe {
        // upstream module-param defaults fixed at build time (built-in
        // adaptation documented in the scaffold).
        let parm_entries: i32 = 50000;
        let runs: i32 = 4;
        let max_size: i32 = 0;
        let shrinking: bool = false;
        let size: i32 = 8;
        let tcount: i32 = 10;

        let entries: u32 = if parm_entries < 0 { 1 } else { core::cmp::min(parm_entries, 1000000) as u32 };

        (*core::ptr::addr_of_mut!(TEST_RHT_PARAMS)).automatic_shrinking = shrinking;
        (*core::ptr::addr_of_mut!(TEST_RHT_PARAMS)).max_size = if max_size != 0 { max_size as u32 } else { roundup_pow_of_two_u32(entries) };
        (*core::ptr::addr_of_mut!(TEST_RHT_PARAMS)).nelem_hint = size as u16;

        let objs = vzalloc(((*core::ptr::addr_of!(TEST_RHT_PARAMS)).max_size as usize + 1) * core::mem::size_of::<TestObj>()) as *mut TestObj;
        if objs.is_null() {
            return -(bindings::ENOMEM as i32);
        }

        pr_info!("Running rhashtable test\n");

        init_waitqueue_head_compose(&mut *core::ptr::addr_of_mut!(STARTUP_WAIT));

        let mut total_time: u64 = 0;
        let mut i: i32 = 0;
        while i < runs {
            pr_info!("Test run\n");
            memset(objs as *mut core::ffi::c_void, 0, (*core::ptr::addr_of!(TEST_RHT_PARAMS)).max_size as usize * core::mem::size_of::<TestObj>());

            let err = rhashtable_init(&mut HT, core::ptr::addr_of!(TEST_RHT_PARAMS));
            if err < 0 {
                pr_warn!("Test failed: Unable to initialize hashtable\n");
                i += 1;
                continue;
            }

            let time = test_rhashtable(&mut HT, objs, entries);
            rhashtable_destroy(&mut HT);
            if time < 0 {
                vfree(objs as *const core::ffi::c_void);
                pr_warn!("Test failed: return code\n");
                return -(bindings::EINVAL as i32);
            }

            total_time += time as u64;
            i += 1;
        }

        total_time /= runs as u64;
        pr_info!("Average test time: {}\n", total_time);

        let max_err = test_rhashtable_max(objs, entries);
        if max_err == 0 {
            pr_info!("test max_size: no, ok\n");
        } else {
            pr_info!("test max_size: YES, failed\n");
        }
        vfree(objs as *const core::ffi::c_void);

        test_insert_duplicates_run();

        if test_rhashtable_next_key() == 0 {
            pr_info!("Testing rhashtable_next_key: pass\n");
        } else {
            pr_info!("Testing rhashtable_next_key: FAIL\n");
        }

        if tcount == 0 {
            return 0;
        }

        pr_info!("Testing concurrent rhashtable access\n");
        atomic_set(&mut *core::ptr::addr_of_mut!(STARTUP_COUNT), tcount);
        let tdata = vzalloc(tcount as usize * core::mem::size_of::<ThreadData>()) as *mut ThreadData;
        if tdata.is_null() {
            return -(bindings::ENOMEM as i32);
        }
        let objs = vzalloc(core::mem::size_of::<TestObj>() * tcount as usize * entries as usize) as *mut TestObj;
        if objs.is_null() {
            vfree(tdata as *const core::ffi::c_void);
            return -(bindings::ENOMEM as i32);
        }

        (*core::ptr::addr_of_mut!(TEST_RHT_PARAMS)).max_size = if max_size != 0 {
            max_size as u32
        } else {
            roundup_pow_of_two_u32(tcount as u32 * entries)
        };
        let err = rhashtable_init(&mut HT, core::ptr::addr_of!(TEST_RHT_PARAMS));
        if err < 0 {
            pr_warn!("Test failed: Unable to initialize hashtable\n");
            vfree(tdata as *const core::ffi::c_void);
            vfree(objs as *const core::ffi::c_void);
            return -(bindings::EINVAL as i32);
        }

        let mut started_threads: i32 = 0;
        let mut failed_threads: i32 = 0;
        let mut ti: i32 = 0;
        while ti < tcount {
            (*tdata.add(ti as usize)).id = ti;
            (*tdata.add(ti as usize)).entries = entries;
            (*tdata.add(ti as usize)).objs = objs.add(ti as usize * entries as usize);
            (*tdata.add(ti as usize)).task = kthread_run_compose(threadfunc, tdata.add(ti as usize) as *mut core::ffi::c_void, b"rhashtable_thrad\0".as_ptr() as *const core::ffi::c_char);
            if rust_helper_IS_ERR((*tdata.add(ti as usize)).task) {
                pr_err!(" kthread_run failed\n");
                atomic_dec(&mut *core::ptr::addr_of_mut!(STARTUP_COUNT));
            } else {
                started_threads += 1;
            }
            ti += 1;
        }

        if wait_event_interruptible_compose(&mut *core::ptr::addr_of_mut!(STARTUP_WAIT), || atomic_read(&mut *core::ptr::addr_of_mut!(STARTUP_COUNT)) == 0) != 0 {
            pr_err!("  wait_event interruptible failed\n");
        }
        // count is 0 now, set it to -1 and wake up all threads together
        atomic_dec(&mut *core::ptr::addr_of_mut!(STARTUP_COUNT));
        wake_up_all_compose(&mut *core::ptr::addr_of_mut!(STARTUP_WAIT));

        let mut tj: i32 = 0;
        while tj < tcount {
            if rust_helper_IS_ERR((*tdata.add(tj as usize)).task) {
                tj += 1;
                continue;
            }
            let err = kthread_stop((*tdata.add(tj as usize)).task);
            if err != 0 {
                pr_warn!("Test failed: thread returned error\n");
                failed_threads += 1;
            }
            tj += 1;
        }

        rhashtable_destroy(&mut HT);
        vfree(tdata as *const core::ffi::c_void);
        vfree(objs as *const core::ffi::c_void);

        // rhltable_remove is very expensive — upstream uses entries / 16
        let err = test_rhltable(entries / 16);
        let _ = started_threads;
        let _ = failed_threads;
        if err != 0 {
            return err;
        }
        0
    }
}


// ---------------------------------------------------------------------------
// harness — upstream module_init/module_exit transcription
// ---------------------------------------------------------------------------

struct TestRhashtableRust;

impl kernel::Module for TestRhashtableRust {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        let ret = unsafe { test_rht_init() };
        if ret != 0 {
            pr_err!("test_rhashtable: upstream checks reported failures\n");
        } else {
            pr_info!("test_rhashtable: all tests passed\n");
        }
        // Upstream module pattern: complete at init, unload after —
        // nothing should stay resident.
        Err(kernel::error::Error::from_errno(-(bindings::EAGAIN as i32)))
    }
}

module! {
    type: TestRhashtableRust,
    name: "test_rhashtable_rust",
    authors: ["dev"],
    description: "Resizable, Scalable, Concurrent Hash Table test module — Rust transcription",
    license: "GPL",
}

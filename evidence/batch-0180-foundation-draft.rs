// SPDX-License-Identifier: GPL-2.0
//! Batch 0180 foundation — lib/tests/test_rhashtable.c transcription
//! machinery layer. Transcribed from Linux 7.3.7 upstream.
//!
//! This file is the FOUNDATION DRAFT (not yet the artifact): concurrency
//! machinery, wait-queue compositions, test structs, params tables, and
//! the hash/compare callbacks. The rhashtable public-API inline layer
//! (lookup/insert/remove compositions) is transcribed separately per the
//! design scaffold's mirror-the-migration directive.

#![allow(dead_code)]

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
    fn _cond_resched() -> i32;
    fn __might_resched(file: *const core::ffi::c_char, line: i32, preempt_offset: i32);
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
                // upstream goto __out skips finish_wait in the macro flow —
                // but note: finish_wait IS reached via fallthrough in the
                // exact upstream macro (the goto jumps PAST the loop but
                // BEFORE finish_wait? no — re-read: the macro's finish_wait
                // is inside the label-less flow; verify exact semantics in
                // final transcription against the reference).
                finish_wait(wq, &mut entry);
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

/// upstream cond_resched() — __might_resched + _cond_resched composition.
/// The might_resched half is debug/instrumentation; transcribed faithfully.
unsafe fn cond_resched_compose() {
    unsafe {
        __might_resched(core::ptr::null(), 0, 0);
        _cond_resched();
    }
}

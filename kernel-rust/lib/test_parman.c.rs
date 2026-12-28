// SPDX-License-Identifier: GPL-2.0-only
//! Rust implementation of Linux's `lib/test_parman.c` — validation harness
//! for the parman priority-array manager.
//!
//! Upstream authorship preserved (Jiri Pirko and contributors; upstream is
//! dual BSD/GPL — the migration preserves the GPL-compatible licensing as
//! with every batch).
//!
//! The upstream structure is preserved exactly: randomized priority/item
//! generation, budgeted random add/remove workload with bulk-noop cycles,
//! and the final array-consistency check (gap-freedom, priority ordering,
//! index correctness, used-count, tail-unused bound) — driven through the
//! already-migrated Rust parman implementation. This is differential
//! validation: the test's own mirror array is maintained by the transcribed
//! resize/move callbacks, and any divergence in the migrated parman's
//! index/ordering/maintenance logic produces a check failure.
//!
//! Documented transcription adaptations, each behavior-preserving:
//! - `pr_err` failure reports become per-checksite failure counters surfaced
//!   through the KUnit embedding and an init-path breakdown line (upstream's
//!   reports are printf-only — the failure is otherwise invisible in a
//!   built-in validation kernel; counters are strictly stronger).
//! - ERR_PTR/IS_ERR/PTR_ERR machinery transcribed with the upstream
//!   error-pointer arithmetic exactly.
//! - `kzalloc_obj` transcribed as zeroed allocation; `krealloc` resolves
//!   through the same noprof symbol upstream's macro chain reaches.

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong, c_void};
use kernel::prelude::*;

module! {
    type: TestParmanModule,
    name: "test_parman",
    authors: ["Jiri Pirko <jiri@mellanox.com>"],
    description: "Test module for parman",
    license: "GPL",
}

const TEST_PARMAN_PRIO_SHIFT: u32 = 7; // defines number of prios for testing
const TEST_PARMAN_PRIO_COUNT: usize = 1 << TEST_PARMAN_PRIO_SHIFT;
const TEST_PARMAN_PRIO_MASK: u32 = (TEST_PARMAN_PRIO_COUNT - 1) as u32;

const TEST_PARMAN_ITEM_SHIFT: u32 = 13; // defines a total number of items for testing
const TEST_PARMAN_ITEM_COUNT: usize = 1 << TEST_PARMAN_ITEM_SHIFT;
const TEST_PARMAN_ITEM_MASK: u32 = (TEST_PARMAN_ITEM_COUNT - 1) as u32;

const TEST_PARMAN_BASE_COUNT: c_ulong = 1 << 8;
const TEST_PARMAN_RESIZE_STEP_COUNT: c_ulong = 1 << 7;

const TEST_PARMAN_BULK_MAX_SHIFT: u32 = 2 + 7;
const TEST_PARMAN_BULK_MAX_COUNT: u32 = 1 << TEST_PARMAN_BULK_MAX_SHIFT;
const TEST_PARMAN_BULK_MAX_MASK: u32 = TEST_PARMAN_BULK_MAX_COUNT - 1;

const TEST_PARMAN_RUN_BUDGET: c_ulong = (TEST_PARMAN_ITEM_COUNT * 256) as c_ulong;

#[repr(C)]
struct TestParmanPrio {
    parman_prio: bindings::parman_prio,
    priority: c_ulong,
}

#[repr(C)]
struct TestParmanItem {
    parman_item: bindings::parman_item,
    prio: *mut TestParmanPrio,
    used: bool,
}

#[repr(C)]
struct TestParman {
    parman: *mut bindings::parman,
    prio_array: *mut *mut TestParmanItem,
    prio_array_limit: c_ulong,
    prios: [TestParmanPrio; TEST_PARMAN_PRIO_COUNT],
    items: [TestParmanItem; TEST_PARMAN_ITEM_COUNT],
    rnd: bindings::rnd_state,
    run_budget: c_ulong,
    bulk_budget: c_ulong,
    bulk_noop: bool,
    used_items: u32,
}

fn item_ptrs_size(count: c_ulong) -> usize {
    core::mem::size_of::<*mut TestParmanItem>() * count as usize
}

/// Failure counters replacing pr_err-only reporting — see header note.
static CHECK_FAILURES: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static LIMIT_FAILURES: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static GAP_FAILURES: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static ORDER_FAILURES: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static INDEX_FAILURES: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static COUNT_FAILURES: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static TAIL_FAILURES: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static ADD_FAILURES: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

fn tally(counter: &core::sync::atomic::AtomicU32) {
    CHECK_FAILURES.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
    counter.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
}

unsafe extern "C" {
    fn parman_create(ops: *const bindings::parman_ops, priv_: *mut c_void) -> *mut bindings::parman;
    fn parman_destroy(parman: *mut bindings::parman);
    fn parman_prio_init(parman: *mut bindings::parman, prio: *mut bindings::parman_prio, priority: c_ulong);
    fn parman_prio_fini(prio: *mut bindings::parman_prio);
    fn parman_item_add(parman: *mut bindings::parman, prio: *mut bindings::parman_prio, item: *mut bindings::parman_item) -> c_int;
    fn parman_item_remove(parman: *mut bindings::parman, prio: *mut bindings::parman_prio, item: *mut bindings::parman_item);
    fn prandom_u32_state(state: *mut bindings::rnd_state) -> u32;
    fn krealloc_node_align_noprof(objp: *const c_void, new_size: usize, align: c_ulong, flags: bindings::gfp_t, nid: c_int) -> *mut c_void;
}

/// `krealloc(p, size, flags)` — resolves through the same noprof symbol
/// upstream's macro chain reaches (align 1, NUMA_NO_NODE).
unsafe fn krealloc(p: *const c_void, new_size: usize, flags: bindings::gfp_t) -> *mut c_void {
    unsafe { krealloc_node_align_noprof(p, new_size, 1, flags, bindings::NUMA_NO_NODE as c_int) }
}

/// Upstream `test_parman_resize` — exact transcription. Note upstream's
/// ordering: the krealloc happens before the new_count == 0 early return,
/// which is what frees the array on the zero-count path.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn test_parman_resize(priv_: *mut c_void, new_count: c_ulong) -> c_int {
    unsafe {
        let test_parman = priv_ as *mut TestParman;
        let prio_array = krealloc(
            (*test_parman).prio_array.cast::<c_void>(),
            item_ptrs_size(new_count),
            bindings::GFP_KERNEL,
        )
        .cast::<*mut TestParmanItem>();
        if new_count == 0 {
            return 0;
        }
        if prio_array.is_null() {
            return -(bindings::ENOMEM as c_int);
        }
        let old_count = (*test_parman).prio_array_limit;
        if new_count > old_count {
            core::ptr::write_bytes(
                prio_array.add(old_count as usize),
                0,
                (new_count - old_count) as usize,
            );
        }
        (*test_parman).prio_array = prio_array;
        (*test_parman).prio_array_limit = new_count;
        0
    }
}

/// Upstream `test_parman_move` — exact transcription.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn test_parman_move(priv_: *mut c_void, from_index: c_ulong, to_index: c_ulong, count: c_ulong) {
    unsafe {
        let test_parman = priv_ as *mut TestParman;
        let prio_array = (*test_parman).prio_array;

        core::ptr::copy(
            prio_array.add(from_index as usize),
            prio_array.add(to_index as usize),
            count as usize,
        );
        core::ptr::write_bytes(prio_array.add(from_index as usize), 0, count as usize);
    }
}

/// The upstream `test_parman_lsort_ops` static — same layout, same values.
static TEST_PARMAN_LSORT_OPS: bindings::parman_ops = bindings::parman_ops {
    base_count: TEST_PARMAN_BASE_COUNT,
    resize_step: TEST_PARMAN_RESIZE_STEP_COUNT,
    resize: Some(test_parman_resize),
    move_: Some(test_parman_move),
    algo: bindings::parman_algo_type_PARMAN_ALGO_TYPE_LSORT,
};

/// `prandom_seed_state` — exact transcription of the upstream static inline
/// (verified against __seed semantics in batch 0159).
unsafe fn prandom_seed_state(state: *mut bindings::rnd_state, seed: u64) {
    let i = (((seed >> 32) ^ (seed << 10) ^ seed) & 0xffffffff) as u32;
    unsafe {
        (*state).s1 = if i < 2 { i.wrapping_add(2) } else { i };
        (*state).s2 = if i < 8 { i.wrapping_add(8) } else { i };
        (*state).s3 = if i < 16 { i.wrapping_add(16) } else { i };
        (*state).s4 = if i < 128 { i.wrapping_add(128) } else { i };
    }
}

unsafe fn test_parman_rnd_init(test_parman: *mut TestParman) {
    unsafe {
        prandom_seed_state(core::ptr::addr_of_mut!((*test_parman).rnd), 3141592653589793238);
    }
}

unsafe fn test_parman_rnd_get(test_parman: *mut TestParman) -> u32 {
    unsafe { prandom_u32_state(core::ptr::addr_of_mut!((*test_parman).rnd)) }
}

/// Upstream `test_parman_priority_gen` — exact transcription including the
/// regeneration-on-collision loop.
unsafe fn test_parman_priority_gen(test_parman: *mut TestParman) -> c_ulong {
    unsafe {
        loop {
            let priority = test_parman_rnd_get(test_parman) as c_ulong;
            if priority == 0 {
                continue;
            }
            let mut collision = false;
            for i in 0..TEST_PARMAN_PRIO_COUNT {
                let prio = core::ptr::addr_of_mut!((*test_parman).prios[i]);
                if (*prio).priority == 0 {
                    break;
                }
                if (*prio).priority == priority {
                    collision = true;
                    break;
                }
            }
            if collision {
                continue;
            }
            return priority;
        }
    }
}

unsafe fn test_parman_prios_init(test_parman: *mut TestParman) {
    unsafe {
        for i in 0..TEST_PARMAN_PRIO_COUNT {
            let prio = core::ptr::addr_of_mut!((*test_parman).prios[i]);
            // Assign random unique priority to each prio structure
            (*prio).priority = test_parman_priority_gen(test_parman);
            parman_prio_init(
                (*test_parman).parman,
                core::ptr::addr_of_mut!((*prio).parman_prio),
                (*prio).priority,
            );
        }
    }
}

unsafe fn test_parman_prios_fini(test_parman: *mut TestParman) {
    unsafe {
        for i in 0..TEST_PARMAN_PRIO_COUNT {
            let prio = core::ptr::addr_of_mut!((*test_parman).prios[i]);
            parman_prio_fini(core::ptr::addr_of_mut!((*prio).parman_prio));
        }
    }
}

unsafe fn test_parman_items_init(test_parman: *mut TestParman) {
    unsafe {
        for i in 0..TEST_PARMAN_ITEM_COUNT {
            let item = core::ptr::addr_of_mut!((*test_parman).items[i]);
            let prio_index = (test_parman_rnd_get(test_parman) & TEST_PARMAN_PRIO_MASK) as usize;
            // Assign random prio to each item structure
            (*item).prio = core::ptr::addr_of_mut!((*test_parman).prios[prio_index]);
        }
    }
}

unsafe fn test_parman_items_fini(test_parman: *mut TestParman) {
    unsafe {
        for i in 0..TEST_PARMAN_ITEM_COUNT {
            let item = core::ptr::addr_of_mut!((*test_parman).items[i]);
            if !(*item).used {
                continue;
            }
            parman_item_remove(
                (*test_parman).parman,
                core::ptr::addr_of_mut!((*(*item).prio).parman_prio),
                core::ptr::addr_of_mut!((*item).parman_item),
            );
        }
    }
}

const MAX_ERRNO_ULONG: c_ulong = 4095;

fn err_ptr(err: c_int) -> *mut c_void {
    err as i64 as *mut c_void
}

fn is_err(ptr: *const c_void) -> bool {
    (ptr as c_ulong) >= (-(MAX_ERRNO_ULONG as i64)) as c_ulong
}

fn ptr_err(ptr: *const c_void) -> c_int {
    (ptr as i64) as c_int
}

/// Upstream `test_parman_create` — exact transcription including error-path
/// ordering.
unsafe fn test_parman_create(ops: &'static bindings::parman_ops) -> *mut TestParman {
    unsafe {
        // kzalloc_obj(*test_parman)
        let bytes = core::mem::size_of::<TestParman>();
        let test_parman = bindings::__kmalloc_noprof(bytes, bindings::GFP_KERNEL).cast::<TestParman>();
        if test_parman.is_null() {
            return err_ptr(-(bindings::ENOMEM as c_int)).cast::<TestParman>();
        }
        core::ptr::write_bytes(test_parman, 0, 1);

        let mut err = test_parman_resize(test_parman.cast::<c_void>(), TEST_PARMAN_BASE_COUNT);
        if err != 0 {
            bindings::kfree(test_parman.cast::<c_void>());
            return err_ptr(err).cast::<TestParman>();
        }
        (*test_parman).parman = parman_create(ops, test_parman.cast::<c_void>());
        if (*test_parman).parman.is_null() {
            err = -(bindings::ENOMEM as c_int);
            // err_parman_create:
            test_parman_resize(test_parman.cast::<c_void>(), 0);
            bindings::kfree(test_parman.cast::<c_void>());
            return err_ptr(err).cast::<TestParman>();
        }
        test_parman_rnd_init(test_parman);
        test_parman_prios_init(test_parman);
        test_parman_items_init(test_parman);
        (*test_parman).run_budget = TEST_PARMAN_RUN_BUDGET;
        test_parman
    }
}

/// Upstream `test_parman_destroy` — exact transcription.
unsafe fn test_parman_destroy(test_parman: *mut TestParman) {
    unsafe {
        test_parman_items_fini(test_parman);
        test_parman_prios_fini(test_parman);
        parman_destroy((*test_parman).parman);
        test_parman_resize(test_parman.cast::<c_void>(), 0);
        bindings::kfree(test_parman.cast::<c_void>());
    }
}

/// Upstream `test_parman_run_check_budgets` — exact transcription including
/// the post-decrement semantics on both budgets.
unsafe fn test_parman_run_check_budgets(test_parman: *mut TestParman) -> bool {
    unsafe {
        let rb = (*test_parman).run_budget;
        (*test_parman).run_budget = rb.wrapping_sub(1);
        if rb == 0 {
            return false;
        }
        let bb = (*test_parman).bulk_budget;
        (*test_parman).bulk_budget = bb.wrapping_sub(1);
        if bb != 0 {
            return true;
        }

        (*test_parman).bulk_budget = (test_parman_rnd_get(test_parman) & TEST_PARMAN_BULK_MAX_MASK) as c_ulong;
        (*test_parman).bulk_noop = test_parman_rnd_get(test_parman) & 1 != 0;
        true
    }
}

/// Upstream `test_parman_run` — exact transcription.
unsafe fn test_parman_run(test_parman: *mut TestParman) -> c_int {
    unsafe {
        let mut i = test_parman_rnd_get(test_parman);

        while test_parman_run_check_budgets(test_parman) {
            let item_index = (i & TEST_PARMAN_ITEM_MASK) as usize;
            i = i.wrapping_add(1);
            let item = core::ptr::addr_of_mut!((*test_parman).items[item_index]);

            if (*test_parman).bulk_noop {
                continue;
            }

            if !(*item).used {
                let err = parman_item_add(
                    (*test_parman).parman,
                    core::ptr::addr_of_mut!((*(*item).prio).parman_prio),
                    core::ptr::addr_of_mut!((*item).parman_item),
                );
                if err != 0 {
                    tally(&ADD_FAILURES);
                    return err;
                }
                *(*test_parman).prio_array.add((*item).parman_item.index as usize) = item;
                (*test_parman).used_items = (*test_parman).used_items.wrapping_add(1);
            } else {
                *(*test_parman).prio_array.add((*item).parman_item.index as usize) = core::ptr::null_mut();
                parman_item_remove(
                    (*test_parman).parman,
                    core::ptr::addr_of_mut!((*(*item).prio).parman_prio),
                    core::ptr::addr_of_mut!((*item).parman_item),
                );
                (*test_parman).used_items = (*test_parman).used_items.wrapping_sub(1);
            }
            (*item).used = !(*item).used;
        }
        0
    }
}

/// Upstream `test_parman_check_array` — exact transcription with the pr_err
/// reports recorded as per-checksite counters.
unsafe fn test_parman_check_array(test_parman: *mut TestParman, gaps_allowed: bool) -> c_int {
    unsafe {
        let mut last_unused_items: u32 = 0;
        let mut last_priority: c_ulong = 0;
        let mut used_items: u32 = 0;

        if (*test_parman).prio_array_limit < TEST_PARMAN_BASE_COUNT {
            tally(&LIMIT_FAILURES);
            return -(bindings::EINVAL as c_int);
        }

        for i in 0..(*test_parman).prio_array_limit as usize {
            let item = *(*test_parman).prio_array.add(i);

            if item.is_null() {
                last_unused_items = last_unused_items.wrapping_add(1);
                continue;
            }
            if last_unused_items != 0 && !gaps_allowed {
                tally(&GAP_FAILURES);
                return -(bindings::EINVAL as c_int);
            }

            last_unused_items = 0;
            used_items = used_items.wrapping_add(1);

            if (*(*item).prio).priority < last_priority {
                tally(&ORDER_FAILURES);
                return -(bindings::EINVAL as c_int);
            }
            last_priority = (*(*item).prio).priority;

            if (*item).parman_item.index as usize != i {
                tally(&INDEX_FAILURES);
                return -(bindings::EINVAL as c_int);
            }
        }

        if used_items != (*test_parman).used_items {
            tally(&COUNT_FAILURES);
            return -(bindings::EINVAL as c_int);
        }

        if last_unused_items as c_ulong >= TEST_PARMAN_RESIZE_STEP_COUNT {
            tally(&TAIL_FAILURES);
            return -(bindings::EINVAL as c_int);
        }

        pr_info!("Priority array check successful\n");
        0
    }
}

/// Upstream `test_parman_lsort` — exact transcription.
unsafe fn test_parman_lsort() -> c_int {
    unsafe {
        let test_parman = test_parman_create(&TEST_PARMAN_LSORT_OPS);
        if is_err(test_parman.cast::<c_void>()) {
            return ptr_err(test_parman.cast::<c_void>());
        }

        let mut err = test_parman_run(test_parman);
        if err == 0 {
            err = test_parman_check_array(test_parman, false);
        }
        test_parman_destroy(test_parman);
        err
    }
}

/// Run the upstream test sequence. Returns the failure counter state; the
/// init-path error return (upstream's exact value) is reported separately.
unsafe fn run_parman_tests() -> (c_int, u32) {
    CHECK_FAILURES.store(0, core::sync::atomic::Ordering::Relaxed);
    LIMIT_FAILURES.store(0, core::sync::atomic::Ordering::Relaxed);
    GAP_FAILURES.store(0, core::sync::atomic::Ordering::Relaxed);
    ORDER_FAILURES.store(0, core::sync::atomic::Ordering::Relaxed);
    INDEX_FAILURES.store(0, core::sync::atomic::Ordering::Relaxed);
    COUNT_FAILURES.store(0, core::sync::atomic::Ordering::Relaxed);
    TAIL_FAILURES.store(0, core::sync::atomic::Ordering::Relaxed);
    ADD_FAILURES.store(0, core::sync::atomic::Ordering::Relaxed);
    let rc = unsafe { test_parman_lsort() };
    (rc, CHECK_FAILURES.load(core::sync::atomic::Ordering::Relaxed))
}

struct TestParmanModule;

impl kernel::Module for TestParmanModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        let (rc, failures) = unsafe { run_parman_tests() };
        if rc != 0 || failures != 0 {
            pr_err!(
                "test_parman: rc {} failures {} (limit {} gap {} order {} index {} count {} tail {} add {})\n",
                rc,
                failures,
                LIMIT_FAILURES.load(core::sync::atomic::Ordering::Relaxed),
                GAP_FAILURES.load(core::sync::atomic::Ordering::Relaxed),
                ORDER_FAILURES.load(core::sync::atomic::Ordering::Relaxed),
                INDEX_FAILURES.load(core::sync::atomic::Ordering::Relaxed),
                COUNT_FAILURES.load(core::sync::atomic::Ordering::Relaxed),
                TAIL_FAILURES.load(core::sync::atomic::Ordering::Relaxed),
                ADD_FAILURES.load(core::sync::atomic::Ordering::Relaxed),
            );
        }
        // Upstream returns test_parman_lsort()'s result from init — success
        // leaves the module resident. Transcribed: failure of the upstream
        // sequence fails init with the same error value.
        if rc != 0 {
            return Err(kernel::error::Error::from_errno(rc));
        }
        Ok(TestParmanModule)
    }
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(test_parman_rust)]
mod tests {
    use super::*;

    /// The upstream parman workload — 2M budgeted random add/remove cycles
    /// across 8192 items and 128 priorities with randomized bulk-noop
    /// stretches — must complete with a consistent final array: gap-free,
    /// priority-ordered, index-correct, count-exact, tail-bounded.
    #[test]
    fn upstream_parman_lsort_passes() {
        let (rc, failures) = unsafe { run_parman_tests() };
        assert_eq!(rc, 0);
        assert_eq!(failures, 0);
    }
}

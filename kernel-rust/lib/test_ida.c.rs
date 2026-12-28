// SPDX-License-Identifier: GPL-2.0+
//! Rust implementation of Linux's `lib/test_ida.c` — tests for the IDA API.
//!
//! Copyright (c) 2016-2018 Microsoft Corporation
//! Copyright (c) 2018 Oracle Corporation
//! Author: Matthew Wilcox <willy@infradead.org>
//!
//! The upstream checks, ordering, and inverted-logic `IDA_BUG_ON` accounting
//! are preserved exactly — including upstream's inverted module-init return
//! `(tests_run != tests_passed) ? 0 : -EINVAL`, which makes a fully passing
//! run report module-load failure and vice versa. That upstream behaviour is
//! transcribed faithfully rather than corrected, and the KUnit embedding
//! evaluates the pass counters directly so validation is not subject to it.
//!
//! Documented transcription deviations, both behaviour-preserving:
//! - Upstream's `DEFINE_IDA` static initializer becomes a runtime zeroed
//!   `struct ida` with `xa_flags` set to `IDA_INIT_FLAGS`, matching the
//!   validated embedded-test pattern of the migrated `idr.c` implementation
//!   (zeroed spinlock storage is the same bit pattern the static initializer
//!   produces in this configuration).
//! - `ida_dump` is empty under `__KERNEL__` upstream and remains empty.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong};
use kernel::prelude::*;
use core::sync::atomic::{AtomicU32, Ordering};

module! {
    type: TestIda,
    name: "test_ida",
    authors: ["Matthew Wilcox <willy@infradead.org>"],
    description: "Test the IDA API",
    license: "GPL",
}

unsafe extern "C" {
    fn ida_alloc_range(ida: *mut bindings::ida, min: c_uint, max: c_uint, gfp: bindings::gfp_t) -> c_int;
    fn ida_free(ida: *mut bindings::ida, id: c_uint);
    fn ida_destroy(ida: *mut bindings::ida);
    fn ida_find_first_range(ida: *mut bindings::ida, min: c_uint, max: c_uint) -> c_int;
    fn dump_stack();
}

/// `ida_alloc()` — upstream static inline wrapper over `ida_alloc_range`.
unsafe fn ida_alloc(ida: *mut bindings::ida, gfp: bindings::gfp_t) -> c_int {
    unsafe { ida_alloc_range(ida, 0, !0u32, gfp) }
}

/// `ida_alloc_min()` — upstream static inline wrapper.
unsafe fn ida_alloc_min(ida: *mut bindings::ida, min: c_uint, gfp: bindings::gfp_t) -> c_int {
    unsafe { ida_alloc_range(ida, min, !0u32, gfp) }
}

/// `ida_is_empty()` — upstream static inline: `xa_empty(&ida->xa)` where
/// `xa_empty` is `xa->xa_head == NULL`.
unsafe fn ida_is_empty(ida: *mut bindings::ida) -> bool {
    unsafe { (*ida).xa.xa_head.is_null() }
}

/// `ida_exists()` — upstream static inline wrapper.
unsafe fn ida_exists(ida: *mut bindings::ida, id: c_uint) -> bool {
    unsafe { ida_find_first_range(ida, id, id) == id as c_int }
}

/// `ida_find_first()` — upstream static inline wrapper.
unsafe fn ida_find_first(ida: *mut bindings::ida) -> c_int {
    unsafe { ida_find_first_range(ida, 0, !0u32) }
}

/// `IDA_BITMAP_BITS` — `(IDA_CHUNK_SIZE / sizeof(long)) * sizeof(long) * 8`
/// with IDA_CHUNK_SIZE=128 and 8-byte longs on x86-64: 1024.
const IDA_BITMAP_BITS: c_ulong = 1024;
/// `IDA_INIT_FLAGS` — `XA_FLAGS_LOCK_IRQ | XA_FLAGS_ALLOC`; XA_LOCK_IRQ is
/// enum value 1 and XA_FLAGS_ALLOC is taken from the generated bindings.
const IDA_INIT_FLAGS: bindings::gfp_t = 1 | bindings::XA_FLAGS_ALLOC;

const BITS_PER_LONG: c_ulong = 64;
const INT_MAX: c_ulong = 0x7fffffff;

// Upstream uses plain static counters in a single-threaded init/test
// context. Atomics with relaxed ordering are behaviorally identical there and
// satisfy Rust's shared-reference aliasing rules — a documented idiom
// adaptation with no observable difference.
static TESTS_RUN: AtomicU32 = AtomicU32::new(0);
static TESTS_PASSED: AtomicU32 = AtomicU32::new(0);

/// Upstream `ida_dump` is empty under `__KERNEL__`.
unsafe fn ida_dump(_ida: *mut bindings::ida) {}

/// The upstream `IDA_BUG_ON` accounting macro: increments the run counter,
/// and if the condition holds dumps state; otherwise increments the pass
/// counter. Note the inverted sense — passing means the condition is false.
macro_rules! ida_bug_on {
    ($ida:expr, $cond:expr) => {{
        TESTS_RUN.fetch_add(1, Ordering::Relaxed);
        if $cond {
            // SAFETY-Free in context: macro is only expanded inside `unsafe
            // fn` bodies; the crate permits unsafe ops there.
            ida_dump($ida);
            dump_stack();
        } else {
            TESTS_PASSED.fetch_add(1, Ordering::Relaxed);
        }
    }};
}

/// Straightforward checks that allocating and freeing IDs work.
unsafe fn ida_check_alloc(ida: *mut bindings::ida) {
    unsafe {
        for i in 0..10000i32 {
            ida_bug_on!(ida, ida_alloc(ida, bindings::GFP_KERNEL) != i);
        }

        ida_free(ida, 20);
        ida_free(ida, 21);
        // Upstream declares `id` uninitialized; Rust's deferred
        // initialization matches — assignment precedes every read exactly as
        // in the C control flow.
        let mut id: c_int;
        for i in 0..3 {
            id = ida_alloc(ida, bindings::GFP_KERNEL);
            ida_bug_on!(ida, id < 0);
            if i == 2 {
                ida_bug_on!(ida, id != 10000);
            }
        }

        for i in 0..5000u32 {
            ida_free(ida, i);
        }

        ida_bug_on!(ida, ida_alloc_min(ida, 5000, bindings::GFP_KERNEL) != 10001);
        ida_destroy(ida);

        ida_bug_on!(ida, !ida_is_empty(ida));
    }
}

/// Destroy an IDA with a single entry at @base.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ida_check_destroy_1(ida: *mut bindings::ida, base: c_uint) {
    unsafe {
        ida_bug_on!(ida, ida_alloc_min(ida, base, bindings::GFP_KERNEL) != base as c_int);
        ida_bug_on!(ida, ida_is_empty(ida));
        ida_destroy(ida);
        ida_bug_on!(ida, !ida_is_empty(ida));
    }
}

/// Check that ida_destroy and ida_is_empty work.
unsafe fn ida_check_destroy(ida: *mut bindings::ida) {
    unsafe {
        ida_bug_on!(ida, !ida_is_empty(ida));
        ida_destroy(ida);
        ida_bug_on!(ida, !ida_is_empty(ida));

        ida_check_destroy_1(ida, 0);
        ida_check_destroy_1(ida, 1);
        ida_check_destroy_1(ida, 1023);
        ida_check_destroy_1(ida, 1024);
        ida_check_destroy_1(ida, 12345678);
    }
}

/// Check what happens when we fill a leaf and then delete it. This may
/// discover mishandling of IDR_FREE.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ida_check_leaf(ida: *mut bindings::ida, base: c_ulong) {
    unsafe {
        let mut i: c_ulong = 0;
        while i < IDA_BITMAP_BITS {
            ida_bug_on!(
                ida,
                ida_alloc_min(ida, base as c_uint, bindings::GFP_KERNEL) != (base + i) as c_int
            );
            i += 1;
        }

        ida_destroy(ida);
        ida_bug_on!(ida, !ida_is_empty(ida));

        ida_bug_on!(ida, ida_alloc(ida, bindings::GFP_KERNEL) != 0);
        ida_bug_on!(ida, ida_is_empty(ida));
        ida_free(ida, 0);
        ida_bug_on!(ida, !ida_is_empty(ida));
    }
}

/// Check allocations up to and slightly above the maximum allowed (2^31-1) ID.
unsafe fn ida_check_max(ida: *mut bindings::ida) {
    unsafe {
        let mut j: c_ulong = 1;
        while j < 65537 {
            let base: c_ulong = (1u64 << 31) as c_ulong - j;
            let mut i: c_ulong = 0;
            while i < j {
                ida_bug_on!(
                    ida,
                    ida_alloc_min(ida, base as c_uint, bindings::GFP_KERNEL) != (base + i) as c_int
                );
                i += 1;
            }
            ida_bug_on!(
                ida,
                ida_alloc_min(ida, base as c_uint, bindings::GFP_KERNEL) != -(bindings::ENOSPC as c_int)
            );
            ida_destroy(ida);
            ida_bug_on!(ida, !ida_is_empty(ida));
            j *= 2;
        }
    }
}

/// Check handling of conversions between exceptional entries and full bitmaps.
unsafe fn ida_check_conv(ida: *mut bindings::ida) {
    unsafe {
        let mut i: c_ulong = 0;
        while i < IDA_BITMAP_BITS * 2 {
            ida_bug_on!(ida, ida_alloc_min(ida, (i + 1) as c_uint, bindings::GFP_KERNEL) != (i + 1) as c_int);
            ida_bug_on!(
                ida,
                ida_alloc_min(ida, (i + BITS_PER_LONG) as c_uint, bindings::GFP_KERNEL) != (i + BITS_PER_LONG) as c_int
            );
            ida_free(ida, (i + 1) as c_uint);
            ida_free(ida, (i + BITS_PER_LONG) as c_uint);
            ida_bug_on!(ida, !ida_is_empty(ida));
            i += IDA_BITMAP_BITS;
        }

        let mut i: c_ulong = 0;
        while i < IDA_BITMAP_BITS * 2 {
            ida_bug_on!(ida, ida_alloc(ida, bindings::GFP_KERNEL) != i as c_int);
            i += 1;
        }
        let mut i: c_ulong = IDA_BITMAP_BITS * 2;
        while i > 0 {
            ida_free(ida, (i - 1) as c_uint);
            i -= 1;
        }
        ida_bug_on!(ida, !ida_is_empty(ida));

        let mut i: c_ulong = 0;
        while i < IDA_BITMAP_BITS + BITS_PER_LONG - 4 {
            ida_bug_on!(ida, ida_alloc(ida, bindings::GFP_KERNEL) != i as c_int);
            i += 1;
        }
        let mut i: c_ulong = IDA_BITMAP_BITS + BITS_PER_LONG - 4;
        while i > 0 {
            ida_free(ida, (i - 1) as c_uint);
            i -= 1;
        }
        ida_bug_on!(ida, !ida_is_empty(ida));
    }
}

/// Check various situations where we attempt to free an ID we don't own.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ida_check_bad_free(ida: *mut bindings::ida) {
    unsafe {
        pr_info!("vvv Ignore \"not allocated\" warnings\n");
        // IDA is empty; all of these will fail
        ida_free(ida, 0);
        for i in 0..31u32 {
            ida_free(ida, 1u32 << i);
        }

        // IDA contains a single value entry
        ida_bug_on!(ida, ida_alloc_min(ida, 3, bindings::GFP_KERNEL) != 3);
        ida_free(ida, 0);
        for i in 0..31u32 {
            ida_free(ida, 1u32 << i);
        }

        // IDA contains a single bitmap
        ida_bug_on!(ida, ida_alloc_min(ida, 1023, bindings::GFP_KERNEL) != 1023);
        ida_free(ida, 0);
        for i in 0..31u32 {
            ida_free(ida, 1u32 << i);
        }

        // IDA contains a tree
        ida_bug_on!(
            ida,
            ida_alloc_min(ida, (1 << 20) - 1, bindings::GFP_KERNEL) != (1 << 20) - 1
        );
        ida_free(ida, 0);
        for i in 0..31u32 {
            ida_free(ida, 1u32 << i);
        }
        pr_info!("^^^ \"not allocated\" warnings over\n");

        ida_free(ida, 3);
        ida_free(ida, 1023);
        ida_free(ida, (1 << 20) - 1);

        ida_bug_on!(ida, !ida_is_empty(ida));
    }
}

/// Check ida_find_first_range() and variants.
unsafe fn ida_check_find_first(ida: *mut bindings::ida) {
    unsafe {
        // IDA is empty; all of the below should not exist
        ida_bug_on!(ida, ida_exists(ida, 0));
        ida_bug_on!(ida, ida_exists(ida, 3));
        ida_bug_on!(ida, ida_exists(ida, 63));
        ida_bug_on!(ida, ida_exists(ida, 1023));
        ida_bug_on!(ida, ida_exists(ida, (1 << 20) - 1));

        // IDA contains a single value entry
        ida_bug_on!(ida, ida_alloc_min(ida, 3, bindings::GFP_KERNEL) != 3);
        ida_bug_on!(ida, ida_exists(ida, 0));
        ida_bug_on!(ida, !ida_exists(ida, 3));
        ida_bug_on!(ida, ida_exists(ida, 63));
        ida_bug_on!(ida, ida_exists(ida, 1023));
        ida_bug_on!(ida, ida_exists(ida, (1 << 20) - 1));

        ida_bug_on!(ida, ida_alloc_min(ida, 63, bindings::GFP_KERNEL) != 63);
        ida_bug_on!(ida, ida_exists(ida, 0));
        ida_bug_on!(ida, !ida_exists(ida, 3));
        ida_bug_on!(ida, !ida_exists(ida, 63));
        ida_bug_on!(ida, ida_exists(ida, 1023));
        ida_bug_on!(ida, ida_exists(ida, (1 << 20) - 1));

        // IDA contains a single bitmap
        ida_bug_on!(ida, ida_alloc_min(ida, 1023, bindings::GFP_KERNEL) != 1023);
        ida_bug_on!(ida, ida_exists(ida, 0));
        ida_bug_on!(ida, !ida_exists(ida, 3));
        ida_bug_on!(ida, !ida_exists(ida, 63));
        ida_bug_on!(ida, !ida_exists(ida, 1023));
        ida_bug_on!(ida, ida_exists(ida, (1 << 20) - 1));

        // IDA contains a tree
        ida_bug_on!(
            ida,
            ida_alloc_min(ida, (1 << 20) - 1, bindings::GFP_KERNEL) != (1 << 20) - 1
        );
        ida_bug_on!(ida, ida_exists(ida, 0));
        ida_bug_on!(ida, !ida_exists(ida, 3));
        ida_bug_on!(ida, !ida_exists(ida, 63));
        ida_bug_on!(ida, !ida_exists(ida, 1023));
        ida_bug_on!(ida, !ida_exists(ida, (1 << 20) - 1));

        let enoent = -(bindings::ENOENT as c_int);
        let einval = -(bindings::EINVAL as c_int);
        // Now try to find first
        ida_bug_on!(ida, ida_find_first(ida) != 3);
        ida_bug_on!(ida, ida_find_first_range(ida, !0u32, 2) != einval);
        ida_bug_on!(ida, ida_find_first_range(ida, 0, 2) != enoent); // no used ID
        ida_bug_on!(ida, ida_find_first_range(ida, 0, 3) != 3);
        ida_bug_on!(ida, ida_find_first_range(ida, 1, 3) != 3);
        ida_bug_on!(ida, ida_find_first_range(ida, 3, 3) != 3);
        ida_bug_on!(ida, ida_find_first_range(ida, 2, 4) != 3);
        ida_bug_on!(ida, ida_find_first_range(ida, 4, 3) != enoent); // min > max, fail
        ida_bug_on!(ida, ida_find_first_range(ida, 4, 60) != enoent); // no used ID
        ida_bug_on!(ida, ida_find_first_range(ida, 4, 64) != 63);
        ida_bug_on!(ida, ida_find_first_range(ida, 63, 63) != 63);
        ida_bug_on!(ida, ida_find_first_range(ida, 64, 1026) != 1023);
        ida_bug_on!(ida, ida_find_first_range(ida, 1023, 1023) != 1023);
        ida_bug_on!(ida, ida_find_first_range(ida, 1023, (1 << 20) - 1) != 1023);
        ida_bug_on!(ida, ida_find_first_range(ida, 1024, (1 << 20) - 1) != (1 << 20) - 1);
        ida_bug_on!(ida, ida_find_first_range(ida, 1 << 20, INT_MAX as c_uint) != enoent);

        ida_free(ida, 3);
        ida_free(ida, 63);
        ida_free(ida, 1023);
        ida_free(ida, (1 << 20) - 1);

        ida_bug_on!(ida, !ida_is_empty(ida));
    }
}

/// Run the full upstream check suite against a runtime-initialized IDA.
/// Returns (tests_run, tests_passed).
unsafe fn run_ida_checks() -> (u32, u32) {
    unsafe {
        TESTS_RUN.store(0, Ordering::Relaxed);
        TESTS_PASSED.store(0, Ordering::Relaxed);

        // Runtime initialization replacing upstream's static DEFINE_IDA —
        // see the file-header deviation note.
        let mut ida: bindings::ida = core::mem::zeroed();
        ida.xa.xa_flags = IDA_INIT_FLAGS;
        let idap = core::ptr::addr_of_mut!(ida);

        ida_bug_on!(idap, !ida_is_empty(idap));
        ida_check_alloc(idap);
        ida_check_destroy(idap);
        ida_check_leaf(idap, 0);
        ida_check_leaf(idap, 1024);
        ida_check_leaf(idap, 1024 * 64);
        ida_check_max(idap);
        ida_check_conv(idap);
        ida_check_bad_free(idap);
        ida_check_find_first(idap);

        let passed = TESTS_PASSED.load(Ordering::Relaxed);
        let run = TESTS_RUN.load(Ordering::Relaxed);
        pr_info!("IDA: {} of {} tests passed\n", passed, run);
        (run, passed)
    }
}

struct TestIda;

impl kernel::Module for TestIda {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        let (run, passed) = unsafe { run_ida_checks() };
        // Upstream's inverted module-init return preserved exactly:
        // `(tests_run != tests_passed) ? 0 : -EINVAL`.
        if run != passed {
            Ok(TestIda)
        } else {
            Err(kernel::error::Error::from_errno(-(bindings::EINVAL as c_int)))
        }
    }
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(test_ida_rust)]
mod tests {
    use super::*;

    /// The upstream IDA check suite must pass every one of its checks.
    #[test]
    fn upstream_ida_checks_all_pass() {
        let (run, passed) = unsafe { run_ida_checks() };
        assert_eq!(run, passed);
    }
}

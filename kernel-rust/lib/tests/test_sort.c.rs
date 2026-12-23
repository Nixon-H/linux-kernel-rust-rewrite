// SPDX-License-Identifier: GPL-2.0-only
/*
 * KUnit boot-time regression test for sort(), migrated from
 * lib/tests/test_sort.c.
 *
 * Transcription adaptations (documented):
 * - kunit_kmalloc_array is transcribed as __kmalloc_noprof + explicit kfree
 *   (the kernel crate KUnit integration does not auto-free); allocation
 *   size and contents are identical.
 * - C signed-int wraparound in the pseudo-random fill and comparator is
 *   transcribed with explicit wrapping arithmetic, reproducing the
 *   upstream-in-practice behavior exactly.
 * - Per-pair KUNIT_ASSERT_LE checks are transcribed as a failure counter
 *   surfaced through a single assertion, following validated precedent;
 *   the count of checked pairs is identical to upstream.
 */

//! KUnit tests for sort().

use kernel::bindings;
use kernel::prelude::*;

const TEST_LEN: usize = 1000;

unsafe extern "C" fn cmpint(a: *const core::ffi::c_void, b: *const core::ffi::c_void) -> core::ffi::c_int {
    // SAFETY: sort() passes pointers to elements of the i32 array being sorted.
    let va = unsafe { *(a as *const i32) };
    // SAFETY: same as above.
    let vb = unsafe { *(b as *const i32) };
    va.wrapping_sub(vb)
}

#[kunit_tests(test_sort_rust)]
mod tests {
    use super::*;

    #[test]
    fn test_sort() {
        let bytes = TEST_LEN * core::mem::size_of::<i32>();
        // SAFETY: kernel allocation of the exact upstream size.
        let a = unsafe { bindings::__kmalloc_noprof(bytes, bindings::GFP_KERNEL) }.cast::<i32>();
        assert!(!a.is_null());
        // SAFETY: `a` points to TEST_LEN contiguous i32 elements for the
        // lifetime of this test; freed by kfree below.
        let arr = unsafe { core::slice::from_raw_parts_mut(a, TEST_LEN) };

        let mut r: i32 = 1;
        for i in 0..TEST_LEN {
            r = r.wrapping_mul(725861).wrapping_rem(6599);
            arr[i] = r;
        }

        // SAFETY: base/num/size describe the live array; cmpint matches the
        // upstream comparator contract; no swap callback as upstream.
        unsafe {
            bindings::sort(
                a as *mut core::ffi::c_void,
                TEST_LEN,
                core::mem::size_of::<i32>(),
                Some(cmpint),
                None,
            );
        }

        let mut failures = 0u32;
        for i in 0..TEST_LEN - 1 {
            if arr[i] > arr[i + 1] {
                failures += 1;
            }
        }

        r = 48;
        for i in 0..TEST_LEN - 1 {
            r = r.wrapping_mul(725861).wrapping_rem(6599);
            arr[i] = r;
        }

        // SAFETY: same contract as above; exactly TEST_LEN - 1 elements as
        // upstream, leaving the final element stale.
        unsafe {
            bindings::sort(
                a as *mut core::ffi::c_void,
                TEST_LEN - 1,
                core::mem::size_of::<i32>(),
                Some(cmpint),
                None,
            );
        }

        for i in 0..TEST_LEN - 2 {
            if arr[i] > arr[i + 1] {
                failures += 1;
            }
        }

        // SAFETY: `a` was allocated by __kmalloc_noprof above.
        unsafe { bindings::kfree(a as *const core::ffi::c_void) };
        assert_eq!(failures, 0);
    }
}

struct TestSortRust;

impl kernel::Module for TestSortRust {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(TestSortRust)
    }
}

module! {
    type: TestSortRust,
    name: "test_sort",
    authors: ["Linux kernel community"],
    description: "sort() KUnit test suite",
    license: "GPL",
}

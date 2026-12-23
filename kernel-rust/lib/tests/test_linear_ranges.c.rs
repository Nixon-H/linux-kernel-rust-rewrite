// SPDX-License-Identifier: GPL-2.0
/*
 * KUnit test for the linear_ranges helper, migrated from
 * lib/tests/test_linear_ranges.c.
 *
 * Transcription adaptations (documented):
 * - Per-check KUNIT expectations transcribed as per-test failure counters;
 *   check coverage identical.
 * - ARRAY_SIZE transcribed as slice lengths; RANGE*_NUM_VALS are usize
 *   constants of the same values.
 */

//! KUnit tests for linear_ranges.

use kernel::bindings;
use kernel::prelude::*;

const RANGE1_MIN: u32 = 10;
const RANGE1_MIN_SEL: u32 = 2;
const RANGE1_STEP: u32 = 10;

static RANGE1_SELS: [u32; 5] = [
    RANGE1_MIN_SEL,
    RANGE1_MIN_SEL + 1,
    RANGE1_MIN_SEL + 2,
    RANGE1_MIN_SEL + 3,
    RANGE1_MIN_SEL + 4,
];
static RANGE1_VALS: [u32; 5] = [
    RANGE1_MIN,
    RANGE1_MIN + RANGE1_STEP,
    RANGE1_MIN + RANGE1_STEP * 2,
    RANGE1_MIN + RANGE1_STEP * 3,
    RANGE1_MIN + RANGE1_STEP * 4,
];

const RANGE2_MIN: u32 = 100;
const RANGE2_MIN_SEL: u32 = 7;
const RANGE2_STEP: u32 = 50;

static RANGE2_SELS: [u32; 4] = [
    RANGE2_MIN_SEL,
    RANGE2_MIN_SEL + 1,
    RANGE2_MIN_SEL + 2,
    RANGE2_MIN_SEL + 3,
];
static RANGE2_VALS: [u32; 4] = [
    RANGE2_MIN,
    RANGE2_MIN + RANGE2_STEP,
    RANGE2_MIN + RANGE2_STEP * 2,
    RANGE2_MIN + RANGE2_STEP * 3,
];

const RANGE1_NUM_VALS: usize = 5;
const RANGE2_NUM_VALS: usize = 4;
const RANGE_NUM_VALS: usize = RANGE1_NUM_VALS + RANGE2_NUM_VALS;

const RANGE1_MAX_SEL: u32 = RANGE1_MIN_SEL + RANGE1_NUM_VALS as u32 - 1;
const RANGE2_MAX_SEL: u32 = RANGE2_MIN_SEL + RANGE2_NUM_VALS as u32 - 1;

static TESTR: [bindings::linear_range; 2] = [
    bindings::linear_range {
        min: RANGE1_MIN,
        min_sel: RANGE1_MIN_SEL,
        max_sel: RANGE1_MAX_SEL,
        step: RANGE1_STEP,
    },
    bindings::linear_range {
        min: RANGE2_MIN,
        min_sel: RANGE2_MIN_SEL,
        max_sel: RANGE2_MAX_SEL,
        step: RANGE2_STEP,
    },
];

#[kunit_tests(test_linear_ranges_rust)]
mod tests {
    use super::*;

    #[test]
    fn range_test_get_value() {
        let mut failures = 0u32;
        let mut val: u32 = 0;
        let mut sel: u32 = 0;
        for i in 0..RANGE1_NUM_VALS {
            sel = RANGE1_SELS[i];
            // SAFETY: TESTR outlives the call; val is a valid out-pointer.
            let ret = unsafe {
                bindings::linear_range_get_value_array(TESTR.as_ptr(), 2, sel, &mut val)
            };
            if ret != 0 || val != RANGE1_VALS[i] {
                failures += 1;
            }
        }
        for i in 0..RANGE2_NUM_VALS {
            sel = RANGE2_SELS[i];
            // SAFETY: same.
            let ret = unsafe {
                bindings::linear_range_get_value_array(TESTR.as_ptr(), 2, sel, &mut val)
            };
            if ret != 0 || val != RANGE2_VALS[i] {
                failures += 1;
            }
        }
        // SAFETY: same; selector beyond the last must fail nonzero.
        let ret = unsafe {
            bindings::linear_range_get_value_array(TESTR.as_ptr(), 2, sel + 1, &mut val)
        };
        if ret == 0 {
            failures += 1;
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn range_test_get_selector_high() {
        let mut failures = 0u32;
        let mut sel: u32 = 0;
        let mut found = false;
        for i in 0..RANGE1_NUM_VALS {
            // SAFETY: TESTR outlives the call; out-pointers valid.
            let ret = unsafe {
                bindings::linear_range_get_selector_high(
                    TESTR.as_ptr(),
                    RANGE1_VALS[i],
                    &mut sel,
                    &mut found,
                )
            };
            if ret != 0 || sel != RANGE1_SELS[i] || !found {
                failures += 1;
            }
        }
        let range1_max_val = RANGE1_VALS[RANGE1_NUM_VALS - 1];
        // SAFETY: same.
        let ret = unsafe {
            bindings::linear_range_get_selector_high(
                TESTR.as_ptr(),
                range1_max_val + 1,
                &mut sel,
                &mut found,
            )
        };
        if ret > 0 {
            failures += 1;
        }
        // SAFETY: same.
        let ret = unsafe {
            bindings::linear_range_get_selector_high(
                TESTR.as_ptr(),
                RANGE1_MIN - 1,
                &mut sel,
                &mut found,
            )
        };
        if ret != 0 || found || sel != RANGE1_SELS[0] {
            failures += 1;
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn range_test_get_value_amount() {
        // SAFETY: TESTR outlives the call.
        let ret = unsafe { bindings::linear_range_values_in_range_array(TESTR.as_ptr(), 2) };
        assert_eq!(ret, RANGE_NUM_VALS as u32);
    }

    #[test]
    fn range_test_get_selector_low() {
        let mut failures = 0u32;
        let mut sel: u32 = 0;
        let mut found = false;
        for i in 0..RANGE1_NUM_VALS {
            // SAFETY: TESTR outlives the call; out-pointers valid.
            let ret = unsafe {
                bindings::linear_range_get_selector_low_array(
                    TESTR.as_ptr(),
                    2,
                    RANGE1_VALS[i],
                    &mut sel,
                    &mut found,
                )
            };
            if ret != 0 || sel != RANGE1_SELS[i] || !found {
                failures += 1;
            }
        }
        for i in 0..RANGE2_NUM_VALS {
            // SAFETY: same.
            let ret = unsafe {
                bindings::linear_range_get_selector_low_array(
                    TESTR.as_ptr(),
                    2,
                    RANGE2_VALS[i],
                    &mut sel,
                    &mut found,
                )
            };
            if ret != 0 || sel != RANGE2_SELS[i] || !found {
                failures += 1;
            }
        }
        // SAFETY: same.
        let ret = unsafe {
            bindings::linear_range_get_selector_low_array(
                TESTR.as_ptr(),
                2,
                RANGE2_VALS[RANGE2_NUM_VALS - 1] + 1,
                &mut sel,
                &mut found,
            )
        };
        if ret != 0 || sel != RANGE2_SELS[RANGE2_NUM_VALS - 1] || found {
            failures += 1;
        }
        assert_eq!(failures, 0);
    }
}

struct TestLinearRangesRust;

impl kernel::Module for TestLinearRangesRust {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(TestLinearRangesRust)
    }
}

module! {
    type: TestLinearRangesRust,
    name: "test_linear_ranges",
    authors: ["Linux kernel community"],
    description: "KUnit test for the linear_ranges helper",
    license: "GPL",
}

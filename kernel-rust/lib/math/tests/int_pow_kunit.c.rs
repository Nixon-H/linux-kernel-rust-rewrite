// SPDX-License-Identifier: GPL-2.0-only

//! math.int_pow KUnit test suite

use kernel::prelude::*;

module! {
    type: IntPowKunit,
    name: "int_pow_kunit_rust",
    description: "math.int_pow KUnit test suite",
    license: "GPL",
}

struct IntPowKunit;

impl kernel::Module for IntPowKunit {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(IntPowKunit)
    }
}

#[kunit_tests(math_int_pow)]
mod tests {
    use kernel::ffi::c_uint;

    unsafe extern "C" {
        fn int_pow(base: u64, exp: c_uint) -> u64;
    }

    struct TestCaseParams {
        base: u64,
        exponent: c_uint,
        expected_result: u64,
        name: &'static str,
    }

    static PARAMS: [TestCaseParams; 9] = [
        TestCaseParams {
            base: 64,
            exponent: 0,
            expected_result: 1,
            name: "Power of zero",
        },
        TestCaseParams {
            base: 64,
            exponent: 1,
            expected_result: 64,
            name: "Power of one",
        },
        TestCaseParams {
            base: 0,
            exponent: 5,
            expected_result: 0,
            name: "Base zero",
        },
        TestCaseParams {
            base: 1,
            exponent: 64,
            expected_result: 1,
            name: "Base one",
        },
        TestCaseParams {
            base: 2,
            exponent: 2,
            expected_result: 4,
            name: "Two squared",
        },
        TestCaseParams {
            base: 2,
            exponent: 3,
            expected_result: 8,
            name: "Two cubed",
        },
        TestCaseParams {
            base: 5,
            exponent: 5,
            expected_result: 3125,
            name: "Five raised to the fifth power",
        },
        TestCaseParams {
            base: u64::MAX,
            exponent: 1,
            expected_result: u64::MAX,
            name: "Max base",
        },
        TestCaseParams {
            base: 2,
            exponent: 63,
            expected_result: 9_223_372_036_854_775_808u64,
            name: "Large result",
        },
    ];

    #[test]
    fn int_pow_test() {
        let mut i: usize = 0;
        while i < PARAMS.len() {
            let tc = &PARAMS[i];
            // SAFETY: `int_pow` is the existing kernel C function declared in
            // `linux/math.h` with signature `u64 int_pow(u64 base, unsigned int exp)`.
            // It takes only scalar values by value and performs no memory access through
            // pointers supplied by this test.
            let actual = unsafe { int_pow(tc.base, tc.exponent) };
            let _ = tc.name;
            assert_eq!(tc.expected_result, actual);
            i += 1;
        }
    }
}

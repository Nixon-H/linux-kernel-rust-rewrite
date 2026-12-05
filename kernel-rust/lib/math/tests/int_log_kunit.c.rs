// SPDX-License-Identifier: GPL-2.0-only
//! KUnit tests for math int_log functions.

use kernel::prelude::*;

unsafe extern "C" {
    fn intlog2(value: u32) -> core::ffi::c_uint;
    fn intlog10(value: u32) -> core::ffi::c_uint;
}

struct TestCase {
    value: u32,
    expected_result: core::ffi::c_uint,
}

const INTLOG2_PARAMS: [TestCase; 9] = [
    TestCase {
        value: 0,
        expected_result: 0,
    },
    TestCase {
        value: 1,
        expected_result: 0,
    },
    TestCase {
        value: 2,
        expected_result: 16_777_216,
    },
    TestCase {
        value: 3,
        expected_result: 26_591_232,
    },
    TestCase {
        value: 4,
        expected_result: 33_554_432,
    },
    TestCase {
        value: 8,
        expected_result: 50_331_648,
    },
    TestCase {
        value: 16,
        expected_result: 67_108_864,
    },
    TestCase {
        value: 32,
        expected_result: 83_886_080,
    },
    TestCase {
        value: u32::MAX,
        expected_result: 536_870_911,
    },
];

const INTLOG10_PARAMS: [TestCase; 8] = [
    TestCase {
        value: 0,
        expected_result: 0,
    },
    TestCase {
        value: 1,
        expected_result: 0,
    },
    TestCase {
        value: 6,
        expected_result: 13_055_203,
    },
    TestCase {
        value: 10,
        expected_result: 16_777_225,
    },
    TestCase {
        value: 100,
        expected_result: 33_554_450,
    },
    TestCase {
        value: 1000,
        expected_result: 50_331_675,
    },
    TestCase {
        value: 10000,
        expected_result: 67_108_862,
    },
    TestCase {
        value: u32::MAX,
        expected_result: 161_614_247,
    },
];

#[kunit_tests(math_int_log)]
mod tests {
    use super::*;

    #[test]
    fn intlog2_test() {
        for tc in INTLOG2_PARAMS.iter() {
            let got = unsafe { intlog2(tc.value) };
            assert_eq!(got, tc.expected_result);
        }
    }

    #[test]
    fn intlog10_test() {
        for tc in INTLOG10_PARAMS.iter() {
            let got = unsafe { intlog10(tc.value) };
            assert_eq!(got, tc.expected_result);
        }
    }
}

struct IntLogKunitTestModule;

impl kernel::Module for IntLogKunitTestModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(IntLogKunitTestModule)
    }
}

module! {
    type: IntLogKunitTestModule,
    name: "int_log_kunit_rust",
    description: "math.int_log KUnit test suite",
    license: "GPL",
}

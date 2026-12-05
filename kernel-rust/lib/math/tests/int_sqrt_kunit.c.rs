// SPDX-License-Identifier: GPL-2.0-only

//! KUnit test suite for `int_sqrt`.

use kernel::prelude::*;

struct IntSqrtKunit;

impl kernel::Module for IntSqrtKunit {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(IntSqrtKunit)
    }
}

module! {
    type: IntSqrtKunit,
    name: "int_sqrt_kunit_rust",
    description: "math.int_sqrt KUnit test suite",
    license: "GPL",
}

unsafe extern "C" {
    fn int_sqrt(x: core::ffi::c_ulong) -> core::ffi::c_ulong;
}

#[kunit_tests(math_int_sqrt)]
mod tests {
    use super::*;

    struct TestCase {
        x: core::ffi::c_ulong,
        expected_result: core::ffi::c_ulong,
        name: &'static str,
    }

    static PARAMS: [TestCase; 21] = [
        TestCase {
            x: 0,
            expected_result: 0,
            name: "edge case: square root of 0",
        },
        TestCase {
            x: 1,
            expected_result: 1,
            name: "perfect square: square root of 1",
        },
        TestCase {
            x: 2,
            expected_result: 1,
            name: "non-perfect square: square root of 2",
        },
        TestCase {
            x: 3,
            expected_result: 1,
            name: "non-perfect square: square root of 3",
        },
        TestCase {
            x: 4,
            expected_result: 2,
            name: "perfect square: square root of 4",
        },
        TestCase {
            x: 5,
            expected_result: 2,
            name: "non-perfect square: square root of 5",
        },
        TestCase {
            x: 6,
            expected_result: 2,
            name: "non-perfect square: square root of 6",
        },
        TestCase {
            x: 7,
            expected_result: 2,
            name: "non-perfect square: square root of 7",
        },
        TestCase {
            x: 8,
            expected_result: 2,
            name: "non-perfect square: square root of 8",
        },
        TestCase {
            x: 9,
            expected_result: 3,
            name: "perfect square: square root of 9",
        },
        TestCase {
            x: 15,
            expected_result: 3,
            name: "non-perfect square: square root of 15 (N-1 from 16)",
        },
        TestCase {
            x: 16,
            expected_result: 4,
            name: "perfect square: square root of 16",
        },
        TestCase {
            x: 17,
            expected_result: 4,
            name: "non-perfect square: square root of 17 (N+1 from 16)",
        },
        TestCase {
            x: 80,
            expected_result: 8,
            name: "non-perfect square: square root of 80 (N-1 from 81)",
        },
        TestCase {
            x: 81,
            expected_result: 9,
            name: "perfect square: square root of 81",
        },
        TestCase {
            x: 82,
            expected_result: 9,
            name: "non-perfect square: square root of 82 (N+1 from 81)",
        },
        TestCase {
            x: 255,
            expected_result: 15,
            name: "non-perfect square: square root of 255 (N-1 from 256)",
        },
        TestCase {
            x: 256,
            expected_result: 16,
            name: "perfect square: square root of 256",
        },
        TestCase {
            x: 257,
            expected_result: 16,
            name: "non-perfect square: square root of 257 (N+1 from 256)",
        },
        TestCase {
            x: 2_147_483_648,
            expected_result: 46_340,
            name: "large input: square root of 2147483648",
        },
        TestCase {
            x: 4_294_967_295,
            expected_result: 65_535,
            name: "edge case: ULONG_MAX for 32-bit",
        },
    ];

    #[test]
    fn int_sqrt_test() {
        for tc in PARAMS.iter() {
            // SAFETY: `int_sqrt` is the existing exported kernel symbol under test.
            // It takes one `unsigned long` (`core::ffi::c_ulong`) by value and returns
            // one `unsigned long` (`core::ffi::c_ulong`) by value, matching the C ABI.
            // The call has no pointer, aliasing, or lifetime requirements.
            let result = unsafe { int_sqrt(tc.x) };
            // Keep the upstream case name in the table for 1:1 fidelity; the KUnit
            // `assert_eq!` override does not accept a format message.
            let _ = tc.name;
            assert_eq!(tc.expected_result, result);
        }
    }
}

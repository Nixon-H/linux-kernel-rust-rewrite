// SPDX-License-Identifier: GPL-2.0-only

//! math.gcd KUnit test suite
//!
//! Pure-Rust migration of `lib/math/tests/gcd_kunit.c`.

use kernel::ffi::c_ulong;
use kernel::prelude::*;

module! {
    type: GcdKunit,
    name: "gcd_kunit_rust",
    authors: ["Yu-Chun Lin <eleanor15x@gmail.com>"],
    description: "math.gcd KUnit test suite",
    license: "GPL",
}

struct GcdKunit;

impl kernel::Module for GcdKunit {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(GcdKunit)
    }
}

#[kunit_tests(math_gcd)]
mod tests {
    use super::c_ulong;

    unsafe extern "C" {
        fn gcd(a: c_ulong, b: c_ulong) -> c_ulong;
    }

    struct TestCase {
        val1: c_ulong,
        val2: c_ulong,
        expected_result: c_ulong,
        name: &'static str,
    }

    static PARAMS: [TestCase; 11] = [
        TestCase {
            val1: 48,
            val2: 18,
            expected_result: 6,
            name: "GCD of 48 and 18",
        },
        TestCase {
            val1: 18,
            val2: 48,
            expected_result: 6,
            name: "GCD of 18 and 48",
        },
        TestCase {
            val1: 56,
            val2: 98,
            expected_result: 14,
            name: "GCD of 56 and 98",
        },
        TestCase {
            val1: 17,
            val2: 13,
            expected_result: 1,
            name: "Coprime numbers",
        },
        TestCase {
            val1: 101,
            val2: 103,
            expected_result: 1,
            name: "Coprime numbers",
        },
        TestCase {
            val1: 270,
            val2: 192,
            expected_result: 6,
            name: "GCD of 270 and 192",
        },
        TestCase {
            val1: 0,
            val2: 5,
            expected_result: 5,
            name: "GCD with zero",
        },
        TestCase {
            val1: 7,
            val2: 0,
            expected_result: 7,
            name: "GCD with zero reversed",
        },
        TestCase {
            val1: 36,
            val2: 36,
            expected_result: 36,
            name: "GCD of identical numbers",
        },
        TestCase {
            val1: c_ulong::MAX,
            val2: 1,
            expected_result: 1,
            name: "GCD of max ulong and 1",
        },
        TestCase {
            val1: c_ulong::MAX,
            val2: c_ulong::MAX,
            expected_result: c_ulong::MAX,
            name: "GCD of max ulong values",
        },
    ];

    #[test]
    fn gcd_test() {
        for tc in &PARAMS {
            // SAFETY: `gcd` is the existing exported kernel symbol under test.
            // Its C declaration is `unsigned long gcd(unsigned long a, unsigned long b)`
            // (from `linux/gcd.h`), which matches this `extern "C"` ABI signature:
            // `c_ulong` is the Rust C ABI type for C `unsigned long` on all supported
            // architectures. The call passes only plain integer values by value and has
            // no pointer, aliasing, lifetime, or concurrency requirements.
            let result = unsafe { gcd(tc.val1, tc.val2) };
            // Keep the upstream case name in the table for 1:1 fidelity; the KUnit
            // `assert_eq!` override does not accept a format message.
            let _ = tc.name;
            assert_eq!(tc.expected_result, result);
        }
    }
}

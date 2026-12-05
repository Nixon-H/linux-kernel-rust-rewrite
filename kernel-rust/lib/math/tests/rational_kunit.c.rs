// SPDX-License-Identifier: GPL-2.0

//! Rational fractions unit test.

use kernel::prelude::*;

module! {
    type: RationalKunitTest,
    name: "rational_kunit",
    description: "Rational fractions unit test",
    license: "GPL v2",
}

struct RationalKunitTest;

impl kernel::Module for RationalKunitTest {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(RationalKunitTest)
    }
}

#[kunit_tests(rational_kunit_rust)]
mod tests {
    use kernel::ffi::c_ulong;

    struct RationalTestParam {
        num: c_ulong,
        den: c_ulong,
        max_num: c_ulong,
        max_den: c_ulong,
        exp_num: c_ulong,
        exp_den: c_ulong,
        name: &'static str,
    }

    unsafe extern "C" {
        fn rational_best_approximation(
            given_numerator: c_ulong,
            given_denominator: c_ulong,
            max_numerator: c_ulong,
            max_denominator: c_ulong,
            best_numerator: *mut c_ulong,
            best_denominator: *mut c_ulong,
        );
    }

    static TEST_PARAMETERS: [RationalTestParam; 8] = [
        RationalTestParam {
            num: 1230,
            den: 10,
            max_num: 100,
            max_den: 20,
            exp_num: 100,
            exp_den: 1,
            name: "Exceeds bounds, semi-convergent term > 1/2 last term",
        },
        RationalTestParam {
            num: 34567,
            den: 100,
            max_num: 120,
            max_den: 20,
            exp_num: 120,
            exp_den: 1,
            name: "Exceeds bounds, semi-convergent term < 1/2 last term",
        },
        RationalTestParam {
            num: 1,
            den: 30,
            max_num: 100,
            max_den: 10,
            exp_num: 0,
            exp_den: 1,
            name: "Closest to zero",
        },
        RationalTestParam {
            num: 1,
            den: 19,
            max_num: 100,
            max_den: 10,
            exp_num: 1,
            exp_den: 10,
            name: "Closest to smallest non-zero",
        },
        RationalTestParam {
            num: 27,
            den: 32,
            max_num: 16,
            max_den: 16,
            exp_num: 11,
            exp_den: 13,
            name: "Use convergent",
        },
        RationalTestParam {
            num: 1155,
            den: 7735,
            max_num: 255,
            max_den: 255,
            exp_num: 33,
            exp_den: 221,
            name: "Exact answer",
        },
        RationalTestParam {
            num: 87,
            den: 32,
            max_num: 70,
            max_den: 32,
            exp_num: 68,
            exp_den: 25,
            name: "Semiconvergent, numerator limit",
        },
        RationalTestParam {
            num: 14533,
            den: 4626,
            max_num: 15000,
            max_den: 2400,
            exp_num: 7433,
            exp_den: 2366,
            name: "Semiconvergent, denominator limit",
        },
    ];

    #[test]
    fn rational_test() {
        for param in &TEST_PARAMETERS {
            let _ = param.name;
            let mut n: c_ulong = 0;
            let mut d: c_ulong = 0;

            // SAFETY: `rational_best_approximation` is the existing exported kernel C
            // function with this exact ABI signature. `n` and `d` are valid, aligned,
            // writable stack locations for `c_ulong` values for the duration of the call.
            unsafe {
                rational_best_approximation(
                    param.num,
                    param.den,
                    param.max_num,
                    param.max_den,
                    &mut n as *mut c_ulong,
                    &mut d as *mut c_ulong,
                );
            }

            assert_eq!(n, param.exp_num);
            assert_eq!(d, param.exp_den);
        }
    }
}

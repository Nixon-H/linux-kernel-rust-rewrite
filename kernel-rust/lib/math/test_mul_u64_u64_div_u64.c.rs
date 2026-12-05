// SPDX-License-Identifier: GPL-2.0
//! Copyright (C) 2024 BayLibre SAS
//!
//! KUnit test for `mul_u64_u64_div_u64()` / `mul_u64_add_u64_div_u64()`.
//!
//! Ported from `lib/math/test_mul_u64_u64_div_u64.c`.

use kernel::prelude::*;

module! {
    type: TestMulU64U64DivU64,
    name: "test_mul_u64_u64_div_u64",
    authors: ["Nicolas Pitre"],
    description: "mul_u64_u64_div_u64() test module",
    license: "GPL",
}

struct TestMulU64U64DivU64;

impl kernel::Module for TestMulU64U64DivU64 {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

#[kunit_tests(test_mul_u64_u64_div_u64_rust)]
mod tests {
    #[derive(Copy, Clone)]
    struct TestParams {
        a: u64,
        b: u64,
        d: u64,
        result: u64,
        // C source uses `uint round_up;` (unsigned int). Values are only 0/1.
        round_up: u32,
    }

    // This contains many edge values followed by a couple random values.
    // The original C source also includes a shell script comment that verifies
    // this table against `bc`; the values are preserved exactly here.
    static TEST_VALUES: [TestParams; 28] = [
        TestParams {
            a: 0x0000_0000_0000_000b,
            b: 0x0000_0000_0000_0007,
            d: 0x0000_0000_0000_0003,
            result: 0x0000_0000_0000_0019,
            round_up: 1,
        },
        TestParams {
            a: 0x0000_0000_ffff_0000,
            b: 0x0000_0000_ffff_0000,
            d: 0x0000_0000_0000_000f,
            result: 0x1110_eeef_0000_0000,
            round_up: 0,
        },
        TestParams {
            a: 0x0000_0000_ffff_ffff,
            b: 0x0000_0000_ffff_ffff,
            d: 0x0000_0000_0000_0001,
            result: 0xffff_fffe_0000_0001,
            round_up: 0,
        },
        TestParams {
            a: 0x0000_0000_ffff_ffff,
            b: 0x0000_0000_ffff_ffff,
            d: 0x0000_0000_0000_0002,
            result: 0x7fff_ffff_0000_0000,
            round_up: 1,
        },
        TestParams {
            a: 0x0000_0001_ffff_ffff,
            b: 0x0000_0000_ffff_ffff,
            d: 0x0000_0000_0000_0002,
            result: 0xffff_fffe_8000_0000,
            round_up: 1,
        },
        TestParams {
            a: 0x0000_0001_ffff_ffff,
            b: 0x0000_0000_ffff_ffff,
            d: 0x0000_0000_0000_0003,
            result: 0xaaaa_aaa9_aaaa_aaab,
            round_up: 0,
        },
        TestParams {
            a: 0x0000_0001_ffff_ffff,
            b: 0x0000_0001_ffff_ffff,
            d: 0x0000_0000_0000_0004,
            result: 0xffff_ffff_0000_0000,
            round_up: 1,
        },
        TestParams {
            a: 0xffff_0000_0000_0000,
            b: 0xffff_0000_0000_0000,
            d: 0xffff_0000_0000_0001,
            result: 0xfffe_ffff_ffff_ffff,
            round_up: 1,
        },
        TestParams {
            a: 0x3333_3333_3333_3333,
            b: 0x3333_3333_3333_3333,
            d: 0x5555_5555_5555_5555,
            result: 0x1eb8_51eb_851e_b851,
            round_up: 1,
        },
        TestParams {
            a: 0x7fff_ffff_ffff_ffff,
            b: 0x0000_0000_0000_0002,
            d: 0x0000_0000_0000_0003,
            result: 0x5555_5555_5555_5554,
            round_up: 1,
        },
        TestParams {
            a: 0xffff_ffff_ffff_ffff,
            b: 0x0000_0000_0000_0002,
            d: 0x8000_0000_0000_0000,
            result: 0x0000_0000_0000_0003,
            round_up: 1,
        },
        TestParams {
            a: 0xffff_ffff_ffff_ffff,
            b: 0x0000_0000_0000_0002,
            d: 0xc000_0000_0000_0000,
            result: 0x0000_0000_0000_0002,
            round_up: 1,
        },
        TestParams {
            a: 0xffff_ffff_ffff_ffff,
            b: 0x4000_0000_0000_0004,
            d: 0x8000_0000_0000_0000,
            result: 0x8000_0000_0000_0007,
            round_up: 1,
        },
        TestParams {
            a: 0xffff_ffff_ffff_ffff,
            b: 0x4000_0000_0000_0001,
            d: 0x8000_0000_0000_0000,
            result: 0x8000_0000_0000_0001,
            round_up: 1,
        },
        TestParams {
            a: 0xffff_ffff_ffff_ffff,
            b: 0x8000_0000_0000_0001,
            d: 0xffff_ffff_ffff_ffff,
            result: 0x8000_0000_0000_0001,
            round_up: 0,
        },
        TestParams {
            a: 0xffff_ffff_ffff_fffe,
            b: 0x8000_0000_0000_0001,
            d: 0xffff_ffff_ffff_ffff,
            result: 0x8000_0000_0000_0000,
            round_up: 1,
        },
        TestParams {
            a: 0xffff_ffff_ffff_ffff,
            b: 0x8000_0000_0000_0001,
            d: 0xffff_ffff_ffff_fffe,
            result: 0x8000_0000_0000_0001,
            round_up: 1,
        },
        TestParams {
            a: 0xffff_ffff_ffff_ffff,
            b: 0x8000_0000_0000_0001,
            d: 0xffff_ffff_ffff_fffd,
            result: 0x8000_0000_0000_0002,
            round_up: 1,
        },
        TestParams {
            a: 0x7fff_ffff_ffff_ffff,
            b: 0xffff_ffff_ffff_ffff,
            d: 0xc000_0000_0000_0000,
            result: 0xaaaa_aaaa_aaaa_aaa8,
            round_up: 1,
        },
        TestParams {
            a: 0xffff_ffff_ffff_ffff,
            b: 0x7fff_ffff_ffff_ffff,
            d: 0xa000_0000_0000_0000,
            result: 0xcccc_cccc_cccc_ccca,
            round_up: 1,
        },
        TestParams {
            a: 0xffff_ffff_ffff_ffff,
            b: 0x7fff_ffff_ffff_ffff,
            d: 0x9000_0000_0000_0000,
            result: 0xe38e_38e3_8e38_e38b,
            round_up: 1,
        },
        TestParams {
            a: 0x7fff_ffff_ffff_ffff,
            b: 0x7fff_ffff_ffff_ffff,
            d: 0x5000_0000_0000_0000,
            result: 0xcccc_cccc_cccc_ccc9,
            round_up: 1,
        },
        TestParams {
            a: 0xffff_ffff_ffff_ffff,
            b: 0xffff_ffff_ffff_fffe,
            d: 0xffff_ffff_ffff_ffff,
            result: 0xffff_ffff_ffff_fffe,
            round_up: 0,
        },
        TestParams {
            a: 0xe610_2d25_6d7e_a3ae,
            b: 0x70a7_7d0b_e4c3_1201,
            d: 0xd63e_c35a_b322_0357,
            result: 0x78f8_bf8c_c86c_6e18,
            round_up: 1,
        },
        TestParams {
            a: 0xf53b_ae05_cb86_c6e1,
            b: 0x3847_b32d_2f8d_32e0,
            d: 0xcfd4_f55a_647f_403c,
            result: 0x4268_7f79_d899_8d35,
            round_up: 1,
        },
        TestParams {
            a: 0x9951_c549_8f94_1092,
            b: 0x1f8c_8bfd_f287_a251,
            d: 0xa3c8_dc5f_81ea_3fe2,
            result: 0x1d88_7cb2_5900_091f,
            round_up: 1,
        },
        TestParams {
            a: 0x374f_ee9d_aa1b_b2bb,
            b: 0x0d0b_fbff_7b8a_e3ef,
            d: 0xc169_337b_d42d_5179,
            result: 0x03bb_2dba_ffcb_b961,
            round_up: 1,
        },
        TestParams {
            a: 0xeac0_d03a_c10e_eaf0,
            b: 0x89be_05df_a162_ed9b,
            d: 0x92bb_1679_a41f_0e4b,
            result: 0xdc5f_5cc9_e270_d216,
            round_up: 1,
        },
    ];

    extern "C" {
        fn mul_u64_add_u64_div_u64(a: u64, mul: u64, add: u64, div: u64) -> u64;
    }

    fn call_mul_u64_add_u64_div_u64(a: u64, mul: u64, add: u64, div: u64) -> u64 {
        // SAFETY: `mul_u64_add_u64_div_u64` is the existing exported kernel C
        // symbol with ABI `(u64, u64, u64, u64) -> u64`. All test vectors use
        // non-zero divisors, matching the function's precondition; no pointers
        // are passed and no Rust references are derived.
        unsafe { mul_u64_add_u64_div_u64(a, mul, add, div) }
    }

    #[test]
    fn floor_division() {
        // Corresponds to C case 0:
        //   result = mul_u64_u64_div_u64(a, b, d);
        // and C case 1:
        //   result = test_mul_u64_add_u64_div_u64(a, b, 0, d);
        // Both are semantically `mul_u64_add_u64_div_u64(a, b, 0, d)`.
        let mut i: usize = 0;
        while i < TEST_VALUES.len() {
            let t = &TEST_VALUES[i];
            let result = call_mul_u64_add_u64_div_u64(t.a, t.b, 0, t.d);
            assert_eq!(result, t.result);
            i += 1;
        }
    }

    #[test]
    fn roundup_division() {
        // Corresponds to C case 0:
        //   result_up = mul_u64_u64_div_u64_roundup(a, b, d);
        // and C case 1:
        //   result_up = test_mul_u64_add_u64_div_u64(a, b, d - 1, d);
        // Both are semantically `mul_u64_add_u64_div_u64(a, b, d - 1, d)`.
        let mut i: usize = 0;
        while i < TEST_VALUES.len() {
            let t = &TEST_VALUES[i];
            let result_up = call_mul_u64_add_u64_div_u64(t.a, t.b, t.d - 1, t.d);
            let expected = t.result + (t.round_up as u64);
            assert_eq!(result_up, expected);
            i += 1;
        }
    }
}

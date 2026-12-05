// SPDX-License-Identifier: GPL-2.0
//! 64bit/32bit division and modulo test module.
//!
//! Copyright (C) 2021  Maciej W. Rozycki

use kernel::prelude::*;

module! {
    type: TestDiv64,
    name: "test_div64",
    authors: ["Maciej W. Rozycki <macro@orcam.me.uk>"],
    description: "64bit/32bit division and modulo test module",
    license: "GPL",
}

struct TestDiv64;

impl kernel::Module for TestDiv64 {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(TestDiv64)
    }
}

#[derive(Copy, Clone)]
struct Div64Result {
    quotient: u64,
    remainder: u32,
}

const TEST_DIV64_DIVIDENDS: [u64; 12] = [
    0x0000_0000_ab27_5080,
    0x0000_000f_e73c_1959,
    0x0000_00e5_4c0a_74b1,
    0x0000_0d43_98ff_1ef9,
    0x0000_a18c_2ee1_c097,
    0x0007_9fb8_0b07_2e4a,
    0x0072_db27_380d_d689,
    0x0842_f488_162e_2284,
    0xf667_4541_1d8a_b063,
    0xffff_ffff_ffff_fffb,
    0xffff_ffff_ffff_fffc,
    0xffff_ffff_ffff_ffff,
];
const SIZE_DIV64_DIVIDENDS: usize = TEST_DIV64_DIVIDENDS.len();

const TEST_DIV64_DIVISOR_0: u32 = 0x0000_0009;
const TEST_DIV64_DIVISOR_1: u32 = 0x0000_007c;
const TEST_DIV64_DIVISOR_2: u32 = 0x0000_0204;
const TEST_DIV64_DIVISOR_3: u32 = 0x0000_cb5b;
const TEST_DIV64_DIVISOR_4: u32 = 0x0001_0000;
const TEST_DIV64_DIVISOR_5: u32 = 0x0008_a880;
const TEST_DIV64_DIVISOR_6: u32 = 0x003f_d3ae;
const TEST_DIV64_DIVISOR_7: u32 = 0x0b65_8fac;
const TEST_DIV64_DIVISOR_8: u32 = 0x8000_0001;
const TEST_DIV64_DIVISOR_9: u32 = 0xdc08_b349;
const TEST_DIV64_DIVISOR_A: u32 = 0xffff_fffe;
const TEST_DIV64_DIVISOR_B: u32 = 0xffff_ffff;

const TEST_DIV64_DIVISORS: [u32; 12] = [
    TEST_DIV64_DIVISOR_0,
    TEST_DIV64_DIVISOR_1,
    TEST_DIV64_DIVISOR_2,
    TEST_DIV64_DIVISOR_3,
    TEST_DIV64_DIVISOR_4,
    TEST_DIV64_DIVISOR_5,
    TEST_DIV64_DIVISOR_6,
    TEST_DIV64_DIVISOR_7,
    TEST_DIV64_DIVISOR_8,
    TEST_DIV64_DIVISOR_9,
    TEST_DIV64_DIVISOR_A,
    TEST_DIV64_DIVISOR_B,
];
const SIZE_DIV64_DIVISORS: usize = TEST_DIV64_DIVISORS.len();

const TEST_DIV64_RESULTS: [[Div64Result; SIZE_DIV64_DIVISORS]; SIZE_DIV64_DIVIDENDS] = [
    [
        Div64Result { quotient: 0x0000_0000_1304_5e47, remainder: 0x0000_0001 },
        Div64Result { quotient: 0x0000_0000_0161_596c, remainder: 0x0000_0030 },
        Div64Result { quotient: 0x0000_0000_0054_e9d4, remainder: 0x0000_0130 },
        Div64Result { quotient: 0x0000_0000_0000_d776, remainder: 0x0000_278e },
        Div64Result { quotient: 0x0000_0000_0000_ab27, remainder: 0x0000_5080 },
        Div64Result { quotient: 0x0000_0000_0000_13c4, remainder: 0x0004_ce80 },
        Div64Result { quotient: 0x0000_0000_0000_02ae, remainder: 0x001e_143c },
        Div64Result { quotient: 0x0000_0000_0000_000f, remainder: 0x0033_e56c },
        Div64Result { quotient: 0x0000_0000_0000_0001, remainder: 0x2b27_507f },
        Div64Result { quotient: 0x0000_0000_0000_0000, remainder: 0xab27_5080 },
        Div64Result { quotient: 0x0000_0000_0000_0000, remainder: 0xab27_5080 },
        Div64Result { quotient: 0x0000_0000_0000_0000, remainder: 0xab27_5080 },
    ],
    [
        Div64Result { quotient: 0x0000_0001_c45c_02d1, remainder: 0x0000_0000 },
        Div64Result { quotient: 0x0000_0000_20d5_213c, remainder: 0x0000_0049 },
        Div64Result { quotient: 0x0000_0000_07e3_d65f, remainder: 0x0000_01dd },
        Div64Result { quotient: 0x0000_0000_0014_0531, remainder: 0x0000_65ee },
        Div64Result { quotient: 0x0000_0000_000f_e73c, remainder: 0x0000_1959 },
        Div64Result { quotient: 0x0000_0000_0001_d637, remainder: 0x0004_e5d9 },
        Div64Result { quotient: 0x0000_0000_0000_3fc9, remainder: 0x0007_13bb },
        Div64Result { quotient: 0x0000_0000_0000_0165, remainder: 0x029a_be7d },
        Div64Result { quotient: 0x0000_0000_0000_001f, remainder: 0x673c_193a },
        Div64Result { quotient: 0x0000_0000_0000_0012, remainder: 0x6e9f_7e37 },
        Div64Result { quotient: 0x0000_0000_0000_000f, remainder: 0xe73c_1977 },
        Div64Result { quotient: 0x0000_0000_0000_000f, remainder: 0xe73c_1968 },
    ],
    [
        Div64Result { quotient: 0x0000_0019_7a3a_0cf7, remainder: 0x0000_0002 },
        Div64Result { quotient: 0x0000_0001_d963_2e5c, remainder: 0x0000_0021 },
        Div64Result { quotient: 0x0000_0000_71c2_8039, remainder: 0x0000_01cd },
        Div64Result { quotient: 0x0000_0000_0120_a844, remainder: 0x0000_b885 },
        Div64Result { quotient: 0x0000_0000_00e5_4c0a, remainder: 0x0000_74b1 },
        Div64Result { quotient: 0x0000_0000_001a_7bb3, remainder: 0x0007_2331 },
        Div64Result { quotient: 0x0000_0000_0003_97ad, remainder: 0x0002_c61b },
        Div64Result { quotient: 0x0000_0000_0000_141e, remainder: 0x06ea_2e89 },
        Div64Result { quotient: 0x0000_0000_0000_01ca, remainder: 0x4c0a_72e7 },
        Div64Result { quotient: 0x0000_0000_0000_010a, remainder: 0xab00_2ad7 },
        Div64Result { quotient: 0x0000_0000_0000_00e5, remainder: 0x4c0a_767b },
        Div64Result { quotient: 0x0000_0000_0000_00e5, remainder: 0x4c0a_7596 },
    ],
    [
        Div64Result { quotient: 0x0000_0179_49e3_7538, remainder: 0x0000_0001 },
        Div64Result { quotient: 0x0000_001b_6244_1f37, remainder: 0x0000_0055 },
        Div64Result { quotient: 0x0000_0006_94a3_391d, remainder: 0x0000_0085 },
        Div64Result { quotient: 0x0000_0000_10b2_a5d2, remainder: 0x0000_a753 },
        Div64Result { quotient: 0x0000_0000_0d43_98ff, remainder: 0x0000_1ef9 },
        Div64Result { quotient: 0x0000_0000_0188_2ec6, remainder: 0x0005_cbf9 },
        Div64Result { quotient: 0x0000_0000_0035_333b, remainder: 0x0017_abdf },
        Div64Result { quotient: 0x0000_0000_0001_29f1, remainder: 0x0ab4_520d },
        Div64Result { quotient: 0x0000_0000_0000_1a87, remainder: 0x18ff_0472 },
        Div64Result { quotient: 0x0000_0000_0000_0f6e, remainder: 0x8ac0_ce9b },
        Div64Result { quotient: 0x0000_0000_0000_0d43, remainder: 0x98ff_397f },
        Div64Result { quotient: 0x0000_0000_0000_0d43, remainder: 0x98ff_2c3c },
    ],
    [
        Div64Result { quotient: 0x0000_11f3_21a7_4e49, remainder: 0x0000_0006 },
        Div64Result { quotient: 0x0000_014d_8481_d211, remainder: 0x0000_005b },
        Div64Result { quotient: 0x0000_0050_25cb_d92d, remainder: 0x0000_01e3 },
        Div64Result { quotient: 0x0000_0000_cb5e_71e3, remainder: 0x0000_43e6 },
        Div64Result { quotient: 0x0000_0000_a18c_2ee1, remainder: 0x0000_c097 },
        Div64Result { quotient: 0x0000_0000_12a8_8828, remainder: 0x0003_6c97 },
        Div64Result { quotient: 0x0000_0000_0287_f16f, remainder: 0x002c_2a25 },
        Div64Result { quotient: 0x0000_0000_000e_2cc7, remainder: 0x02d5_81e3 },
        Div64Result { quotient: 0x0000_0000_0001_4318, remainder: 0x2ee0_7d7f },
        Div64Result { quotient: 0x0000_0000_0000_bbf4, remainder: 0x1ba0_8c03 },
        Div64Result { quotient: 0x0000_0000_0000_a18c, remainder: 0x2ee3_03af },
        Div64Result { quotient: 0x0000_0000_0000_a18c, remainder: 0x2ee2_6223 },
    ],
    [
        Div64Result { quotient: 0x0000_d8db_8f72_935d, remainder: 0x0000_0005 },
        Div64Result { quotient: 0x0000_0fbd_5aed_7a2e, remainder: 0x0000_0002 },
        Div64Result { quotient: 0x0000_03c8_4b6e_a64a, remainder: 0x0000_0122 },
        Div64Result { quotient: 0x0000_0009_98fa_8829, remainder: 0x0000_44b7 },
        Div64Result { quotient: 0x0000_0007_9fb8_0b07, remainder: 0x0000_2e4a },
        Div64Result { quotient: 0x0000_0000_e16b_20fa, remainder: 0x0002_a14a },
        Div64Result { quotient: 0x0000_0000_1e94_0d22, remainder: 0x0035_3b2e },
        Div64Result { quotient: 0x0000_0000_00ab_40ac, remainder: 0x06fb_a6ba },
        Div64Result { quotient: 0x0000_0000_000f_3f70, remainder: 0x0af7_eeda },
        Div64Result { quotient: 0x0000_0000_0008_debd, remainder: 0x72d9_8365 },
        Div64Result { quotient: 0x0000_0000_0007_9fb8, remainder: 0x0b16_6dba },
        Div64Result { quotient: 0x0000_0000_0007_9fb8, remainder: 0x0b0e_ce02 },
    ],
    [
        Div64Result { quotient: 0x000c_c304_5b8f_c281, remainder: 0x0000_0000 },
        Div64Result { quotient: 0x0000_ed1f_48b5_c9fc, remainder: 0x0000_0079 },
        Div64Result { quotient: 0x0000_38fb_9c63_406a, remainder: 0x0000_00e1 },
        Div64Result { quotient: 0x0000_0090_9705_b825, remainder: 0x0000_0a62 },
        Div64Result { quotient: 0x0000_0072_db27_380d, remainder: 0x0000_d689 },
        Div64Result { quotient: 0x0000_000d_43fc_e827, remainder: 0x0008_2b09 },
        Div64Result { quotient: 0x0000_0001_ccab_a11a, remainder: 0x0037_e8dd },
        Div64Result { quotient: 0x0000_0000_0a13_f729, remainder: 0x0566_dffd },
        Div64Result { quotient: 0x0000_0000_00e5_b64e, remainder: 0x3728_203b },
        Div64Result { quotient: 0x0000_0000_0085_a14b, remainder: 0x23d3_6726 },
        Div64Result { quotient: 0x0000_0000_0072_db27, remainder: 0x38f3_8cd7 },
        Div64Result { quotient: 0x0000_0000_0072_db27, remainder: 0x3880_b1b0 },
    ],
    [
        Div64Result { quotient: 0x00ea_feb9_c993_592b, remainder: 0x0000_0001 },
        Div64Result { quotient: 0x0011_0e5b_efa9_a991, remainder: 0x0000_0048 },
        Div64Result { quotient: 0x0004_1947_b4a1_d36a, remainder: 0x0000_00dc },
        Div64Result { quotient: 0x0000_0a66_7932_7311, remainder: 0x0000_c079 },
        Div64Result { quotient: 0x0000_0842_f488_162e, remainder: 0x0000_2284 },
        Div64Result { quotient: 0x0000_00f4_4597_40fc, remainder: 0x0008_4484 },
        Div64Result { quotient: 0x0000_0021_22c4_7bf9, remainder: 0x002c_a446 },
        Div64Result { quotient: 0x0000_0000_b993_6290, remainder: 0x0049_79c4 },
        Div64Result { quotient: 0x0000_0000_1085_e910, remainder: 0x05a8_3974 },
        Div64Result { quotient: 0x0000_0000_099c_a89d, remainder: 0x9db4_46bf },
        Div64Result { quotient: 0x0000_0000_0842_f488, remainder: 0x26b4_0b94 },
        Div64Result { quotient: 0x0000_0000_0842_f488, remainder: 0x1e71_170c },
    ],
    [
        Div64Result { quotient: 0x1b60_cece_589d_a1d2, remainder: 0x0000_0001 },
        Div64Result { quotient: 0x01fc_b42b_e145_3f5b, remainder: 0x0000_004f },
        Div64Result { quotient: 0x007a_3f24_57df_0749, remainder: 0x0000_013f },
        Div64Result { quotient: 0x0001_3631_30e3_ec7b, remainder: 0x0000_17aa },
        Div64Result { quotient: 0x0000_f667_4541_1d8a, remainder: 0x0000_b063 },
        Div64Result { quotient: 0x0000_1c75_7dfa_b350, remainder: 0x0004_8863 },
        Div64Result { quotient: 0x0000_03dc_4979_c652, remainder: 0x0022_4ea7 },
        Div64Result { quotient: 0x0000_0015_9edc_3144, remainder: 0x0640_9ab3 },
        Div64Result { quotient: 0x0000_0001_ecce_8a7e, remainder: 0x30bc_25e5 },
        Div64Result { quotient: 0x0000_0001_1ead_fee3, remainder: 0xa99c_48a8 },
        Div64Result { quotient: 0x0000_0000_f667_4543, remainder: 0x0a59_3ae9 },
        Div64Result { quotient: 0x0000_0000_f667_4542, remainder: 0x13f1_f5a5 },
    ],
    [
        Div64Result { quotient: 0x1c71_c71c_71c7_1c71, remainder: 0x0000_0002 },
        Div64Result { quotient: 0x0210_8421_0842_1084, remainder: 0x0000_000b },
        Div64Result { quotient: 0x007f_01fc_07f0_1fc0, remainder: 0x0000_00fb },
        Div64Result { quotient: 0x0001_4245_eabf_1f9a, remainder: 0x0000_a63d },
        Div64Result { quotient: 0x0000_ffff_ffff_ffff, remainder: 0x0000_fffb },
        Div64Result { quotient: 0x0000_1d91_3cec_c509, remainder: 0x0007_937b },
        Div64Result { quotient: 0x0000_0402_c70c_678f, remainder: 0x0005_bfc9 },
        Div64Result { quotient: 0x0000_0016_766c_b70b, remainder: 0x045e_df97 },
        Div64Result { quotient: 0x0000_0001_ffff_fffb, remainder: 0x8000_0000 },
        Div64Result { quotient: 0x0000_0001_29d8_4b3a, remainder: 0xa2e8_fe71 },
        Div64Result { quotient: 0x0000_0001_0000_0001, remainder: 0xffff_fffd },
        Div64Result { quotient: 0x0000_0001_0000_0000, remainder: 0xffff_fffb },
    ],
    [
        Div64Result { quotient: 0x1c71_c71c_71c7_1c71, remainder: 0x0000_0003 },
        Div64Result { quotient: 0x0210_8421_0842_1084, remainder: 0x0000_000c },
        Div64Result { quotient: 0x007f_01fc_07f0_1fc0, remainder: 0x0000_00fc },
        Div64Result { quotient: 0x0001_4245_eabf_1f9a, remainder: 0x0000_a63e },
        Div64Result { quotient: 0x0000_ffff_ffff_ffff, remainder: 0x0000_fffc },
        Div64Result { quotient: 0x0000_1d91_3cec_c509, remainder: 0x0007_937c },
        Div64Result { quotient: 0x0000_0402_c70c_678f, remainder: 0x0005_bfca },
        Div64Result { quotient: 0x0000_0016_766c_b70b, remainder: 0x045e_df98 },
        Div64Result { quotient: 0x0000_0001_ffff_fffc, remainder: 0x0000_0000 },
        Div64Result { quotient: 0x0000_0001_29d8_4b3a, remainder: 0xa2e8_fe72 },
        Div64Result { quotient: 0x0000_0001_0000_0002, remainder: 0x0000_0000 },
        Div64Result { quotient: 0x0000_0001_0000_0000, remainder: 0xffff_fffc },
    ],
    [
        Div64Result { quotient: 0x1c71_c71c_71c7_1c71, remainder: 0x0000_0006 },
        Div64Result { quotient: 0x0210_8421_0842_1084, remainder: 0x0000_000f },
        Div64Result { quotient: 0x007f_01fc_07f0_1fc0, remainder: 0x0000_00ff },
        Div64Result { quotient: 0x0001_4245_eabf_1f9a, remainder: 0x0000_a641 },
        Div64Result { quotient: 0x0000_ffff_ffff_ffff, remainder: 0x0000_ffff },
        Div64Result { quotient: 0x0000_1d91_3cec_c509, remainder: 0x0007_937f },
        Div64Result { quotient: 0x0000_0402_c70c_678f, remainder: 0x0005_bfcd },
        Div64Result { quotient: 0x0000_0016_766c_b70b, remainder: 0x045e_df9b },
        Div64Result { quotient: 0x0000_0001_ffff_fffc, remainder: 0x0000_0003 },
        Div64Result { quotient: 0x0000_0001_29d8_4b3a, remainder: 0xa2e8_fe75 },
        Div64Result { quotient: 0x0000_0001_0000_0002, remainder: 0x0000_0003 },
        Div64Result { quotient: 0x0000_0001_0000_0001, remainder: 0x0000_0000 },
    ],
];

/// Pure-Rust equivalent of the kernel `do_div` macro for a 64-bit dividend and
/// 32-bit divisor.
///
/// This updates `quotient` in place and returns the 32-bit remainder, matching
/// the observable behavior of `do_div(quotient, divisor)` used by the upstream
/// C test.
fn do_div(quotient: &mut u64, divisor: u32) -> u32 {
    let d = u64::from(divisor);
    let remainder = (*quotient % d) as u32;
    *quotient /= d;
    remainder
}

fn test_div64_verify(quotient: u64, remainder: u32, i: usize, j: usize) -> bool {
    quotient == TEST_DIV64_RESULTS[i][j].quotient && remainder == TEST_DIV64_RESULTS[i][j].remainder
}

/*
 * This needs to be a macro, because we don't want to rely on the compiler
 * to do constant propagation, and `do_div' may take a different path for
 * constants, so we do want to verify that as well.
 */
macro_rules! test_div64_one {
    ($dividend:expr, $divisor:expr, $i:expr, $j:expr) => {{
        let mut quotient: u64 = $dividend;
        let remainder: u32 = do_div(&mut quotient, $divisor);
        if !test_div64_verify(quotient, remainder, $i, $j) {
            let expected = TEST_DIV64_RESULTS[$i][$j];
            pr_err!(
                "ERROR: {:016x} / {:08x} => {:016x},{:08x}\n",
                $dividend as u64,
                $divisor as u32,
                quotient,
                remainder
            );
            pr_err!(
                "ERROR: expected value              => {:016x},{:08x}\n",
                expected.quotient,
                expected.remainder
            );
            false
        } else {
            true
        }
    }};
}

/*
 * Run calculation for the same divisor value expressed as a constant
 * and as a variable, so as to verify the implementation for both cases
 * should they be handled by different code execution paths.
 */
fn run_test_div64() -> bool {
    let mut i: usize = 0;
    while i < SIZE_DIV64_DIVIDENDS {
        let dividend: u64 = TEST_DIV64_DIVIDENDS[i];

        if !test_div64_one!(dividend, TEST_DIV64_DIVISOR_0, i, 0) {
            return false;
        }
        if !test_div64_one!(dividend, TEST_DIV64_DIVISOR_1, i, 1) {
            return false;
        }
        if !test_div64_one!(dividend, TEST_DIV64_DIVISOR_2, i, 2) {
            return false;
        }
        if !test_div64_one!(dividend, TEST_DIV64_DIVISOR_3, i, 3) {
            return false;
        }
        if !test_div64_one!(dividend, TEST_DIV64_DIVISOR_4, i, 4) {
            return false;
        }
        if !test_div64_one!(dividend, TEST_DIV64_DIVISOR_5, i, 5) {
            return false;
        }
        if !test_div64_one!(dividend, TEST_DIV64_DIVISOR_6, i, 6) {
            return false;
        }
        if !test_div64_one!(dividend, TEST_DIV64_DIVISOR_7, i, 7) {
            return false;
        }
        if !test_div64_one!(dividend, TEST_DIV64_DIVISOR_8, i, 8) {
            return false;
        }
        if !test_div64_one!(dividend, TEST_DIV64_DIVISOR_9, i, 9) {
            return false;
        }
        if !test_div64_one!(dividend, TEST_DIV64_DIVISOR_A, i, 10) {
            return false;
        }
        if !test_div64_one!(dividend, TEST_DIV64_DIVISOR_B, i, 11) {
            return false;
        }

        let mut j: usize = 0;
        while j < SIZE_DIV64_DIVISORS {
            if !test_div64_one!(dividend, TEST_DIV64_DIVISORS[j], i, j) {
                return false;
            }
            j += 1;
        }

        i += 1;
    }

    true
}

#[kunit_tests(test_div64_rust)]
mod tests {
    use super::*;

    #[test]
    fn test_div64_vectors() {
        assert!(run_test_div64());
    }
}

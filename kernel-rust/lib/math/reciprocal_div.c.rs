// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of the kernel reciprocal-division helpers.
//!
//! The arithmetic is implemented in safe Rust and returned using the exact bindgen-generated C ABI
//! structure types. Zero divisors and the unsupported `ceil(log2(d)) == 32` advanced-division case
//! return zero-initialized control values instead of triggering a hardware divide error or invalid
//! shift. Those inputs are outside the documented caller contract; behavior for valid divisors is
//! unchanged.

use kernel::bindings;
use kernel::prelude::*;

fn fls32(value: u32) -> u32 {
    if value == 0 {
        0
    } else {
        32 - value.leading_zeros()
    }
}

fn reciprocal_value_impl(d: u32) -> bindings::reciprocal_value {
    if d == 0 {
        return bindings::reciprocal_value {
            m: 0,
            sh1: 0,
            sh2: 0,
        };
    }

    let l = fls32(d.wrapping_sub(1));
    let numerator = (1u64 << 32).wrapping_mul((1u64 << l).wrapping_sub(u64::from(d)));
    let m = (numerator / u64::from(d)).wrapping_add(1);

    bindings::reciprocal_value {
        m: m as u32,
        sh1: l.min(1) as u8,
        sh2: l.saturating_sub(1) as u8,
    }
}

fn reciprocal_value_adv_impl(d: u32, prec: u8) -> bindings::reciprocal_value_adv {
    let zero = bindings::reciprocal_value_adv {
        m: 0,
        sh: 0,
        exp: 0,
        is_wide_m: false,
    };

    if d == 0 || prec == 0 || prec > 32 {
        return zero;
    }

    let l = fls32(d.wrapping_sub(1));
    if l >= 32 {
        return zero;
    }

    let mut post_shift = l;
    let base = 1u64 << (32 + l);
    let mut mlow = base / u64::from(d);
    let high_numerator = base.wrapping_add(1u64 << (32 + l - u32::from(prec)));
    let mut mhigh = high_numerator / u64::from(d);

    while post_shift > 0 {
        let lo = mlow >> 1;
        let hi = mhigh >> 1;

        if lo >= hi {
            break;
        }

        mlow = lo;
        mhigh = hi;
        post_shift -= 1;
    }

    bindings::reciprocal_value_adv {
        m: mhigh as u32,
        sh: post_shift as u8,
        exp: l as u8,
        is_wide_m: mhigh > u64::from(u32::MAX),
    }
}

/// Calculate basic reciprocal-division control values through the C ABI.
///
/// This function has no pointer, lifetime, aliasing, or concurrency requirements.
#[export]
pub unsafe extern "C" fn reciprocal_value(d: u32) -> bindings::reciprocal_value {
    reciprocal_value_impl(d)
}

/// Calculate advanced reciprocal-division control values through the C ABI.
///
/// This function has no pointer, lifetime, aliasing, or concurrency requirements.
#[export]
pub unsafe extern "C" fn reciprocal_value_adv(d: u32, prec: u8) -> bindings::reciprocal_value_adv {
    reciprocal_value_adv_impl(d, prec)
}

kernel::export_c_symbol!(reciprocal_value);
kernel::export_c_symbol!(reciprocal_value_adv);

struct ReciprocalDivModule;

impl kernel::Module for ReciprocalDivModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: ReciprocalDivModule,
    name: "reciprocal_div",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Reciprocal division helpers implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(reciprocal_div_rust)]
mod tests {
    use super::*;

    fn divide(a: u32, r: bindings::reciprocal_value) -> u32 {
        let t = ((u64::from(a) * u64::from(r.m)) >> 32) as u32;
        (t + ((a - t) >> r.sh1)) >> r.sh2
    }

    #[test]
    fn basic_reciprocal_matches_division_for_small_divisors() {
        for d in 1..1025u32 {
            let r = reciprocal_value_impl(d);
            for a in [0, 1, 2, 17, 255, 4096, 65_535, u32::MAX / 2, u32::MAX] {
                assert_eq!(divide(a, r), a / d);
            }
        }
    }

    #[test]
    fn basic_reciprocal_reference_values() {
        let r = reciprocal_value_impl(3);
        assert_eq!(r.m, 1_431_655_766);
        assert_eq!(r.sh1, 1);
        assert_eq!(r.sh2, 1);

        let r = reciprocal_value_impl(10);
        assert_eq!(r.m, 2_576_980_378);
        assert_eq!(r.sh1, 1);
        assert_eq!(r.sh2, 3);
    }

    #[test]
    fn advanced_reciprocal_reference_values() {
        let r = reciprocal_value_adv_impl(3, 32);
        assert_eq!(r.m, 2_863_311_531);
        assert_eq!(r.sh, 1);
        assert_eq!(r.exp, 2);
        assert!(!r.is_wide_m);

        let r = reciprocal_value_adv_impl(10, 32);
        assert_eq!(r.m, 3_435_973_837);
        assert_eq!(r.sh, 3);
        assert_eq!(r.exp, 4);
        assert!(!r.is_wide_m);
    }

    #[test]
    fn invalid_inputs_are_deterministic() {
        let r = reciprocal_value_impl(0);
        assert_eq!((r.m, r.sh1, r.sh2), (0, 0, 0));

        let r = reciprocal_value_adv_impl(0, 32);
        assert_eq!((r.m, r.sh, r.exp, r.is_wide_m), (0, 0, 0, false));

        let r = reciprocal_value_adv_impl(u32::MAX, 32);
        assert_eq!((r.m, r.sh, r.exp, r.is_wide_m), (0, 0, 0, false));
    }
}

// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of the kernel rational-fraction approximation helper.
//!
//! The continued-fraction algorithm is implemented in safe Rust as a value-returning function.
//! Unsafe code is confined to the two output-pointer writes required by the historical C ABI.
//! Arithmetic that can overflow in the C implementation uses explicit wrapping operations so the
//! Rust implementation remains deterministic when kernel overflow checks are enabled.

use kernel::prelude::*;

fn rational_best_approximation_impl(
    given_numerator: usize,
    given_denominator: usize,
    max_numerator: usize,
    max_denominator: usize,
) -> (usize, usize) {
    let mut n = given_numerator;
    let mut d = given_denominator;
    let mut n0 = 0usize;
    let mut d0 = 1usize;
    let mut n1 = 1usize;
    let mut d1 = 0usize;

    loop {
        if d == 0 {
            break;
        }

        let dp = d;
        let a = n / d;
        d = n % d;
        n = dp;

        let n2 = n0.wrapping_add(a.wrapping_mul(n1));
        let d2 = d0.wrapping_add(a.wrapping_mul(d1));

        if n2 > max_numerator || d2 > max_denominator {
            let mut t = usize::MAX;

            if d1 != 0 {
                t = max_denominator.wrapping_sub(d0) / d1;
            }
            if n1 != 0 {
                t = core::cmp::min(t, max_numerator.wrapping_sub(n0) / n1);
            }

            if d1 == 0
                || 2usize.wrapping_mul(t) > a
                || (2usize.wrapping_mul(t) == a && d0.wrapping_mul(dp) > d1.wrapping_mul(d))
            {
                n1 = n0.wrapping_add(t.wrapping_mul(n1));
                d1 = d0.wrapping_add(t.wrapping_mul(d1));
            }
            break;
        }

        n0 = n1;
        n1 = n2;
        d0 = d1;
        d1 = d2;
    }

    (n1, d1)
}

/// Calculate the best rational approximation through the C ABI.
///
/// # Safety
///
/// `best_numerator` and `best_denominator` must each be valid for writing one `unsigned long`.
/// They may not alias each other. This is the same contract as the upstream C function. Null
/// pointers are outside that contract; this implementation makes that invalid input a no-op rather
/// than dereferencing them.
#[export]
pub unsafe extern "C" fn rational_best_approximation(
    given_numerator: usize,
    given_denominator: usize,
    max_numerator: usize,
    max_denominator: usize,
    best_numerator: *mut usize,
    best_denominator: *mut usize,
) {
    if best_numerator.is_null() || best_denominator.is_null() {
        return;
    }

    let (numerator, denominator) = rational_best_approximation_impl(
        given_numerator,
        given_denominator,
        max_numerator,
        max_denominator,
    );

    // SAFETY: The caller upholds the output-pointer validity and non-aliasing contract documented
    // above; null pointers were rejected before these writes.
    unsafe {
        *best_numerator = numerator;
        *best_denominator = denominator;
    }
}

kernel::export_c_symbol!(rational_best_approximation);

struct RationalModule;

impl kernel::Module for RationalModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: RationalModule,
    name: "rational",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Rational fraction approximation implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(rational_rust)]
mod tests {
    use super::*;

    fn approximate(num: usize, den: usize, max_num: usize, max_den: usize) -> (usize, usize) {
        rational_best_approximation_impl(num, den, max_num, max_den)
    }

    #[test]
    fn matches_upstream_kunit_vectors() {
        assert_eq!(approximate(1230, 10, 100, 20), (100, 1));
        assert_eq!(approximate(34567, 100, 120, 20), (120, 1));
        assert_eq!(approximate(1, 30, 100, 10), (0, 1));
        assert_eq!(approximate(1, 19, 100, 10), (1, 10));
        assert_eq!(approximate(27, 32, 16, 16), (11, 13));
        assert_eq!(approximate(1155, 7735, 255, 255), (33, 221));
        assert_eq!(approximate(87, 32, 70, 32), (68, 25));
        assert_eq!(approximate(14533, 4626, 15000, 2400), (7433, 2366));
    }

    #[test]
    fn exact_representable_ratio_is_preserved() {
        assert_eq!(approximate(3, 7, 100, 100), (3, 7));
        assert_eq!(approximate(0, 1, 100, 100), (0, 1));
    }

    #[test]
    fn zero_denominator_matches_c_control_flow() {
        assert_eq!(approximate(5, 0, 100, 100), (1, 0));
    }

    #[test]
    fn pi_approximation_matches_documented_example_shape() {
        assert_eq!(approximate(31_415, 10_000, 255, 31), (22, 7));
    }
}

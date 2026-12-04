// SPDX-License-Identifier: GPL-2.0

//! Safe Rust greatest-common-divisor implementation for kernel use.
//!
//! Behavioural reference: upstream `lib/math/gcd.c`. This module implements the efficient
//! binary GCD algorithm used when `efficient_ffs_key` is enabled. It does not itself export
//! the upstream C symbol name; when the migration option is enabled, the upstream C
//! compatibility shim delegates that symbol to the Rust implementation.

use macros::{export, kunit_tests};

/// Calculate the greatest common divisor of `a` and `b`.
///
/// This preserves the upstream edge-case semantics: `gcd(0, b)` returns `b`,
/// `gcd(a, 0)` returns `a`, and `gcd(0, 0)` returns `0`.
pub fn gcd(mut a: usize, mut b: usize) -> usize {
    let r = a | b;
    if a == 0 || b == 0 {
        return r;
    }

    let common_shift = r.trailing_zeros();
    let low_bit = r & r.wrapping_neg();

    b >>= b.trailing_zeros();
    if b == 1 {
        return low_bit;
    }

    loop {
        a >>= a.trailing_zeros();
        if a == 1 {
            return low_bit;
        }
        if a == b {
            return a << common_shift;
        }
        if a < b {
            core::mem::swap(&mut a, &mut b);
        }
        a -= b;
    }
}

/// Calculate a greatest common divisor through the C ABI migration boundary.
///
/// This function has no pointer inputs and therefore no additional memory-safety contract
/// beyond the upstream C ABI.
#[export]
pub extern "C" fn rust_gcd(a: usize, b: usize) -> usize {
    gcd(a, b)
}

#[cfg(CONFIG_RUST_GCD_KUNIT_TEST)]
#[kunit_tests(rust_gcd)]
mod tests {
    use super::*;

    #[test]
    fn matches_upstream_reference_vectors() {
        assert_eq!(gcd(48, 18), 6);
        assert_eq!(gcd(18, 48), 6);
        assert_eq!(gcd(56, 98), 14);
        assert_eq!(gcd(17, 13), 1);
        assert_eq!(gcd(101, 103), 1);
        assert_eq!(gcd(270, 192), 6);
    }

    #[test]
    fn handles_zero_and_identity_inputs() {
        assert_eq!(gcd(0, 5), 5);
        assert_eq!(gcd(7, 0), 7);
        assert_eq!(gcd(0, 0), 0);
        assert_eq!(gcd(36, 36), 36);
    }

    #[test]
    fn handles_max_values() {
        assert_eq!(gcd(usize::MAX, 1), 1);
        assert_eq!(gcd(usize::MAX, usize::MAX), usize::MAX);
        let high_bit = 1usize << (usize::BITS as usize - 1);
        let next_bit = 1usize << (usize::BITS as usize - 2);
        assert_eq!(gcd(high_bit, next_bit), next_bit);
    }
}

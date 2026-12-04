// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of the kernel integer greatest-common-divisor helper.
//!
//! The algorithm is implemented entirely in safe Rust. The C implementation selects between two
//! equivalent binary-GCD loops through a static key; the key is retained in the compatibility shim
//! because architecture code can disable it, while this implementation uses the same mathematically
//! equivalent binary algorithm unconditionally.

use kernel::prelude::*;

fn gcd_impl(mut a: usize, mut b: usize) -> usize {
    if a == 0 {
        return b;
    }
    if b == 0 {
        return a;
    }

    let common_shift = (a | b).trailing_zeros();
    a >>= a.trailing_zeros();

    loop {
        b >>= b.trailing_zeros();
        if a > b {
            core::mem::swap(&mut a, &mut b);
        }
        b -= a;
        if b == 0 {
            return a << common_shift;
        }
    }
}

/// Calculate the greatest common divisor of two unsigned longs.
///
/// This function has no pointer, lifetime, aliasing, or concurrency requirements.
#[export]
pub unsafe extern "C" fn gcd(a: usize, b: usize) -> usize {
    gcd_impl(a, b)
}

struct GcdModule;

impl kernel::Module for GcdModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: GcdModule,
    name: "gcd",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Integer greatest common divisor implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(gcd_rust)]
mod tests {
    use super::*;

    #[test]
    fn matches_linux_reference_vectors() {
        assert_eq!(gcd_impl(48, 18), 6);
        assert_eq!(gcd_impl(18, 48), 6);
        assert_eq!(gcd_impl(56, 98), 14);
        assert_eq!(gcd_impl(17, 13), 1);
        assert_eq!(gcd_impl(270, 192), 6);
    }

    #[test]
    fn handles_zero_and_identity_cases() {
        assert_eq!(gcd_impl(0, 5), 5);
        assert_eq!(gcd_impl(7, 0), 7);
        assert_eq!(gcd_impl(0, 0), 0);
        assert_eq!(gcd_impl(36, 36), 36);
    }

    #[test]
    fn handles_large_values() {
        let max = usize::MAX;
        assert_eq!(gcd_impl(max, 1), 1);
        assert_eq!(gcd_impl(max, max), max);
        assert_eq!(gcd_impl(1 << 63, 1 << 62), 1 << 62);
    }
}

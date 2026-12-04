// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of the kernel integer least-common-multiple helpers.

use kernel::prelude::*;

extern "C" {
    fn gcd(a: usize, b: usize) -> usize;
}

fn lcm_impl(a: usize, b: usize) -> usize {
    if a == 0 || b == 0 {
        return 0;
    }

    // SAFETY: `gcd` is a value-only arithmetic function with no pointer, lifetime, aliasing, or
    // concurrency requirements.
    let divisor = unsafe { gcd(a, b) };
    (a / divisor).wrapping_mul(b)
}

fn lcm_not_zero_impl(a: usize, b: usize) -> usize {
    let value = lcm_impl(a, b);
    if value != 0 {
        value
    } else if b != 0 {
        b
    } else {
        a
    }
}

/// Calculate the least common multiple of two unsigned longs.
///
/// This function has no pointer, lifetime, aliasing, or concurrency requirements. Multiplication
/// wraps exactly as the historical unsigned C ABI does.
#[export]
pub unsafe extern "C" fn lcm(a: usize, b: usize) -> usize {
    lcm_impl(a, b)
}

/// Calculate the least common multiple, substituting the nonzero input when either input is zero.
///
/// This function has no pointer, lifetime, aliasing, or concurrency requirements.
#[export]
pub unsafe extern "C" fn lcm_not_zero(a: usize, b: usize) -> usize {
    lcm_not_zero_impl(a, b)
}

kernel::export_c_symbol_gpl!(lcm);
kernel::export_c_symbol_gpl!(lcm_not_zero);

struct LcmModule;

impl kernel::Module for LcmModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: LcmModule,
    name: "lcm",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Integer least common multiple implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(lcm_rust)]
mod tests {
    use super::*;

    #[test]
    fn matches_reference_vectors() {
        assert_eq!(lcm_impl(4, 6), 12);
        assert_eq!(lcm_impl(21, 6), 42);
        assert_eq!(lcm_impl(17, 13), 221);
    }

    #[test]
    fn handles_zero_cases() {
        assert_eq!(lcm_impl(0, 5), 0);
        assert_eq!(lcm_impl(7, 0), 0);
        assert_eq!(lcm_impl(0, 0), 0);
        assert_eq!(lcm_not_zero_impl(0, 5), 5);
        assert_eq!(lcm_not_zero_impl(7, 0), 7);
        assert_eq!(lcm_not_zero_impl(0, 0), 0);
    }
}

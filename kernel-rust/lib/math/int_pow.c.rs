// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of the kernel integer exponentiation helper.

use kernel::prelude::*;

fn int_pow_impl(mut base: u64, mut exp: u32) -> u64 {
    let mut result = 1u64;

    while exp != 0 {
        if exp & 1 != 0 {
            result = result.wrapping_mul(base);
        }
        exp >>= 1;
        base = base.wrapping_mul(base);
    }

    result
}

/// Compute `base` raised to the power `exp`.
///
/// This function has no pointer, lifetime, aliasing, or concurrency requirements. Overflow wraps
/// exactly as the historical unsigned C ABI does.
#[export]
pub unsafe extern "C" fn int_pow(base: u64, exp: u32) -> u64 {
    int_pow_impl(base, exp)
}

kernel::export_c_symbol_gpl!(int_pow);

struct IntPowModule;

impl kernel::Module for IntPowModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: IntPowModule,
    name: "int_pow",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Integer exponentiation implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(int_pow_rust)]
mod tests {
    use super::*;

    #[test]
    fn matches_linux_reference_vectors() {
        assert_eq!(int_pow_impl(64, 0), 1);
        assert_eq!(int_pow_impl(64, 1), 64);
        assert_eq!(int_pow_impl(0, 5), 0);
        assert_eq!(int_pow_impl(1, 64), 1);
        assert_eq!(int_pow_impl(2, 2), 4);
        assert_eq!(int_pow_impl(2, 3), 8);
        assert_eq!(int_pow_impl(5, 5), 3125);
        assert_eq!(int_pow_impl(u64::MAX, 1), u64::MAX);
        assert_eq!(int_pow_impl(2, 63), 1u64 << 63);
    }

    #[test]
    fn overflow_is_wrapping_like_c() {
        assert_eq!(int_pow_impl(2, 64), 0);
        assert_eq!(int_pow_impl(u64::MAX, 2), 1);
    }
}

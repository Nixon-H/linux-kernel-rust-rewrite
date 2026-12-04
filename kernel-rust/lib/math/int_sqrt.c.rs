// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of the kernel integer square-root helper.

use kernel::prelude::*;

fn int_sqrt_impl(x: usize) -> usize {
    if x <= 1 {
        return x;
    }

    let top_bit = usize::BITS - 1 - x.leading_zeros();
    let mut m = (1 as usize) << (top_bit & !1u32);
    let mut x = x;
    let mut y = 0 as usize;

    while m != 0 {
        let b = y.wrapping_add(m);
        y >>= 1;

        if x >= b {
            x = x.wrapping_sub(b);
            y = y.wrapping_add(m);
        }
        m >>= 2;
    }

    y
}

/// Compute `floor(sqrt(x))`.
///
/// This function has no pointer, lifetime, aliasing, or concurrency requirements.
#[export]
pub unsafe extern "C" fn int_sqrt(x: usize) -> usize {
    int_sqrt_impl(x)
}

kernel::export_c_symbol!(int_sqrt);

struct IntSqrtModule;

impl kernel::Module for IntSqrtModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: IntSqrtModule,
    name: "int_sqrt",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Integer square root implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(int_sqrt_rust)]
mod tests {
    use super::*;

    #[test]
    fn matches_linux_reference_vectors() {
        let cases = [
            (0, 0),
            (1, 1),
            (2, 1),
            (3, 1),
            (4, 2),
            (9, 3),
            (15, 3),
            (16, 4),
            (17, 4),
            (80, 8),
            (81, 9),
            (82, 9),
            (255, 15),
            (256, 16),
            (257, 16),
            (2147483648, 46340),
            (4294967295, 65535),
        ];
        for (x, expected) in cases {
            assert_eq!(int_sqrt_impl(x), expected);
        }
    }

    #[test]
    fn handles_64_bit_max_on_64_bit_long() {
        if usize::BITS == 64 {
            assert_eq!(int_sqrt_impl(usize::MAX), u32::MAX as usize);
        }
    }
}

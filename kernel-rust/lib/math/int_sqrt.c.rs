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

// int_sqrt64: upstream is gated `#if BITS_PER_LONG < 64` — compiles out
// entirely on 64-bit. Exact cross-config transcription under the same
// gate: x86_64 objects must be bit-for-bit unaffected.
#[cfg(target_pointer_width = "32")]
fn int_sqrt64_impl(x: u64) -> u32 {
    if x <= usize::MAX as u64 {
        return int_sqrt_impl(x as usize) as u32;
    }

    let top_bit = u64::BITS - 1 - x.leading_zeros();
    let mut m = 1u64 << (top_bit & !1u32);
    let mut x = x;
    let mut y = 0u64;

    while m != 0 {
        let b = y.wrapping_add(m);
        y >>= 1;

        if x >= b {
            x = x.wrapping_sub(b);
            y = y.wrapping_add(m);
        }
        m >>= 2;
    }

    y as u32
}

/// Compute `floor(sqrt(x))` for 64-bit input (32-bit platforms only).
///
/// This function has no pointer, lifetime, aliasing, or concurrency requirements.
#[cfg(target_pointer_width = "32")]
#[export]
pub unsafe extern "C" fn int_sqrt64(x: u64) -> u32 {
    int_sqrt64_impl(x)
}

#[cfg(target_pointer_width = "32")]
kernel::export_c_symbol!(int_sqrt64);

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

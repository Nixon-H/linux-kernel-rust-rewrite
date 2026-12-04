// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of the kernel integer greatest-common-divisor helper.
//!
//! The algorithm and the architecture-controlled static key are implemented in Rust. Both
//! upstream binary-GCD loops are retained so the key preserves the upstream performance
//! selection semantics without a C fallback or export shim.

use kernel::bindings;
use kernel::prelude::*;

#[cfg(CONFIG_JUMP_LABEL)]
/// Architecture-controlled static key selecting the efficient-ffs binary GCD path.
#[no_mangle]
pub static mut efficient_ffs_key: bindings::static_key_true = bindings::static_key_true {
    key: bindings::static_key {
        enabled: bindings::atomic_t { counter: 1 },
        __bindgen_anon_1: bindings::static_key__bindgen_ty_1 { type_: 1 },
    },
};

#[cfg(not(CONFIG_JUMP_LABEL))]
/// Architecture-controlled static key selecting the efficient-ffs binary GCD path.
#[no_mangle]
pub static mut efficient_ffs_key: bindings::static_key_true = bindings::static_key_true {
    key: bindings::static_key {
        enabled: bindings::atomic_t { counter: 1 },
    },
};

#[inline]
fn efficient_ffs_enabled() -> bool {
    #[cfg(CONFIG_CPU_NO_EFFICIENT_FFS)]
    {
        false
    }

    #[cfg(not(CONFIG_CPU_NO_EFFICIENT_FFS))]
    {
        #[cfg(not(CONFIG_JUMP_LABEL))]
        {
            // SAFETY: `efficient_ffs_key` is a live static key with the same layout and
            // initialization contract as the C DEFINE_STATIC_KEY_TRUE definition.
            unsafe {
                bindings::static_key_count(core::ptr::addr_of_mut!(efficient_ffs_key.key)) > 0
            }
        }

        #[cfg(CONFIG_JUMP_LABEL)]
        {
            // SAFETY: `efficient_ffs_key` is a real static key initialized as true. The
            // generated branch/patch-table entry uses the same key/field layout as C.
            unsafe {
                !kernel::jump_label::arch_static_branch!(
                    efficient_ffs_key,
                    bindings::static_key_true,
                    key,
                    true
                )
            }
        }
    }
}

fn binary_gcd(mut a: usize, mut b: usize) -> usize {
    let r = a | b;

    b >>= b.trailing_zeros();
    if b == 1 {
        return r & r.wrapping_neg();
    }

    loop {
        a >>= a.trailing_zeros();
        if a == 1 {
            return r & r.wrapping_neg();
        }
        if a == b {
            return a << r.trailing_zeros();
        }
        if a < b {
            core::mem::swap(&mut a, &mut b);
        }
        a -= b;
    }
}

fn even_odd_gcd(mut a: usize, mut b: usize) -> usize {
    let r = (a | b) & (a | b).wrapping_neg();

    while b & r == 0 {
        b >>= 1;
    }
    if b == r {
        return r;
    }

    loop {
        while a & r == 0 {
            a >>= 1;
        }
        if a == r {
            return r;
        }
        if a == b {
            return a;
        }
        if a < b {
            core::mem::swap(&mut a, &mut b);
        }
        a -= b;
        a >>= 1;
        if a & r != 0 {
            a = a.wrapping_add(b);
        }
        a >>= 1;
    }
}

fn gcd_impl(a: usize, b: usize) -> usize {
    let r = a | b;
    if a == 0 || b == 0 {
        return r;
    }

    #[cfg(not(CONFIG_CPU_NO_EFFICIENT_FFS))]
    if efficient_ffs_enabled() {
        return binary_gcd(a, b);
    }

    even_odd_gcd(a, b)
}

/// Calculate the greatest common divisor of two unsigned longs.
///
/// This function has no pointer, lifetime, aliasing, or concurrency requirements.
#[export]
pub unsafe extern "C" fn gcd(a: usize, b: usize) -> usize {
    gcd_impl(a, b)
}

kernel::export_c_symbol_gpl!(gcd);
kernel::export_c_symbol_gpl!(efficient_ffs_key);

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

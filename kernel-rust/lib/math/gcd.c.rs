// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `lib/math/gcd.c`.
//!
//! Active configuration facts: `CONFIG_CPU_NO_EFFICIENT_FFS` is absent and
//! `CONFIG_JUMP_LABEL` is not enabled.  The object therefore contains both
//! upstream GCD state machines, a globally visible four-byte
//! `efficient_ffs_key` initialized to one, and the fallback static-branch test
//! `atomic_read(&key.enabled) > 0`.  The key is represented with the exact
//! bindgen static-key layout, and the branch is a volatile scalar load rather
//! than a helper call.  Compiler-generated `.discard.addressable` metadata in
//! the C oracle is dead link-discarded export expansion noise and is
//! intentionally not reproduced.

use kernel::bindings;
use kernel::ffi::c_ulong;
use kernel::prelude::*;

const _: () = assert!(core::mem::size_of::<bindings::static_key_true>() == 4);
const _: () = assert!(core::mem::align_of::<bindings::static_key_true>() == 4);
const _: () = assert!(core::mem::offset_of!(bindings::static_key_true, key) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::static_key, enabled) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::atomic_t, counter) == 0);
const _: () = assert!(core::mem::size_of::<c_ulong>() == core::mem::size_of::<usize>());

/// Upstream `DEFINE_STATIC_KEY_TRUE(efficient_ffs_key)` in the active
/// no-`CONFIG_JUMP_LABEL` layout.  Although the Rust item is private, the
/// exact-name C ABI object is intentionally global because upstream declares
/// the key extern in `include/linux/gcd.h`.
#[export_name = "efficient_ffs_key"]
static mut EFFICIENT_FFS_KEY: bindings::static_key_true = bindings::static_key_true {
    key: bindings::static_key {
        enabled: bindings::atomic_t { counter: 1 },
    },
};

/// Active-config `static_branch_likely(&efficient_ffs_key)` composition.
#[inline(always)]
fn efficient_ffs_branch() -> bool {
    // SAFETY: `EFFICIENT_FFS_KEY` is live static storage for the lifetime of
    // the kernel. A volatile 32-bit load is upstream's no-jump-label
    // `atomic_read()`/READ_ONCE composition for the enabled counter.
    unsafe {
        core::ptr::read_volatile(core::ptr::addr_of!(
            EFFICIENT_FFS_KEY.key.enabled.counter
        )) > 0
    }
}

/// Upstream binary GCD implementation selected when efficient `__ffs` is
/// available.  Inputs are nonzero, as guaranteed by the exported wrapper.
#[inline(always)]
fn binary_gcd(mut a: c_ulong, mut b: c_ulong) -> c_ulong {
    let r = a | b;

    b = b.wrapping_shr(b.trailing_zeros());
    if b == 1 {
        return r & r.wrapping_neg();
    }

    loop {
        a = a.wrapping_shr(a.trailing_zeros());
        if a == 1 {
            return r & r.wrapping_neg();
        }
        if a == b {
            return a.wrapping_shl(r.trailing_zeros());
        }

        if a < b {
            let tmp = a;
            a = b;
            b = tmp;
        }
        a = a.wrapping_sub(b);
    }
}

/// Calculate the greatest common divisor of two unsigned longs.
///
/// # Safety
///
/// This function has no pointer, lifetime, or synchronization contract beyond
/// the upstream C ABI; it is marked `unsafe` solely to match the bindgen-visible
/// kernel function type used by Rust-for-Linux export verification.
#[export]
pub unsafe extern "C" fn gcd(mut a: c_ulong, mut b: c_ulong) -> c_ulong {
    let mut r = a | b;

    if a == 0 || b == 0 {
        return r;
    }

    if efficient_ffs_branch() {
        return binary_gcd(a, b);
    }

    // Isolate lsbit of r.
    r &= r.wrapping_neg();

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
            let tmp = a;
            a = b;
            b = tmp;
        }
        a = a.wrapping_sub(b);
        a >>= 1;
        if a & r != 0 {
            a = a.wrapping_add(b);
        }
        a >>= 1;
    }
}

kernel::export_c_symbol_gpl!(gcd);

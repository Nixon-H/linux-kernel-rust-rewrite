// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `lib/bsearch.c` and the
//! `__inline_bsearch` implementation in `include/linux/bsearch.h`.
//!
//! The migration tree deliberately replaces the C inline helper with an
//! out-of-line `bsearch` call, so this one exported function is also the
//! implementation used by exception-table lookup and the x86 text-poke INT3
//! path.  The ordering of operations below is therefore the upstream ordering,
//! not an idiomatically simplified binary search: compare at the scaled
//! midpoint, advance past the pivot only for a positive comparison, decrement
//! `num` only on that same path, and halve `num` on every iteration.
//!
//! Active-config metadata: upstream `lib/bsearch.c` carries plain
//! `EXPORT_SYMBOL(bsearch)` and `NOKPROBE_SYMBOL(bsearch)`.  `#[export]`
//! verifies the bindgen-visible C ABI and emits the machine symbol,
//! `export_c_symbol!` emits the ksymtab record, and the small assembly item
//! below emits the kprobe-blacklist record.  The compiler-generated
//! `.discard.addressable` word in the C oracle is discarded noise rather than
//! linked kernel state and is intentionally not reproduced.

use kernel::bindings::cmp_func_t;
use kernel::ffi::c_void;
use kernel::prelude::*;

/// Binary-search an ascending array for `key`.
///
/// This is the exact upstream `__inline_bsearch` algorithm.  The key need not
/// have the element type; `cmp` defines the ordering relationship between the
/// key and each pivot element.  Unsigned element-index arithmetic wraps in the
/// same `size_t` domain as the C implementation (notably under the pinned
/// kernel rustc invocation, which enables overflow checks).
///
/// # Safety
///
/// Upstream ABI contract: `base` must point to `num` contiguous elements of
/// `size` bytes sorted in ascending order under `cmp`, or be an otherwise
/// valid pointer for the zero-length case; `key` must be valid for `cmp`; and
/// `cmp` must be non-null, pure with respect to the searched ordering, and
/// return negative, zero, or positive in the usual three-way comparison
/// sense.  The returned pointer borrows the searched array and is null when
/// no equal element is found.
#[export]
pub unsafe extern "C" fn bsearch(
    key: *const c_void,
    base: *const c_void,
    num: usize,
    size: usize,
    cmp: cmp_func_t,
) -> *mut c_void {
    // SAFETY: a null comparison function is outside the upstream C contract.
    // `cmp_func_t` is an ABI function pointer transported through bindgen's
    // nullable `Option` representation; unchecked extraction preserves the C
    // call behavior without introducing a Rust panic path into early exception
    // handling.
    let cmp = unsafe { cmp.unwrap_unchecked() };
    let mut base = base.cast::<u8>();
    let mut num = num;

    while num > 0 {
        let pivot = base.wrapping_add((num >> 1).wrapping_mul(size));
        // SAFETY: the caller guarantees that both pointers satisfy the
        // comparison function's upstream contract.  `pivot` is the same byte
        // address computed by the C expression `base + (num >> 1) * size`.
        let result = unsafe { cmp(key, pivot.cast::<c_void>()) };

        if result == 0 {
            return pivot.cast_mut().cast::<c_void>();
        }

        if result > 0 {
            base = pivot.wrapping_add(size);
            num = num.wrapping_sub(1);
        }
        num >>= 1;
    }

    core::ptr::null_mut()
}

kernel::export_c_symbol!(bsearch);

// `NOKPROBE_SYMBOL(bsearch)`: one writable eight-byte record containing the
// function address.  This is link/section metadata, not translated control
// flow, so handwritten assembler is the correct execution-environment edge.
core::arch::global_asm!(
    ".section \"_kprobe_blacklist\",\"aw\"",
    ".balign 8",
    ".type _kbl_addr_bsearch,@object",
    "_kbl_addr_bsearch:",
    ".quad bsearch",
    ".size _kbl_addr_bsearch, 8",
    ".previous",
);

// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `lib/iomap_copy.c`.
//!
//! The validated target is x86-64.  x86 supplies an architecture inline
//! `__iowrite32_copy()` (`rep movsl`), so this object contains only the two
//! upstream entry points visible in the oracle: `__ioread32_copy()` and the
//! 64-bit `__iowrite64_copy()` implementation.  The port preserves the exact
//! upstream ascending-unit copy loops and access classes: MMIO endpoints use
//! volatile single-copy machine-word accesses corresponding to x86
//! `__raw_readl()`/`__raw_writeq()`, while the ordinary-memory endpoint uses
//! ordinary aligned accesses.  No ordering barrier is added or removed and no
//! `rust_helper_*` interface is introduced.  Dead compiler-generated
//! `.discard.addressable` export metadata is intentionally not reproduced.

use kernel::ffi::c_void;
use kernel::prelude::*;

const _: () = assert!(core::mem::size_of::<u32>() == 4);
const _: () = assert!(core::mem::align_of::<u32>() == 4);
#[cfg(CONFIG_64BIT)]
const _: () = assert!(core::mem::size_of::<u64>() == 8);
#[cfg(CONFIG_64BIT)]
const _: () = assert!(core::mem::align_of::<u64>() == 8);

/// Copy 32-bit units from MMIO storage to ordinary memory.
///
/// # Safety
///
/// Upstream ABI contract: `from` is readable naturally aligned 32-bit MMIO
/// storage for `count` units, `to` is writable naturally aligned ordinary
/// storage for the same number of units, and the ranges satisfy upstream's
/// non-overlap/MMIO identity requirements.
#[inline(never)]
#[export]
pub unsafe extern "C" fn __ioread32_copy(
    to: *mut c_void,
    from: *const c_void,
    count: usize,
) {
    let mut dst = to.cast::<u32>();
    let mut src = from.cast::<u32>();
    // SAFETY: the caller contract makes `count` consecutive u32 units part of
    // the same readable MMIO range, so the one-past-end cursor is valid in the
    // same sense as upstream's `src + count`.
    let end = unsafe { src.add(count) };

    while src < end {
        // SAFETY: `src < end`, so this is one of the contracted aligned MMIO
        // units.  The volatile dword load is the active x86 __raw_readl
        // machine-access class.
        let value = unsafe { core::ptr::read_volatile(src) };
        // SAFETY: the destination has one writable aligned ordinary-memory
        // u32 for every source unit.
        unsafe { core::ptr::write(dst, value) };
        // SAFETY: both cursors remain within their respective ranges through
        // the final one-past-end position, exactly as upstream post-increments.
        unsafe {
            src = src.add(1);
            dst = dst.add(1);
        }
    }
}

/// Copy 64-bit units from ordinary memory to MMIO storage.
///
/// # Safety
///
/// Upstream ABI contract: `from` is readable naturally aligned 64-bit ordinary
/// storage for `count` units and `to` is writable naturally aligned 64-bit
/// MMIO storage for the same number of units.
#[cfg(CONFIG_64BIT)]
#[inline(never)]
#[export]
pub unsafe extern "C" fn __iowrite64_copy(
    to: *mut c_void,
    from: *const c_void,
    count: usize,
) {
    let mut dst = to.cast::<u64>();
    let mut src = from.cast::<u64>();
    // SAFETY: the caller contract makes `count` consecutive u64 units part of
    // the same readable ordinary-memory range, so the end cursor is valid in
    // the same sense as upstream's `src + count`.
    let end = unsafe { src.add(count) };

    while src < end {
        // SAFETY: `src < end`, so this is one of the contracted aligned
        // ordinary-memory u64 units.
        let value = unsafe { core::ptr::read(src) };
        // SAFETY: the destination has one writable aligned MMIO u64 for every
        // source unit.  The volatile qword write is the active x86
        // __raw_writeq machine-access class.
        unsafe { core::ptr::write_volatile(dst, value) };
        // SAFETY: both cursors remain within their respective ranges through
        // the final one-past-end position, exactly as upstream post-increments.
        unsafe {
            src = src.add(1);
            dst = dst.add(1);
        }
    }
}

/// 32-bit-target composition of upstream's 64-bit copy entry point.
///
/// The validated object is x86-64 and never compiles this branch.  It is kept
/// explicit so the source-level configuration structure remains visible rather
/// than silently substituting a different algorithm: upstream implements the
/// 64-bit copy as `count * 2` 32-bit copies when `CONFIG_64BIT` is unset.
///
/// # Safety
///
/// Same range and alignment contract as the exported entry point, adjusted to
/// the upstream paired-32-bit composition.
#[cfg(not(CONFIG_64BIT))]
#[inline(never)]
#[export]
pub unsafe extern "C" fn __iowrite64_copy(
    to: *mut c_void,
    from: *const c_void,
    count: usize,
) {
    let mut dst = to.cast::<u32>();
    let mut src = from.cast::<u32>();
    let words = count.wrapping_mul(2);
    // SAFETY: the upstream contract supplies storage for `count` u64 values,
    // which is exactly `count * 2` naturally aligned u32 lanes on this target.
    let end = unsafe { src.add(words) };

    while src < end {
        // SAFETY: `src < end`, so the source lane is readable aligned ordinary
        // memory and the destination lane is writable aligned MMIO storage.
        let value = unsafe { core::ptr::read(src) };
        unsafe { core::ptr::write_volatile(dst, value) };
        // SAFETY: cursors advance within the paired-word ranges through their
        // final one-past-end positions.
        unsafe {
            src = src.add(1);
            dst = dst.add(1);
        }
    }
}

// Upstream GPL export order: __ioread32_copy, __iowrite64_copy.  One assembly
// item preserves license bytes, count, and record order exactly.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol___ioread32_copy:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __ioread32_copy",
    "__export_symbol___iowrite64_copy:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __iowrite64_copy",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol___ioread32_copy:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long __ioread32_copy",
    "__export_symbol___iowrite64_copy:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long __iowrite64_copy",
    ".previous",
);

// SPDX-License-Identifier: GPL-2.0-only
//! Transcribed from lib/tests/kunit_iov_iter.c (Linux 7.3.7).
//! I/O iterator tests — kernel-backed iterator types, validating the
//! migrated iov_iter implementation end-to-end.
//!
//! Documented adaptations:
//! - __init markers on upstream test functions have no Rust analogue in
//!   this transcription context; functions are plain (established precedent).
//! - copy_to_iter/copy_from_iter upstream inline wrappers add
//!   check_copy_size over the exported cores. check_copy_size's object-size
//!   validation uses __builtin_object_size — a compile-time intrinsic with
//!   no Rust analogue; for the heap/vmalloc-backed runtime pointers used
//!   here it evaluates to -1 (unknown) in C as well, so the transcribed
//!   wrapper preserves the remaining runtime guard (bytes <= INT_MAX).
//!   CONFIG_HARDENED_USERCOPY is unset, making check_object_size a no-op.
//! - PAGE_KERNEL is arch compile-time pgprot machinery; transcribed as its
//!   evaluated x86-64 runtime value for this build configuration
//!   (PRESENT|RW|ACCESSED|DIRTY|NX = 0x8000000000000063). The protection
//!   value is harness infrastructure, not a validation target.
//! - kzalloc_objs transcribed as its __alloc_objs composition: size_mul
//!   (saturating) + kmalloc-style allocation with zeroing.

use kernel::bindings;
use kernel::prelude::*;

// ---- extern declarations for upstream-exported symbols absent from bindgen
// (established precedent: random32 prandom_warmup extern declaration) ----
unsafe extern "C" {
    fn alloc_pages_bulk(gfp: bindings::gfp_t, nr_pages: usize, pages: *mut *mut bindings::page) -> usize;
    fn vmap(pages: *mut *mut bindings::page, count: u32, flags: usize, prot: bindings::pgprot_t) -> *mut core::ffi::c_void;
    fn vunmap(addr: *const core::ffi::c_void);
    fn folio_put(folio: *mut bindings::folio);
}

const VM_MAP: usize = 0x00000004;
const VM_MAP_PUT_PAGES: usize = 0x00000200;
const PAGE_SHIFT: usize = 12; // CONFIG_PAGE_SHIFT
const PAGE_SIZE: usize = 1 << PAGE_SHIFT;

// evaluated x86-64 PAGE_KERNEL for this build configuration
const PAGE_KERNEL_VAL: u64 = 0x8000_0000_0000_0063;

fn page_kernel() -> bindings::pgprot_t {
    bindings::pgprot_t { pgprot: PAGE_KERNEL_VAL }
}

// ---- upstream inline compositions ----

/// upstream size_mul — saturating multiplication (overflow.h inline).
fn size_mul(factor1: usize, factor2: usize) -> usize {
    factor1.checked_mul(factor2).unwrap_or(usize::MAX)
}

/// upstream kzalloc_objs(P, COUNT) composition over __alloc_objs:
/// size_mul(sizeof(TYPE), COUNT) then zeroing allocation.
unsafe fn kzalloc_objs_array(obj_size: usize, count: usize) -> *mut core::ffi::c_void {
    let bytes = size_mul(obj_size, count);
    unsafe { bindings::kzalloc(bytes, bindings::GFP_KERNEL) }
}

/// upstream copy_to_iter inline wrapper — see adaptation note in header.
unsafe fn copy_to_iter(addr: *const core::ffi::c_void, bytes: usize, i: *mut bindings::iov_iter) -> usize {
    if bytes > i32::MAX as usize {
        return 0;
    }
    unsafe { bindings::_copy_to_iter(addr, bytes, i) }
}

/// upstream copy_from_iter inline wrapper — see adaptation note in header.
unsafe fn copy_from_iter(addr: *mut core::ffi::c_void, bytes: usize, i: *mut bindings::iov_iter) -> usize {
    if bytes > i32::MAX as usize {
        return 0;
    }
    unsafe { bindings::_copy_from_iter(addr, bytes, i) }
}

// ---- test harness machinery ----

/// upstream pattern() — deterministic byte pattern.
fn pattern(x: usize) -> u8 {
    (x as u8).wrapping_add((x >> 8) as u8).wrapping_add((x >> 16) as u8)
}

struct KvecTestRange {
    from: i32,
    to: i32,
}

static KVEC_TEST_RANGES: &[KvecTestRange] = &[
    KvecTestRange { from: 0x00002, to: 0x00002 },
    KvecTestRange { from: 0x00027, to: 0x03000 },
    KvecTestRange { from: 0x05193, to: 0x18794 },
    KvecTestRange { from: 0x20000, to: 0x20000 },
    KvecTestRange { from: 0x20000, to: 0x24000 },
    KvecTestRange { from: 0x24000, to: 0x27001 },
    KvecTestRange { from: 0x29000, to: 0xffffb },
    KvecTestRange { from: 0xffffd, to: 0xffffe },
    KvecTestRange { from: -1, to: -1 },
];

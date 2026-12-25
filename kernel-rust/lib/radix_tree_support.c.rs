// SPDX-License-Identifier: GPL-2.0-or-later
//! Object-verified transcription of Linux 7.3.7 `lib/radix_tree_support.c` (batch F).
//!
//! Primitive data instantiation shared by the Rust radix-tree and xarray ports.
//! Config facts: `CONFIG_SMP=y` (per-cpu base section `.data..percpu`),
//! `CONFIG_DEBUG_LOCK_ALLOC` unset and `CONFIG_PREEMPT_RT` unset, so
//! `local_lock_t` is an empty struct and `INIT_LOCAL_LOCK` contributes no bytes.
//! `struct radix_tree_preload` is therefore 16 zero bytes (nr @0, nodes @8),
//! emitted with section alignment 16 exactly as the pristine object.

use kernel::ffi::{c_uint, c_void};

/// Slab cache pointer instantiated uninitialized (`.bss`, 8 bytes), as upstream.
#[no_mangle]
pub static mut radix_tree_node_cachep: *mut c_void = core::ptr::null_mut();

/// Per-cpu preload storage: upstream `struct radix_tree_preload` is
/// `{ local_lock_t lock; unsigned nr; struct radix_tree_node *nodes; }`.
/// With the empty `local_lock_t` of this config the lock occupies no bytes;
/// the layout is nr @0, padding @4, nodes @8, size 16, and the pristine object
/// carries the variable at `.data..percpu` section alignment 16.  The
/// initializer (`INIT_LOCAL_LOCK` plus zeroed remainder) is all zero bytes.
/// Layout mirror of upstream `struct radix_tree_preload` for this config.
#[repr(C, align(16))]
pub struct RadixTreePreload {
    nr: c_uint,
    _pad: c_uint,
    nodes: *mut c_void,
}

/// Per-cpu preload storage, upstream `DEFINE_PER_CPU(struct radix_tree_preload,
/// radix_tree_preloads) = { .lock = INIT_LOCAL_LOCK(lock) }` — all zero bytes here.
#[no_mangle]
#[link_section = ".data..percpu"]
pub static mut radix_tree_preloads: RadixTreePreload = RadixTreePreload {
    nr: 0,
    _pad: 0,
    nodes: core::ptr::null_mut(),
};

// `EXPORT_PER_CPU_SYMBOL_GPL(radix_tree_preloads)` is exactly
// `EXPORT_SYMBOL_GPL` in non-sparse kernel builds: a 16-byte `.export_symbol`
// record ("GPL\0" license, NUL empty namespace, .balign 8, .quad sym) plus the
// `__ADDRESSABLE` reference in `.discard.addressable` (`aw`).
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_radix_tree_preloads:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad radix_tree_preloads",
    ".previous",
);

core::arch::global_asm!(
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    ".quad radix_tree_preloads",
    ".previous",
);

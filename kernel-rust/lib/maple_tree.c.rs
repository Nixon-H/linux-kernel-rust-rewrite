// SPDX-License-Identifier: GPL-2.0+
//! Genuine source-level Rust port of Linux 7.3.7 `lib/maple_tree.c` in the
//! active x86-64 validation configuration.
//!
//! The port is split along the upstream implementation structure:
//!
//! - `maple_tree_encoding`: exact ABI representations, node/entry encoding,
//!   slot/pivot/gap metadata helpers, RCU publication operations, and the
//!   small execution-environment primitives;
//! - `maple_tree_core`: state walking primitives, parent/metadata mutation,
//!   slab-sheaf/node allocation lifecycle, and topiary list handling;
//! - `maple_tree_write`: write-state classification and exact-fit, append,
//!   spanning, split, rebalancing, and preallocation write machinery;
//! - `maple_tree_walk`: iteration, forward/reverse find, empty-area search,
//!   and allocation-tree gap traversal;
//! - `maple_tree_api`: public `mas_*`/`mtree_*`/`mt_*` entry points,
//!   duplication, teardown, cache creation, and ordered export metadata.
//!
//! Active configuration facts: `CONFIG_DEBUG_MAPLE_TREE` and `CONFIG_BUG` are
//! unset, lockdep/prove-RCU are disabled, preemption is enabled, SMP/SLUB are
//! enabled, and `unsigned long` is 64-bit.  Warning macros therefore evaluate
//! their conditions without diagnostic externs; `BUG_ON` retains the upstream
//! impossible-condition loop form.  RCU dereferences are single-copy volatile
//! loads, x86 RCU publication is compiler ordering plus a volatile store, the
//! tree lock compiles to `_raw_spin_lock`/`_raw_spin_unlock`, and node
//! preallocation uses the exact slab-sheaf extern lifecycle.  The immutable
//! maple shape tables are emitted in `.rodata`, while `maple_tree_init` is
//! emitted in `.init.text` to preserve upstream's post-boot lifetime.
//!
//! The control flow and integer/pointer encoding are a machine-derived exact
//! source transcription, audited and repaired by hand; the execution
//! environment, object ABI assertions, section placement, and export metadata
//! are handwritten Rust.  This is a library object, not a module: upstream
//! has no module glue here and this port deliberately adds none.

#![allow(dead_code, non_camel_case_types, non_snake_case, non_upper_case_globals, unused_assignments, unused_mut, unsafe_op_in_unsafe_fn, static_mut_refs, missing_docs, clippy::all, rustdoc::missing_crate_level_docs, rustdoc::unescaped_backticks, unused, unused_parens)]

mod maple_tree_encoding;
mod maple_tree_core;
mod maple_tree_write;
mod maple_tree_walk;
mod maple_tree_api;

use maple_tree_encoding::*;

// C ABI layout facts used by the port.  These are compile-time assertions
// only; no runtime code is generated.
const _: () = assert!(core::mem::size_of::<maple_tree>() == 16);
const _: () = assert!(core::mem::align_of::<maple_tree>() == 8);
const _: () = assert!(core::mem::offset_of!(maple_tree, ma_flags) == 4);
const _: () = assert!(core::mem::offset_of!(maple_tree, ma_root) == 8);

const _: () = assert!(core::mem::size_of::<maple_node>() == 256);
const _: () = assert!(core::mem::align_of::<maple_node>() == 8);
const _: () = assert!(core::mem::size_of::<maple_copy>() == 256);
const _: () = assert!(core::mem::align_of::<maple_copy>() == 8);
const _: () = assert!(core::mem::size_of::<maple_range_64>() == 256);
const _: () = assert!(core::mem::align_of::<maple_range_64>() == 8);
const _: () = assert!(core::mem::size_of::<maple_arange_64>() == 248);
const _: () = assert!(core::mem::align_of::<maple_arange_64>() == 8);
const _: () = assert!(core::mem::size_of::<maple_topiary>() == 16);
const _: () = assert!(core::mem::size_of::<raw_spinlock>() == 4);

const _: () = assert!(core::mem::size_of::<kmem_cache_args>() == 40);
const _: () = assert!(core::mem::align_of::<kmem_cache_args>() == 8);
const _: () = assert!(core::mem::offset_of!(kmem_cache_args, align) == 0);
const _: () = assert!(core::mem::offset_of!(kmem_cache_args, useroffset) == 4);
const _: () = assert!(core::mem::offset_of!(kmem_cache_args, usersize) == 8);
const _: () = assert!(core::mem::offset_of!(kmem_cache_args, freeptr_offset) == 12);
const _: () = assert!(core::mem::offset_of!(kmem_cache_args, use_freeptr_offset) == 16);
const _: () = assert!(core::mem::offset_of!(kmem_cache_args, ctor) == 24);
const _: () = assert!(core::mem::offset_of!(kmem_cache_args, sheaf_capacity) == 32);

const _: () = assert!(core::mem::size_of::<ma_state>() == 88);
const _: () = assert!(core::mem::align_of::<ma_state>() == 8);
const _: () = assert!(core::mem::offset_of!(ma_state, tree) == 0);
const _: () = assert!(core::mem::offset_of!(ma_state, index) == 8);
const _: () = assert!(core::mem::offset_of!(ma_state, last) == 16);
const _: () = assert!(core::mem::offset_of!(ma_state, node) == 24);
const _: () = assert!(core::mem::offset_of!(ma_state, min) == 32);
const _: () = assert!(core::mem::offset_of!(ma_state, max) == 40);
const _: () = assert!(core::mem::offset_of!(ma_state, sheaf) == 48);
const _: () = assert!(core::mem::offset_of!(ma_state, alloc) == 56);
const _: () = assert!(core::mem::offset_of!(ma_state, node_request) == 64);
const _: () = assert!(core::mem::offset_of!(ma_state, status) == 72);
const _: () = assert!(core::mem::offset_of!(ma_state, depth) == 76);
const _: () = assert!(core::mem::offset_of!(ma_state, offset) == 77);
const _: () = assert!(core::mem::offset_of!(ma_state, mas_flags) == 78);
const _: () = assert!(core::mem::offset_of!(ma_state, end) == 79);
const _: () = assert!(core::mem::offset_of!(ma_state, store_type) == 80);

const _: () = assert!(core::mem::size_of::<ma_wr_state>() == 88);
const _: () = assert!(core::mem::align_of::<ma_wr_state>() == 8);
const _: () = assert!(core::mem::offset_of!(ma_wr_state, mas) == 0);
const _: () = assert!(core::mem::offset_of!(ma_wr_state, node) == 8);
const _: () = assert!(core::mem::offset_of!(ma_wr_state, r_min) == 16);
const _: () = assert!(core::mem::offset_of!(ma_wr_state, r_max) == 24);
const _: () = assert!(core::mem::offset_of!(ma_wr_state, type_0) == 32);
const _: () = assert!(core::mem::offset_of!(ma_wr_state, offset_end) == 36);
const _: () = assert!(core::mem::offset_of!(ma_wr_state, pivots) == 40);
const _: () = assert!(core::mem::offset_of!(ma_wr_state, end_piv) == 48);
const _: () = assert!(core::mem::offset_of!(ma_wr_state, slots) == 56);
const _: () = assert!(core::mem::offset_of!(ma_wr_state, entry) == 64);
const _: () = assert!(core::mem::offset_of!(ma_wr_state, content) == 72);
const _: () = assert!(core::mem::offset_of!(ma_wr_state, vacant_height) == 80);
const _: () = assert!(core::mem::offset_of!(ma_wr_state, sufficient_height) == 81);

// Upstream export order and license bytes.  All thirty-six records are
// emitted from one assembly item because separate global_asm! items do not
// reliably preserve source order in LLVM integrated-assembler output.  This
// is link metadata, not translated logic.

#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_mas_alloc_cyclic:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_alloc_cyclic",
    "__export_symbol_mas_walk:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_walk",
    "__export_symbol_mas_empty_area:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_empty_area",
    "__export_symbol_mas_empty_area_rev:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_empty_area_rev",
    "__export_symbol_mas_store:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_store",
    "__export_symbol_mas_store_gfp:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_store_gfp",
    "__export_symbol_mas_store_prealloc:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_store_prealloc",
    "__export_symbol_mas_preallocate:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_preallocate",
    "__export_symbol_mas_destroy:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_destroy",
    "__export_symbol_mas_next:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_next",
    "__export_symbol_mas_next_range:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_next_range",
    "__export_symbol_mt_next:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mt_next",
    "__export_symbol_mas_prev:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_prev",
    "__export_symbol_mas_prev_range:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_prev_range",
    "__export_symbol_mt_prev:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mt_prev",
    "__export_symbol_mas_pause:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_pause",
    "__export_symbol_mas_find:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_find",
    "__export_symbol_mas_find_range:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_find_range",
    "__export_symbol_mas_find_rev:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_find_rev",
    "__export_symbol_mas_find_range_rev:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_find_range_rev",
    "__export_symbol_mas_erase:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad mas_erase",
    "__export_symbol_mtree_load:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mtree_load",
    "__export_symbol_mtree_store_range:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mtree_store_range",
    "__export_symbol_mtree_store:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mtree_store",
    "__export_symbol_mtree_insert_range:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mtree_insert_range",
    "__export_symbol_mtree_insert:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mtree_insert",
    "__export_symbol_mtree_alloc_range:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mtree_alloc_range",
    "__export_symbol_mtree_alloc_cyclic:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mtree_alloc_cyclic",
    "__export_symbol_mtree_alloc_rrange:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mtree_alloc_rrange",
    "__export_symbol_mtree_erase:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mtree_erase",
    "__export_symbol___mt_dup:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __mt_dup",
    "__export_symbol_mtree_dup:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mtree_dup",
    "__export_symbol___mt_destroy:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad __mt_destroy",
    "__export_symbol_mtree_destroy:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mtree_destroy",
    "__export_symbol_mt_find:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mt_find",
    "__export_symbol_mt_find_after:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad mt_find_after",
    ".previous",
);

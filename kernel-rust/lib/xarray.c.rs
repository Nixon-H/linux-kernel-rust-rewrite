// SPDX-License-Identifier: GPL-2.0+
//! Genuine source-level Rust port of Linux 7.3.7 `lib/xarray.c` in the
//! active x86-64 validation configuration.
//!
//! This crate root composes the three implementation components:
//!
//! - `xarray_encoding`: entry/control-word encoding from
//!   `include/linux/xarray.h`;
//! - `xarray_xas`: node lifecycle, allocation, traversal, marks, the
//!   multi-index state machine, and the exported advanced `xas_*` API;
//! - `xarray_api`: the exported public `xa_*` API layer.
//!
//! The active configuration facts are `CONFIG_XARRAY_MULTI=y`,
//! `CONFIG_BASE_SMALL` unset (64 slots per node), `XA_DEBUG` unset,
//! `CONFIG_BUG` unset, lockdep/prove-RCU disabled, preemption enabled, and
//! 64-bit `unsigned long`.  In that configuration upstream compiles RCU
//! dereference/check forms to single-copy volatile loads, RCU publication to
//! compiler-ordered volatile stores on x86, spinlock flavours to the exact
//! `_raw_spin_*` externs, and warning macros to no diagnostic externs.  The
//! implementation preserves those composition facts directly rather than
//! routing through `rust_helper_*` wrappers.  Node allocation remains the
//! upstream radix-tree-node slab composition (`radix_tree_node_cachep` plus
//! `kmem_cache_alloc_lru_noprof`) and node destruction uses the exact
//! `call_rcu(..., radix_tree_node_rcu_free)` / direct-free split in
//! `lib/xarray.c`.
//!
//! This is a library object, not a module: upstream has no initcall or
//! module glue here, and this port deliberately adds none.  Compiler-generated
//! `.discard.addressable` records in the C oracle are dead link-discarded
//! export-macro metadata and are intentionally not reproduced.

use kernel::bindings;

mod xarray_encoding;
mod xarray_xas;
mod xarray_api;

// C ABI layout facts used by the port.  They are compile-time assertions
// only; no runtime code is generated.
const _: () = assert!(core::mem::size_of::<bindings::xarray>() == 16);
const _: () = assert!(core::mem::align_of::<bindings::xarray>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::xarray, xa_lock) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::xarray, xa_flags) == 4);
const _: () = assert!(core::mem::offset_of!(bindings::xarray, xa_head) == 8);

const _: () = assert!(core::mem::size_of::<bindings::xa_node>() == 576);
const _: () = assert!(core::mem::align_of::<bindings::xa_node>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::xa_node, shift) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::xa_node, offset) == 1);
const _: () = assert!(core::mem::offset_of!(bindings::xa_node, count) == 2);
const _: () = assert!(core::mem::offset_of!(bindings::xa_node, nr_values) == 3);
const _: () = assert!(core::mem::offset_of!(bindings::xa_node, parent) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::xa_node, array) == 16);
const _: () = assert!(core::mem::offset_of!(bindings::xa_node, __bindgen_anon_1) == 24);
const _: () = assert!(core::mem::offset_of!(bindings::xa_node, slots) == 40);
const _: () = assert!(core::mem::offset_of!(bindings::xa_node, __bindgen_anon_2) == 552);

const _: () = assert!(core::mem::size_of::<bindings::xa_state>() == 56);
const _: () = assert!(core::mem::align_of::<bindings::xa_state>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa_index) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa_shift) == 16);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa_sibs) == 17);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa_offset) == 18);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa_pad) == 19);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa_node) == 24);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa_alloc) == 32);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa_update) == 40);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa_lru) == 48);

// Upstream export order and license bytes.  All forty-one records are
// emitted from one assembly item because separate `global_asm!` items do not
// reliably preserve source order in LLVM integrated-assembler output.  This
// is link metadata, not translated logic.  The 32-bit form is retained for
// the upstream portable object even though the validated object is x86-64.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_xas_load:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad xas_load",
    "__export_symbol_xas_destroy:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad xas_destroy",
    "__export_symbol_xas_nomem:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad xas_nomem",
    "__export_symbol_xas_create_range:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad xas_create_range",
    "__export_symbol_xas_store:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad xas_store",
    "__export_symbol_xas_get_mark:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad xas_get_mark",
    "__export_symbol_xas_set_mark:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad xas_set_mark",
    "__export_symbol_xas_clear_mark:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad xas_clear_mark",
    "__export_symbol_xas_init_marks:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad xas_init_marks",
    "__export_symbol_xas_split_alloc:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad xas_split_alloc",
    "__export_symbol_xas_split:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad xas_split",
    "__export_symbol_xas_try_split_min_order:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad xas_try_split_min_order",
    "__export_symbol_xas_try_split:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad xas_try_split",
    "__export_symbol_xas_pause:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad xas_pause",
    "__export_symbol___xas_prev:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad __xas_prev",
    "__export_symbol___xas_next:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad __xas_next",
    "__export_symbol_xas_find:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad xas_find",
    "__export_symbol_xas_find_marked:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad xas_find_marked",
    "__export_symbol_xas_find_conflict:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad xas_find_conflict",
    "__export_symbol_xa_load:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad xa_load",
    "__export_symbol___xa_erase:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __xa_erase",
    "__export_symbol_xa_erase:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad xa_erase",
    "__export_symbol___xa_store:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __xa_store",
    "__export_symbol_xa_store:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad xa_store",
    "__export_symbol___xa_cmpxchg:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __xa_cmpxchg",
    "__export_symbol___xa_insert:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __xa_insert",
    "__export_symbol_xa_store_range:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad xa_store_range",
    "__export_symbol_xas_get_order:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad xas_get_order",
    "__export_symbol_xa_get_order:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad xa_get_order",
    "__export_symbol___xa_alloc:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __xa_alloc",
    "__export_symbol___xa_alloc_cyclic:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __xa_alloc_cyclic",
    "__export_symbol___xa_set_mark:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __xa_set_mark",
    "__export_symbol___xa_clear_mark:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __xa_clear_mark",
    "__export_symbol_xa_get_mark:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad xa_get_mark",
    "__export_symbol_xa_set_mark:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad xa_set_mark",
    "__export_symbol_xa_clear_mark:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad xa_clear_mark",
    "__export_symbol_xa_find:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad xa_find",
    "__export_symbol_xa_find_after:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad xa_find_after",
    "__export_symbol_xa_extract:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad xa_extract",
    "__export_symbol_xa_delete_node:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad xa_delete_node",
    "__export_symbol_xa_destroy:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad xa_destroy",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_xas_load:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long xas_load",
    "__export_symbol_xas_destroy:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long xas_destroy",
    "__export_symbol_xas_nomem:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long xas_nomem",
    "__export_symbol_xas_create_range:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long xas_create_range",
    "__export_symbol_xas_store:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long xas_store",
    "__export_symbol_xas_get_mark:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long xas_get_mark",
    "__export_symbol_xas_set_mark:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long xas_set_mark",
    "__export_symbol_xas_clear_mark:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long xas_clear_mark",
    "__export_symbol_xas_init_marks:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long xas_init_marks",
    "__export_symbol_xas_split_alloc:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long xas_split_alloc",
    "__export_symbol_xas_split:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long xas_split",
    "__export_symbol_xas_try_split_min_order:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long xas_try_split_min_order",
    "__export_symbol_xas_try_split:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long xas_try_split",
    "__export_symbol_xas_pause:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long xas_pause",
    "__export_symbol___xas_prev:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long __xas_prev",
    "__export_symbol___xas_next:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long __xas_next",
    "__export_symbol_xas_find:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long xas_find",
    "__export_symbol_xas_find_marked:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long xas_find_marked",
    "__export_symbol_xas_find_conflict:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long xas_find_conflict",
    "__export_symbol_xa_load:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long xa_load",
    "__export_symbol___xa_erase:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __xa_erase",
    "__export_symbol_xa_erase:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long xa_erase",
    "__export_symbol___xa_store:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __xa_store",
    "__export_symbol_xa_store:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long xa_store",
    "__export_symbol___xa_cmpxchg:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __xa_cmpxchg",
    "__export_symbol___xa_insert:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __xa_insert",
    "__export_symbol_xa_store_range:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long xa_store_range",
    "__export_symbol_xas_get_order:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long xas_get_order",
    "__export_symbol_xa_get_order:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long xa_get_order",
    "__export_symbol___xa_alloc:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __xa_alloc",
    "__export_symbol___xa_alloc_cyclic:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __xa_alloc_cyclic",
    "__export_symbol___xa_set_mark:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __xa_set_mark",
    "__export_symbol___xa_clear_mark:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __xa_clear_mark",
    "__export_symbol_xa_get_mark:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long xa_get_mark",
    "__export_symbol_xa_set_mark:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long xa_set_mark",
    "__export_symbol_xa_clear_mark:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long xa_clear_mark",
    "__export_symbol_xa_find:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long xa_find",
    "__export_symbol_xa_find_after:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long xa_find_after",
    "__export_symbol_xa_extract:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long xa_extract",
    "__export_symbol_xa_delete_node:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long xa_delete_node",
    "__export_symbol_xa_destroy:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long xa_destroy",
    ".previous",
);

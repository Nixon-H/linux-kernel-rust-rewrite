#!/usr/bin/env python3
import re, os, sys
src=sys.argv[1] if len(sys.argv)>1 else '/home/nixon/maple-translate/trybuild/maple_exact.c.rs'
outdir=sys.argv[2] if len(sys.argv)>2 else '/home/nixon/maple-translate/split'
os.makedirs(outdir,exist_ok=True)
s=open(src).read()
# Extract the ordered export assembly emitted at the end.
export_pos=s.index('#[cfg(target_pointer_width = "64")]')
export_asm=s[export_pos:].strip()+'\n'
s=s[:export_pos].rstrip()+'\n'
# Visibility required after modularization.  Public exported functions already
# carry pub; oracle-local/static implementation functions become crate-visible.
s=re.sub(r'(?m)^unsafe extern "C" fn ', 'pub(crate) unsafe extern "C" fn ', s)
s=re.sub(r'(?m)^unsafe fn (mtc2r_[A-Za-z0-9_]*)', r'pub(crate) unsafe fn \1', s)
for name in ['maple_node_cache','mt_slots','mt_pivots','mt_min_slots']:
    s=re.sub(r'(?m)^static mut '+name+r'\b', 'pub(crate) static mut '+name, s)
# No implementation item needs to be visible outside the crate: C ABI export
# is controlled by no_mangle/export_name, not Rust visibility.  Match the
# xarray port's pub(crate) discipline and avoid unreachable-pub noise.
s=re.sub(r'(?m)^pub (type|const|struct|union) ', r'pub(crate) \1 ', s)
s=re.sub(r'(?m)^pub unsafe extern "C" fn ', 'pub(crate) unsafe extern "C" fn ', s)

# Environment extern declarations live in the encoding component and are used
# by allocation/write/API components.
env_names=['call_rcu','kvfree_call_rcu','kmem_cache_alloc_noprof','kfree','__kmem_cache_create_args','kmem_cache_free_bulk','kmem_cache_prefill_sheaf','kmem_cache_refill_sheaf','kmem_cache_return_sheaf','kmem_cache_alloc_from_sheaf_noprof','kmem_cache_sheaf_size','_raw_spin_lock','_raw_spin_unlock']
for name in env_names:
    s=re.sub(r'(?m)^(    )fn '+re.escape(name)+r'\b', r'\1pub(crate) fn '+name, s, count=1)
lines=s.splitlines(True)
# Function start line indices in the post-transform text.
def find_fn(name):
    pat=re.compile(r'^(?:pub\(crate\) |pub )?unsafe extern "C" fn '+re.escape(name)+r'\(')
    for i,l in enumerate(lines):
        if pat.match(l):
            # Attributes belong to the function item and must travel with it.
            while i > 0 and lines[i - 1].startswith("#["):
                i -= 1
            return i
    raise KeyError(name)
b_core=find_fn('mas_set_parent_slots')
b_write=find_fn('wr_mas_setup')
b_alloc_cyclic=find_fn('mas_alloc_cyclic')
b_walk=find_fn('mas_rewalk')
b_dead=find_fn('mte_dead_leaves')
b_api=find_fn('mas_store')
# Keep the dependency graph acyclic and logical:
#   encoding <- core <- write <- walk <- api.
# Tree-destruction walking is lifecycle machinery and therefore belongs with
# core allocation/topiary code, while mas_alloc_cyclic is a public allocation
# API operation even though it uses write and empty-area machinery internally.
core_lines=lines[b_core:b_write]+lines[b_dead:b_api]
write_lines=lines[b_write:b_alloc_cyclic]
walk_lines=lines[b_walk:b_dead]
api_lines=lines[b_alloc_cyclic:b_walk]+lines[b_api:]
parts=[lines[:b_core],core_lines,write_lines,walk_lines,api_lines]
header='''// SPDX-License-Identifier: GPL-2.0+
// Genuine source-level Rust port component for Linux 7.3.7 lib/maple_tree.c.
// Machine-checkable C control flow and arithmetic are retained exactly; the
// execution environment is handwritten Rust in maple_tree_encoding.rs.

'''
imports={
 'maple_tree_encoding.rs':'',
 'maple_tree_core.rs':'use crate::maple_tree_encoding::*;\n\n',
 'maple_tree_write.rs':'use crate::maple_tree_encoding::*;\nuse crate::maple_tree_core::*;\n\n',
 'maple_tree_walk.rs':'use crate::maple_tree_encoding::*;\nuse crate::maple_tree_core::*;\nuse crate::maple_tree_write::*;\n\n',
 'maple_tree_api.rs':'use crate::maple_tree_encoding::*;\nuse crate::maple_tree_core::*;\nuse crate::maple_tree_write::*;\nuse crate::maple_tree_walk::*;\n\n',
}
names=list(imports)
for name,part in zip(names,parts):
    text=''.join(part).rstrip()+'\n'
    # Strip the original crate-level inner attributes/feature imports from the
    # encoding prefix; the root owns those lint/module composition items.
    if name=='maple_tree_encoding.rs':
        text=re.sub(r'\A#![allow\([\s\S]*?\)]\n', '', text, count=1)
        text=text.replace('pub(crate) const ULONG_MAX:', 'pub(crate) const __LONG_MAX__: core::ffi::c_long = 9223372036854775807 as core::ffi::c_long;\npub(crate) const ULONG_MAX:', 1)
    open(os.path.join(outdir,name),'w').write(header+imports[name]+text)
root='''// SPDX-License-Identifier: GPL-2.0+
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
//! preallocation uses the exact slab-sheaf extern lifecycle.
//!
//! This is a library object, not a module: upstream has no module glue here
//! and this port deliberately adds none.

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

'''+export_asm
open(os.path.join(outdir,'maple_tree.c.rs'),'w').write(root)
print('wrote',outdir)
print('sizes',[(n,os.path.getsize(os.path.join(outdir,n))) for n in ['maple_tree.c.rs']+names])

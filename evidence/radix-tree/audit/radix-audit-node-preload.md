# Audit: lib/radix-tree.c helpers / node alloc-free / preload
## Linux 7.3.7 C vs foreign Rust + Helper C

Verdict: **FAIL – do not merge.**  
On a default 64-bit x86_64 build many functions are
textually equivalent, but RCU/tag accesses, config
hard-coding, a missing per-cpu export, and conditional
header-constant errors break exact 1:1 semantics for
valid inputs.  No compilation / runtime validation was
performed; header values not in the chunk are marked
uncertain.

Correct on default config, for reference:
`__radix_tree_preload` lock/unlock order and
`-ENOMEM`-unlocked / `0`-locked contract,
`radix_tree_maybe_preload`, preload push/pop order in
`radix_tree_node_alloc`, `radix_tree_find_next_bit`
logic, `shift_maxindex/node_maxindex/next_index`
wrapping, `root_gfp_mask` zone-mask construction,
`entry_to_node/node_to_entry` masking.

## BLOCKER

### B1. RCU dereference / assign are not RCU
Upstream: `rcu_dereference_raw(slot)` = `READ_ONCE` +
barrier, `rcu_assign_pointer` = `smp_store_release`.

Rust:
```rust
fn rcu_dereference_raw(p:*mut c_void)->*mut c_void{p}
let entry = rcu_dereference_raw((*parent).slots[offset]);
unsafe fn rcu_assign_pointer_slot(slot,v){write_volatile(slot,v)}
```
Argument is already loaded by a plain read; no volatile,
acquire, or barrier.  `write_volatile` has no release
barrier.

Counterexample: writer publishes a new node:
`node->shift=6; node->count=1; rcu_assign_pointer(slot,node)`.
On ARM64 reader can see slot before `shift/count`.
Reader in `rt_descend` computes `(index>>garbage_shift)&63`,
OOB/wrong descend.  Reader loop: slot changed A->B by
writer, LLVM may hoist the plain load in Rust (data-race
UB: plain read vs volatile write), sees A forever /
use-after-free after grace period. Upstream loads B.

### B2. `EXPORT_PER_CPU_SYMBOL_GPL(radix_tree_preloads)` dropped
Upstream chunk exports it.  Neither Rust nor Helper C
reproduces it; Helper C defines the per-cpu variable
without export.

Counterexample: GPL module using inline
`radix_tree_preload_end()` from `radix-tree.h`, which
accesses `radix_tree_preloads.lock`. Upstream: modpost
resolves exported per-cpu symbol. Migration: undefined /
non-exported symbol, module link fails.

### B3. Hard-coded arch/config constants
```rust
MAP_SHIFT=6; BITS_PER_LONG=64; TAG_LONGS=1;
MAX_PATH=(64+5)/6; // 32-bit should be 6
write_bytes(slots,0,64)
tags[tag][0] only; *arr=!0usize only
1usize << (offset%64)
```
Upstream: `XA_CHUNK_SHIFT` (`CONFIG_BASE_SMALL?4:6`),
`BITS_PER_LONG`, `TAG_LONGS=DIV_ROUND_UP(MAP_SIZE,BITS_PER_LONG)`,
`sizeof(slots)`, `bitmap_fill`.

Counterexamples:
* 32-bit, tag bit 63 set: `tags[0]=0,tags[1]=1<<31`.
  Upstream `any_tag_set=1`, `find_next_bit=63`.
  Rust `any_tag_set=false`, `all_tag_set` leaves word1=0,
  `tag_set(63)`: `1usize(32b)<<63` panics/UB.
* `CONFIG_BASE_SMALL`, `MAP_SIZE=16`, slots[16]:
  Rust `node_rcu_free` writes 64 pointers (512B) into
  128B array, overwriting tags/list and next slab object.
  `all_tag_set` sets bits 16-63, violating “tail bits zero”;
  `find_next_bit` can return 63, `descend` accesses `slots[63]` OOB.

Works only on 64-bit, `MAP_SHIFT=6`.

### B4. Root tag / IDR constants – conditional BLOCKER, unverified in chunk
Rust: `ROOT_TAG_SHIFT=___GFP_LAST_BIT`, `ROOT_IS_IDR=4`,
hard-coded literals, not bindings macros.

Uncertainty: headers not in chunk.  My memory of
7.3.7 `radix-tree.h` is
`ROOT_TAG_SHIFT=(__GFP_BITS_SHIFT+XA_MAX_MARKS)` and
`ROOT_IS_IDR` defined via `XA_FLAGS_MARK`/bit macro,
not necessarily `___GFP_LAST_BIT`/`4`.  If so:

Counterexample: `root_tag_set(root,0)` upstream sets
bit 27 (typical), Rust bit 24. `root_tag_get` upstream
checks 27, Rust 24 → false negative.
`root_tags_get`: upstream `flags>>27`, Rust `>>24`
returns GFP bits as tags. `root_tag_clear_all` upstream
preserves bits <27, Rust <24.
`is_idr`: IDR root with upstream IDR bit → Rust false;
normal root with bit2 (`__GFP_DMA32`) set → Rust true.

Must be verified against the actual header; as written
it is at best a portability trap, at worst wrong on
default config.

## MAJOR

### M1. Tag bitops are plain Rust accesses
`tag_set_bit/tag_clear_bit/tag_get_bit`, `rt_find_next_bit`
use `*w|=…`, `*arr>>…` – no volatile/atomic, hard-coded 64.
Upstream `__set_bit/__clear_bit/test_bit` are volatile
bitops.  Lockless `radix_tree_next_tag` reader can have
the load hoisted/cached; concurrent RMW is Rust data-race
UB.  Counterexample: writer sets bit5, reader loops
`tag_get` – Rust may never observe it.

### M2. `root_tag_get` return type changed
Upstream: `int`, returns `1<<(tag+ROOT_TAG_SHIFT)`.
Rust: `bool`, returns `true=1`.

Counterexample: tag0 set, upstream returns e.g. `1<<24`,
Rust `1`.  Truthiness-only callers unaffected; any caller
returning/comparing the int bitmask is wrong.
`tag_get/any_tag_set` bool vs int 0/1 is numerically ok.

### M3. `xa_is_node_rt` – conditional MAJOR, unverified
```rust
rt_is_internal(entry) && entry>4096
```
Upstream `xa_is_node` in `xarray.h` is, to my memory,
magnitude-only against `XA_NODE_MAX_SIZE`
(`(1<<XA_CHUNK_SHIFT)*sizeof(void*)`=512 default, 128
BASE_SMALL), not literal 4096, and does not require the
internal bit for raw pointers.

Counterexample (if memory correct): tagged node at
`0x802` (>512,<4096): upstream true, Rust false –
traversal treats node as leaf. Raw node `0x10000`:
upstream true, Rust false.  Hard-coding 4096 also breaks
non-default `PAGE_SIZE/XA_CHUNK_SHIFT`.  Mark uncertain;
extra internal check is harmless for tagged slot entries.

### M4. Function pointers through `void*` in Helper C
`rust_helper_rt_call_rcu(head,void*func)`,
`create_node_cachep(void*ctor)`,
`cpuhp_setup_state_nocalls(...,void*,void*)` cast
data-pointer ↔ function-pointer.

Counterexample: `CONFIG_CFI_CLANG` – CFI type check at
`call_rcu` can fail/panic for a Rust fn cast through
`void*`; provenance/size assumptions are
implementation-defined.  Works on plain x86_64 non-CFI.

### M5. Creating Rust references to shared/RCU memory
e.g. `&mut (*node).__bindgen_anon_1.callback_head` in
`radix_tree_node_free`, `&(*node).tags` in
`node_rcu_free`.  This asserts uniqueness while RCU
readers may still access the node – Rust aliasing UB,
compiler may cache/reorder slot/tag accesses.
Use `addr_of_mut!` raw pointers instead.

## MINOR

### m1. `radix_tree_node_alloc` kmemleak call moved
Upstream: alloc success `goto out` – no
`kmemleak_update_trace`; preload-pop path calls it
(unconditionally, NULL is no-op in kmemleak).
Rust: calls it whenever `ret!=NULL`, including fresh
`kmem_cache_alloc_nowarn` success; skips NULL case.

Counterexample: fresh alloc – upstream trace unchanged,
Rust overwrites trace with node_alloc+helper stack.
Debug-only, but not exact.

### m2. BUG/WARN location fidelity lost via Helper C
`rust_helper_rt_bug(){BUG();}`,
`rust_helper_rt_warn_on_once(){WARN_ON_ONCE(1);}`
report Helper C file/line, not `lib/radix-tree.c`
`BUG_ON`/`WARN_ON_ONCE` site; kmemleak/local_lock
traces gain a helper frame.  Once-semantics are
preserved given Rust’s guard in `radix_tree_preload`.

### m3. Metadata / claims
Upstream copyright block dropped (SPDX only).
Rust header claims “exact transcription, no C fallback”
while Helper C provides data/slab/RCU primitives and
the deviations above exist.

### m4. Invalid-input divergences (valid inputs ok)
`shift_maxindex(≥64)`, tag offset/tag OOB: C UB,
Rust panics (debug) / wrapping shift (release).
`get_slot_offset` `offset_from` requires same allocation.

## Helper C assessment

Correct primitives: `preload_this_cpu`,
`preload_per_cpu`, `local_lock/unlock_preloads`,
`kmem_cache_alloc`, `kmem_cache_alloc_nowarn`
(`|__GFP_NOWARN` inside helper = upstream),
`kmem_cache_free`, `in_interrupt` (bool normalised),
`kmemleak_update_trace`, `node_container_of_rcu`,
`init_list_head_private`, `list_empty_private`,
`create_node_cachep` (name/size/`SLAB_PANIC|SLAB_RECLAIM_ACCOUNT`
correct, ctor cast M4, caller must pass real ctor –
not in chunk, not counted), `cpuhp_setup_state_nocalls`
cast correct, unused here.
Data: `radix_tree_node_cachep` ✓,
`DEFINE_PER_CPU(...)= {.lock=INIT_LOCAL_LOCK(lock)}` ✓,
**missing `EXPORT_PER_CPU_SYMBOL_GPL` – B2**.

Unverified, chunk-boundary: Rust calls
`bindings::rt_*` / `xa_gfpflags_allow_blocking`, Helper
defines `rust_helper_rt_*`.  If `bindings.rs` does not
use `#[link_name="rust_helper_rt_…"]`, link fails;
if it does, ok.  Cannot validate from chunk.
Similarly `xa_gfpflags_allow_blocking` logic not shown.

## Verdict

**FAIL.**  B1 (RCU), B2 (export), B3 (config/width)
are definite on valid inputs; B4/M3 are conditional
BLOCKER/MAJOR pending header verification.  Fix RCU
with proper acquire/release helpers, use bindings
macros for all config constants and loop over
`TAG_LONGS` with `bitmap_fill` semantics, restore the
per-cpu export, restore `root_tag_get` int semantics,
and correct the kmemleak path before re-audit.
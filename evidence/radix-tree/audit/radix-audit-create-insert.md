# Adversarial 1:1 audit — `lib/radix-tree.c` region
`load_root, extend, shrink, delete_node, __radix_tree_create,
radix_tree_free_nodes, insert_entries, radix_tree_insert` + Helper C

Static inspection only of the supplied chunk. No compilation, no
execution, no inspection of unseen `bindings`, macro definitions,
`radix_tree_node_alloc/free`, `radix_tree_init`, lookup functions.
Chunk-boundary absence is not reported. Correctness below is
conditional on unseen bindings where marked **UNVERIFIED**.

## Verdict: FAIL — not a strict 1:1 replacement as-is

Core algorithm token-for-token matches C for ordinary valid
page-cache/IDR inputs *iff* unseen bindings implement masks,
constants, layout and RCU primitives exactly. Confirmed defects in
exports, RCU loads, aliasing, BUG/WARN helpers and per-cpu export
break strict equivalence.

---

## BLOCKER

### B1. `radix_tree_insert` export duplication / wrong export type
C: `EXPORT_SYMBOL(radix_tree_insert);` — one non-GPL ksymtab entry.

Rust visible:
```rust
#[export]
pub unsafe extern "C" fn radix_tree_insert(...) -> c_int { ... }
kernel::export_c_symbol!(radix_tree_insert);
```
Upstream kernel-Rust `#[export]` proc-macro already emits
`#[no_mangle]` + a `__export_symbol_radix_tree_insert` ksymtab
entry; `export_c_symbol!` emits the same. **UNVERIFIED:** macro
definition not in chunk.

Concrete: build vmlinux as-is → duplicate
`__export_symbol_radix_tree_insert`/`.export_symbol.radix_tree_insert`
definition/link error if both expand as upstream. Even if
`#[export]` is only `no_mangle`, kernel-Rust `export_c_symbol!`
is GPL-only, unlike C `EXPORT_SYMBOL`.
Counterexample: non-GPL module calling `radix_tree_insert`
(upstream loads) → `Unknown symbol`/GPL-only failure in Rust.

### B2. Missing per-cpu export in Helper C
Helper defines, with no export in the visible file:
```c
DEFINE_PER_CPU(struct radix_tree_preload, radix_tree_preloads) = {
    .lock = INIT_LOCAL_LOCK(lock),
};
```
Upstream has `EXPORT_PER_CPU_SYMBOL_GPL(radix_tree_preloads);`
required by header inline `radix_tree_preload_end()` compiled
into modules.

Concrete: module using `radix_tree_preload_end()` → undefined
per-cpu symbol at modpost/load. Built-in-only build masks it.
**MAJOR for modules, BLOCKER for module builds.**

---

## MAJOR

### M1. RCU dereference is a plain load, not `READ_ONCE`
All sites pass the *value*, callee cannot do `READ_ONCE` on the
location:
```rust
rcu_dereference_raw((*root).xa_head)          // load_root, extend, shrink, delete_node, create
rcu_dereference_raw((*node).slots[0])         // shrink
rcu_dereference_raw((*child).slots[offset])   // free_nodes
```
C `rcu_dereference_raw(p)` is `READ_ONCE(p)`: single-copy,
non-cacheable, data-race-free, not hoistable.

Rust plain `(*ptr).field` load concurrent with writer's
`rcu_assign_pointer` atomic store is a data race = UB.
Compiler may cache/hoist across retry loops with no opaque call.

Concrete: RCU lookup (outside chunk) inlines `load_root` in a
retry-on-`RADIX_TREE_RETRY` loop; writer in `extend` publishes
new root via `rcu_assign_pointer`. C reloads each retry.
Rust may reuse cached freed root pointer → UAF/infinite retry.
Writer paths in-chunk have opaque calls masking this in
practice; formal semantics diverge. `rcu_assign_pointer_slot(&mut …)`
by contrast *can* be correct — **UNVERIFIED** that binding uses
release/`WRITE_ONCE`, not plain store. If plain, publish in
`extend/create/insert_entries` can be reordered before
`slots[0]/parent/tags/count` initialization → reader sees
uninitialized node. C barrier prevents this.

### M2. `&mut` references to shared `__rcu` locations
```rust
&mut (*root).xa_head                    // extend, create initial slot
&mut (*node).slots[offset as usize]     // create loop
rcu_assign_pointer_slot(&mut (*root).xa_head, entry)
```
Forming `&mut` asserts exclusivity under Stacked/Tree Borrows
while concurrent RCU readers access the same location via raw
pointers. C has no such assertion. UB, compiler may assume no
concurrent access and reorder/cache.

Correct form is `addr_of_mut!` raw pointer without reference.
Locals `&mut child/node/slot/maxindex` are fine.

### M3. `BUG_ON` fall-through not encoded in visible Rust
```rust
if rt_is_internal(item) { bindings::rt_bug(); }   // insert
if shift > BITS_PER_LONG as c_uint { bindings::rt_bug(); } // extend
if tag0 || tag1 || tag2 { bindings::rt_bug(); }   // insert tags
```
C `BUG_ON` panics/traps, never falls through. Visible Rust
falls through if `rt_bug` returns `()`.

Concrete: `radix_tree_insert(root,0,(void*)2)` internal item.
C: panic, no insertion. Rust with `fn rt_bug()` binding:
proceeds, `insert_entries` stores `2` in slot, `count++`,
returns 0 → corrupted tree, later lookup derefs node `0`.

Helper C `__noreturn … { BUG(); }` panics under `CONFIG_BUG=y`,
so runtime fall-through is dead there; correctness depends
entirely on **UNVERIFIED** binding being `-> !` and matching
`CONFIG_BUG=n` semantics. Visible code does not enforce it.
Combined `||` tag check also short-circuits `tag_get_bit`
(pure reads, no observable effect if panic; divergence only
if `rt_bug` returns).

### M4. Integer overflow / `shift_maxindex` for huge indices
`extend`: `while index > shift_maxindex(maxshift) maxshift+=6;`
`shift_maxindex(s)` in C is `(1UL<<(s+6))-1` (or equivalent) —
UB for `s+6>=64`. Rust binding **UNVERIFIED**: Rust `<<`
panics with overflow-checks, masks shift in release.
`maxshift+=6`, `shift+=6`, `(maxshift+6) as c_int`,
`create: shift-=6` are plain Rust arithmetic: debug panic vs
C unsigned wrap.

Concrete: `index = ULONG_MAX` or `>2^60`. C: UB/masked shift,
hang/wrap (x86). Rust: panic (overflow-checks) or masked
hang — different failure, different message. For practical
IDR (`<2^31`) and page-cache indices, shifts ≤60, no overflow.
Strict all-`unsigned long` equivalence fails.

Widths otherwise match platform: `c_ulong`=`unsigned long`,
`c_uint`=`unsigned int`, `c_int`=`int`, return cast
`(maxshift+6) as c_int` matches C two's-complement conversion
for valid small values. `count/nr_values` use `wrapping_add/sub`
— correct vs C unsigned wrap, avoids debug panic.

### M5. Layout/binding assumptions — critical, unverified
Chunk correctness depends entirely on unseen bindings:
`bindings::xa_node` layout (`shift:u8, offset:u8, count:u32,
nr_values, parent, slots[64], tags, private_list, rcu_head`)
must be byte-identical to C `struct radix_tree_node`, and
`bindings::xarray` (`xa_head,xa_flags,xa_lock`) to
`struct radix_tree_root`, because Helper C accesses
`private_list/rcu_head` via C struct on same memory and slab
ctor/`kmem_cache_create(sizeof(...))` uses C size.

Also unverified: `rt_is_internal/xa_is_node_rt` = `&3==2`,
`xa_is_value_rt` = `&1==1`, `entry_to_node` = `&~2`,
`node_to_entry` = `|2`, `xa_retry_entry()` = `(void*)2`,
`node_maxindex/shift_maxindex`, `rt_descend` (shift/mask/RCU
load), `get_slot_offset`, `tag_set/clear/get_bit`,
`all_tag_set`, `root_tag_*`, `root_gfp_mask`, `is_idr`,
`radix_tree_node_alloc` zeroing/tags/slots, `node_free`.

Concrete failure if any differ: `xa_retry_entry()==4`
(`XA_ZERO_ENTRY`) → `shrink` sets `slots[0]=4`, RCU walker
treats as user pointer `4` → crash; C sets `2`, walker retries.
Cannot PASS without inspecting bindings. Not counted as
confirmed defect.

---

## MINOR

### m1. `WARN_ON_ONCE` helper shares one static across all sites
Helper C:
```c
void rust_helper_rt_warn_on_once(void){ WARN_ON_ONCE(1); }
```
Rust: `if rt_list_empty_private(n)==0 { rt_warn_on_once(); }`

C: per-callsite static in `shrink/delete_node/free_nodes`.
Rust: single static in helper.

Concrete: `shrink` warns on non-empty `private_list`, then
`delete_node` warns on another node. C warns twice; Rust
suppresses second. Location also reports helper file, not
`lib/radix-tree.c`. Diagnostic only, no tree corruption.
Condition evaluation itself is correct (`list_empty==0`).

### m2. BUG/WARN/kmemleak location & trace loss
`rt_bug` helper `BUG()` reports helper file/line, no
`BUG_ON(condition)` string. `kmemleak_update_trace` via helper
adds a frame, changing recorded trace. Lockdep IPs for
`local_lock/unlock` helpers similarly move. Functional
tree semantics unchanged.

### m3. Invalid-input divergences (valid inputs unaffected)
- `delete_node(root,NULL)`: C derefs `node->count` → crash.
  Rust `while !node.is_null()` returns `false`, masking bug.
- Bounds-checked `slots[offset]`: corrupt `offset>=64`
  (`delete_node` parent slot, `create` descend offset,
  `free_nodes`) → Rust panic vs C OOB write/read.
- Corrupt `shift<6` in `create`: `shift-=6` debug panic vs
  C wrap. Valid trees: shifts are multiples of 6, offsets <64.

Added null guards in `extend` (`!entry.is_null() && …`) and
`shrink` (`node.is_null() || …`) are redundant if helpers
mask null correctly (`0&3!=2`, `0&1==0`) — same outcome.

### m4. Function pointers through `void*` in helpers
`call_rcu`, `create_node_cachep(ctor)`, `cpuhp_setup…(startup,teardown)`
cast `void*`↔fn-ptr. Works on generic Linux (fn ptr = data ptr
size), ISO-C/Rust portability UB. `cpuhp` helper otherwise
exact: `(enum cpuhp_state)state`, name, casts.

### m5. Performance-only
`likely()` dropped in `load_root`; `radix_tree_shrink` C
`static inline` not marked inline in Rust. No semantic effect.

---

## Confirmed faithful (valid inputs, assuming M5 bindings)

- **load_root:** store `*nodep`, internal check, `node_maxindex`,
  return `shift+6` else `maxindex=0,return 0`. Exact.
- **extend:** `maxshift` loop, null-entry goto-out returning
  `maxshift+6`, alloc args `(gfp,NULL,root,shift,0,1,0)`,
  IDR `all_tag_set`/`tag_clear(0)`/`root_tag_set` vs non-IDR
  propagate root tags to slot 0, `BUG_ON(shift>64)` order,
  parent fixup vs `nr_values=1` for value entry, plain
  `slots[0]=entry`, `node_to_entry`, RCU publish, `shift+=6`.
  Rust `loop{…; if shift>maxshift break}` ≡ C
  `do{…}while(shift<=maxshift)`. Trace `shift=0,index=100`:
  both allocate shifts 0,6, return 12.
- **shrink:** reload root each iteration, `count!=1` break,
  `slots[0]` null break, `!shift && is_idr` break, clear
  child parent, plain `root->xa_head=child`, IDR-free root
  clear iff `!tag_get(node,IDR_FREE,0)`, `count=0`,
  `slots[0]=RETRY` iff child non-internal, warn, free,
  `shrunk=true`, loop. Order exact.
- **delete_node:** `count!=0` → if root node,
  `deleted = shrink(root) || deleted` — shrink always called
  (left operand first), ≡ C `deleted |= shrink(root)`;
  else clear parent slot/`count--` or root tags+`xa_head=NULL`,
  warn, free, `deleted=true`, `node=parent`. Exact for non-null.
- **__radix_tree_create:** `gfp` before `load_root`,
  `max>maxindex` → `extend`, reload child, `shift-=6` loop,
  alloc `(gfp,node,root,shift,offset,0,0)` on null child,
  RCU publish before `parent count++`, break on non-internal
  child, `descend` → `slot=&slots[offset]`, `nodep/slotp`
  null-checked stores. `-ENOMEM` early return leaves
  `*nodep/*slotp` untouched, partially linked tree — both.
- **free_nodes:** `child=entry_to_node(node)`, descend on
  `xa_is_node && shift!=0` with `offset=0`, else `offset++`,
  inner `offset==64` climb via `offset=child->offset+1`,
  `child=parent`, warn, free, return iff `old==entry_to_node(node)`.
  Exact.
- **insert_entries/insert:** `*slot!=NULL → -EEXIST`, RCU
  assign, `count++/nr_values++` iff value, return 1;
  `create` error → return, `insert_entries<0` → return,
  tag/root-tag BUG checks, return 0. Exact modulo M3.

## Helper C fidelity (other than m1,m2,B2,M4-fnptr)

Correct: `radix_tree_node_cachep` definition;
`DEFINE_PER_CPU … INIT_LOCAL_LOCK(lock)` initializer;
`this_cpu_ptr`/`per_cpu` preload accessors;
`local_lock/unlock(&radix_tree_preloads.lock)` idiom;
`kmem_cache_alloc[_nowarn]` (`|__GFP_NOWARN`), `free`;
`call_rcu`, `in_interrupt`, `kmemleak_update_trace` call;
`container_of(rcu_head)`, `INIT_LIST_HEAD/list_empty(private_list)`;
`kmem_cache_create("radix_tree_node",sizeof,0,SLAB_PANIC|SLAB_RECLAIM_ACCOUNT,ctor)`;
`cpuhp_setup_state_nocalls` pass-through. Helpers lack
`__init` — safe (init may call non-init), retains text only.

**Final verdict: BLOCKED.** Fix B1/B2, make RCU loads
`READ_ONCE` by location, replace `&mut` shared references with
raw pointers, encode `rt_bug` noreturn correctly, and verify
all M5 bindings/layout before claiming 1:1 equivalence.
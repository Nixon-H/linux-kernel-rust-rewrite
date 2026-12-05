# Adversarial 1:1 Audit — `lib/radix-tree.c` lookup/replace/tag/iterator

**Scope:** `__radix_tree_lookup`, `radix_tree_lookup_slot`,
`radix_tree_lookup`, `replace_slot`, `node_tag_get`,
`calculate_count`, `__radix_tree_replace`,
`radix_tree_replace_slot`, `radix_tree_iter_replace`,
`node_tag_set`, `radix_tree_tag_set`, `node_tag_clear`,
`radix_tree_tag_clear`, `radix_tree_iter_tag_clear`,
`radix_tree_tag_get`, `set_iter_tags`,
`radix_tree_iter_resume`, `radix_tree_next_chunk`, plus Helper C.
Static comparison only. No compile/run validation was performed.
Helpers not in the visible material (`rt_is_internal`,
`entry_to_node`, `rt_descend`, `radix_tree_load_root`,
`tag_get_bit/set_bit/clear_bit`, `any_tag_set`, `root_tag_*`,
`is_idr`, `xa_is_value_rt`, `rcu_dereference_raw`,
`rcu_assign_pointer_slot`, `delete_node`, `rt_find_next_bit`,
`node_maxindex`, `iter_offset`, `IDR_FREE`, `RADIX_TREE_*`,
`BITS_PER_LONG`, `#[export]`/`export_c_symbol!` definitions,
`rt_bug` Rust declaration) are **uncertain** — assumed to match
their C macros only where the visible call site is correct.
Trailing `#[export]` at the chunk end is a boundary artifact
and is not reported, per instructions.

## Verdict: FAIL — not 1:1

One BLOCKER in `radix_tree_next_chunk` corrupts iteration for
valid trees with final node `shift>0`. One MAJOR portability
defect in `set_iter_tags`. One MAJOR (uncertain) export
inconsistency. Helper diagnostic macros lose location/per-site
semantics (MINOR in this region).

---

## BLOCKER

### B1. `radix_tree_next_chunk`: descend offset discarded, recomputed as `index & MAP_MASK`

C (final node `node`, slot `offset` from `radix_tree_descend`,
possibly updated by hole search):
```c
iter->index = (index &~ node_maxindex(node)) | (offset << node->shift);
iter->next_index = (index | node_maxindex(node)) + 1;
iter->node = node;
if (flags & RADIX_TREE_ITER_TAGGED)
    set_iter_tags(iter, node, offset, tag);
return node->slots + offset;
```
Rust declares `offset` *inside* the inner loop, loses it on
`break`, and recomputes:
```rust
unsafe fn iter_offset_u32(_node, index) -> c_ulong { index & RADIX_TREE_MAP_MASK }
unsafe fn iter_offset_final(index, _node) -> c_ulong { index & RADIX_TREE_MAP_MASK }
(*iter).index = (index & !node_maxindex(node)) | iter_offset_u32(node, index);
set_iter_tags(iter, node, iter_offset_final(index, node) as c_uint, tag);
return (*node).slots.as_mut_ptr().add(((*iter).index & RADIX_TREE_MAP_MASK) as usize);
```
Both helpers ignore `node->shift`. For `shift==0` this
accidentally equals `offset`. For `shift>0` it is wrong in
all three uses.

**Counterexample (untagged):** root internal node `N`,
`shift=6`, `node_maxindex=4095`, `N->slots[5]=P` (non-internal
value/leaf entry), `N->slots[0]=NULL`, `iter.next_index=320`,
`flags=0`.
- C: `offset=5`, `iter->index=320`, return `&N->slots[5]` → `P`.
- Rust: `iter_offset=320&63=0`, `iter->index=0`, return
  `&N->slots[0]` → `NULL`. Caller misses `P`; `iter_resume`
  (`index+1`) and `iter_replace`/`iter_tag_clear` using this
  state operate on the wrong slot/index. `iter_replace` would
  read old value from `slots[0]`, adjust `N->count/nr_values`,
  and write the new item to `slots[0]` — tree corruption.

**Counterexample (tagged):** same tree, `index=321`,
`offset=5`, tags bits 5,6 set, `flags=TAGGED`.
- C: `set_iter_tags(...,5,...)`, tags aligned to slot 5, return `slots+5`.
- Rust: offset `321&63=1`, tags aligned to slot 1, return `slots+1`.

**Counterexample (RCU RETRY):** concurrent writer leaves
`N->slots[5]=RADIX_TREE_RETRY`, reader `index=320`.
- C: `break`, return `slots+5` containing RETRY; caller restarts.
- Rust: return `slots+0` containing NULL; RETRY is missed,
  restart semantics lost under RCU race. Valid RCU input.

Fix: hoist `offset` outside the inner loop and use it directly
for `iter->index` (shifted), `set_iter_tags`, and return slot,
exactly as C.

All other `next_chunk` logic — initial `root_tag_get` check,
`!index && iter->index` overflow check, `restart:` reload,
`index>maxindex`, `!child`, single-slot case
(`next_index=maxindex+1` wrapping, `tags=1`, `node=NULL`,
`&root->xa_head`), hole detection ternary, `CONTIG` return,
tagged `find_next_bit(offset+1)`, untagged pre-increment scan
(`++offset<MAP_SIZE`, no OOB read at `MAP_SIZE`),
`index&=~max; index+=offset<<shift; if(!index) return`,
`offset==MAP_SIZE → restart`, `!child → restart`,
`child==RETRY → break`, loop condition
`node->shift && is_internal(child)` — matches C in order,
wrapping arithmetic (`wrapping_add` ≡ C `unsigned long` wrap),
and restart behaviour.

## MAJOR

### M1. `set_iter_tags`: hardcoded `64` instead of `BITS_PER_LONG`

C: `tag_long=offset/BITS_PER_LONG; tag_bit=offset%BITS_PER_LONG;`
shift by `BITS_PER_LONG-tag_bit`, clip with
`__radix_tree_iter_add(iter,BITS_PER_LONG)`.
Rust: `offset/64`, `offset%64`, `64-tag_bit`, but
`BITS_PER_LONG` for the add — inconsistent.

**Counterexample (32-bit):** `BITS_PER_LONG=32`,
`RADIX_TREE_TAG_LONGS=2`, `offset=40`.
- C: `tag_long=1, tag_bit=8`, `tags=tags[tag][1]>>8`, no clip.
- Rust: `tag_long=0, tag_bit=40`, shift of a 32-bit word by
  40 (panic with overflow checks / masked wrong shift in
  release), spurious `tags[1]<<24`, spurious clip
  `next_index=index+32`.

On 64-bit (`BITS_PER_LONG=64`, `TAG_LONGS=1`) this is
equivalent. Severity is MAJOR for portable C semantics,
no-op on 64-bit-only builds — platform support for Rust
32-bit is uncertain from the visible material.

### M2. `__radix_tree_lookup`: missing `#[export]` (uncertain)

Every other `extern "C"` function in the region has
`#[export]`; exported ones also have
`kernel::export_c_symbol!`, matching C `EXPORT_SYMBOL`
presence exactly:
`lookup_slot, lookup, replace_slot, tag_set, tag_clear,
tag_get, iter_resume, next_chunk` — all present;
`__radix_tree_replace, iter_replace, iter_tag_clear` —
`#[export]` only, matching C non-export. `__radix_tree_lookup`
alone has neither.

If `#[export]` provides `#[no_mangle]` (kernel Rust
convention, not defined in visible material), the Rust
symbol is mangled and C built-in callers expecting
`__radix_tree_lookup` fail to link — BLOCKER. If
`extern "C" pub` alone suffices in this codebase, no defect.
Marked MAJOR with uncertainty; the inconsistency itself is
visible evidence. Chunk-boundary truncation cannot be ruled out.

## MINOR

### m1. Helper `rust_helper_rt_warn_on_once`: `WARN_ON_ONCE(1)`

C `WARN_ON_ONCE(cond)` in `__radix_tree_replace` has a
per-site static `__warned` and reports `lib/radix-tree.c`
file/line. Helper calls `WARN_ON_ONCE(1)` in Helper C:
location is the helper, and the static is shared across all
call sites using the helper. Within this region (single site,
condition pre-evaluated in Rust: `!node && slot!=&root->xa_head
&& (count||values)`, order before `replace_slot` preserved)
the warn-once count matches; location does not. If reused
for other sites in the full file, first warn suppresses all
others — unlike C. Concrete: bad replace at this site, then
bad replace at another `WARN_ON_ONCE` site — C warns twice
(once per site), helper warns once total.

### m2. Helper `rust_helper_rt_bug`: `BUG()` location / noreturn binding

Helper C is correctly `__noreturn { BUG(); }`. `BUG_ON`
conditions in `radix_tree_tag_set` (`index>maxindex`,
`!node` after descend, before `tag_get`) are preserved in
order. But `BUG()` reports Helper C file/line, not
`radix_tree_tag_set`. Rust binding declaration for
`rt_bug` is not visible; if declared returning `()` rather
than `!`, the compiler may assume fall-through (runtime
still traps in `BUG()`). Uncertain, MINOR for valid inputs
(BUG paths are invalid-input only).

### m3. `&mut (*root).xa_head` through const/raw pointer

Lookup, replace, and single-slot `next_chunk` create
`&mut` references to `xa_head` (root cast `*const→*mut`)
only to take its address. Address is correct; creating a
mutable reference to a possibly shared/RCU-accessed field
is strict-Rust UB risk (`addr_of_mut!` would avoid it).
No concrete miscompilation counterexample for valid inputs
on current compilers. MINOR.

### m4. Helper function-pointer casts via `void*`

`rust_helper_rt_call_rcu(head, (rcu_callback_t)func)` and
`rust_helper_rt_create_node_cachep((void(*)(void*))ctor)`
convert `void*↔function pointer` (GCC extension, loses type
checking). ABI-identical on Linux; works for Rust
`extern "C"` callbacks. MINOR type-fidelity loss.

### m5. Invalid-input overflow differences (not valid inputs)

Rust `offset+1`, `offset+=1`, `offset<<shift` panic on
overflow/shift≥width in debug; C wraps/UBs. For valid
inputs (`offset<64`, `shift<64`, node shifts are multiples
of `MAP_SHIFT`) behaviour matches, including
`wrapping_add` for `next_index`, hole `index` update, and
`__radix_tree_iter_add`.

---

## Correct areas (evidence of comparison)

- **`__radix_tree_lookup` logic:** `restart:` resets
  `parent=NULL`, `slot=&root->xa_head`, `load_root`,
  `index>maxindex→NULL` without setting `nodep/slotp`;
  loop `entry_to_node→descend→slot=slots+offset→RETRY→restart→
  shift==0→break`; then `*nodep`, `*slotp`, return `node`.
  Order, unsigned `c_ulong` compare, and RETRY handling match.
- **`lookup_slot`/`lookup`:** null-return discards slot;
  value entry `1` and RETRY `2` are non-null — matches C `!ptr`.
- **`replace_slot`:** `node && (count||values)` gate, then
  `count` then `nr_values`, then `rcu_assign_pointer`.
  `u8` fields: `((*field as c_int)+delta) as u8` ≡ C
  `unsigned char += int` truncation modulo 256.
- **`node_tag_get`/`calculate_count`:** IDR_FREE path,
  `!free→0`, `!old→1`, else `!!item-!!old` (`bool as c_int`
  0/1) — exact. `get_slot_offset(node,slot)` argument order correct.
- **`__radix_tree_replace`:** `old=rcu_dereference_raw(*slot)`,
  `values=!!is_value(item)-!!is_value(old)`, `count`,
  `WARN_ON_ONCE` condition/order, `replace_slot`,
  `!node→return`, else `delete_node(root,node)` — exact
  (except m1).
- **`replace_slot`/`iter_replace` wrappers:** `NULL` node /
  `iter->node` cast — exact.
- **`node_tag_set`/`node_tag_clear`:** walk to parent,
  early return on already-set / not-set, `any_tag_set`
  check after clear, `offset=node->offset` (u8→`c_uint`),
  root tag last — exact.
- **`tag_set`:** `BUG_ON(index>maxindex)`, descend,
  `BUG_ON(!node)` before `tag_get/tag_set`, root tag last,
  return `node` — exact (except m2).
- **`tag_clear`:** `index>maxindex→NULL`, `parent=NULL`,
  `offset:int=0` (Rust `c_int` intermediate ≡ C for valid
  offset<64; final `as c_uint` restores bits), `if(node)
  node_tag_clear(parent)`, return `node` — exact.
- **`iter_tag_clear`:** `node_tag_clear(root,iter->node,tag,
  iter_offset(iter))` — matches C assuming `iter_offset`
  helper ≡ C macro `index & MAP_MASK`.
- **`tag_get`:** root-tag early `0`, `index>maxindex→0`,
  per-level `!tag_get→0` *before* `RETRY→break`, return `1`
  — exact order.
- **`iter_resume`:** `index=add(index,1)` wrapping,
  `next_index=index`, `tags=0`, return NULL — exact.
- **Constants:** `TAG_MASK=0xff`, `TAGGED=0x100`,
  `CONTIG=0x200` — exact. `radix_tree_iter_add` wrapping ≡ C.
- **Exports:** all C `EXPORT_SYMBOL` functions have
  `export_c_symbol!`; non-exported have none — exact
  (except M2).
- **Integer widths:** `c_ulong` index/maxindex/next_index,
  `c_uint` tag/offset, `c_int` count/values/tag_get return,
  `u8` count/nr_values/shift/offset fields — all match C
  `unsigned long/unsigned int/int/unsigned char` on Linux
  ABIs; truncations only at `<64` offsets or u8 counters.

## Helper C assessment

Exact: `radix_tree_node_cachep` global definition;
`DEFINE_PER_CPU(radix_tree_preload, radix_tree_preloads)
= {.lock=INIT_LOCAL_LOCK(lock)}` (upstream initializer);
`this_cpu_ptr(&radix_tree_preloads)`;
`&per_cpu(radix_tree_preloads,cpu)`;
`local_lock/unlock(&radix_tree_preloads.lock)` (macro
applies `this_cpu_ptr` internally — matches upstream use);
`kmem_cache_alloc(cachep,gfp)`, `...|__GFP_NOWARN`,
`kmem_cache_free`; `in_interrupt()` truthiness to `bool`;
`kmemleak_update_trace(ptr)`;
`container_of(head,radix_tree_node,rcu_head)`;
`INIT_LIST_HEAD/list_empty(&node->private_list)`;
`kmem_cache_create("radix_tree_node",sizeof(node),0,
SLAB_PANIC|SLAB_RECLAIM_ACCOUNT,ctor)`;
`cpuhp_setup_state_nocalls(state,name,startup,teardown)`
casts and return. No allocation in this region, so
zero-size concerns do not arise; cache size is correct.
Deviations: m1 (`WARN_ON_ONCE(1)`), m2 (`BUG()` location),
m4 (function-pointer casts). Helper symbols are new globals
without `EXPORT_SYMBOL` — correct for built-in Rust helpers.

## Uncertainty

Unseen bindings/helpers listed at top; `#[export]`
semantics; `rt_bug` noreturn declaration; supported
architectures for M1; whether `__radix_tree_lookup` has
external C callers for M2. No execution, compile, or
link validation was performed.

**Required fixes:** B1 (preserve `offset` in `next_chunk`),
M1 (use `BITS_PER_LONG` in `set_iter_tags`), M2 (add
`#[export]` to `__radix_tree_lookup` if required for
`no_mangle`), m1/m2 (per-site warn/bug fidelity or
documented deviation).
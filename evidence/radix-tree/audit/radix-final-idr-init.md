# Final strict 1:1 audit — `idr` operations, ctor, cpuhotplug, init

Static review only. No compile, link, boot, or KUnit run was performed.
Audit is limited to exactly the supplied upstream, Rust fragment, and
helper C.  Callees, bindings layouts, and function headers not supplied
are marked unverified, not validated.

## Verdict

**FAIL strict 1:1 — 1 BLOCKER, 3 MAJOR evidence/fidelity issues,
several MINOR divergences.**

No other confirmed valid-input runtime divergence was found in the
supplied bodies.  The BLOCKER is a concrete program-state divergence
on the `goto grow` path in `idr_get_free`.  Its observability under
upstream invariants depends on unseen `radix_tree_load_root` /
`radix_tree_extend` semantics, so it cannot be proven benign from the
supplied evidence alone.

---

## BLOCKER

### B1. `idr_get_free`: `offset` not synced on climb-to-root / `continue 'grow`

Upstream C uses one variable `offset` for descend, find-next-bit,
and climb:

```c
offset = radix_tree_find_next_bit(node, IDR_FREE, offset + 1);
...
while (offset == RADIX_TREE_MAP_SIZE) {
    offset = node->offset + 1;
    node = node->parent;
    if (!node)
        goto grow;
    shift = node->shift;
}
child = rcu_dereference_raw(node->slots[offset]);
```

At `goto grow`, C `offset == old_node->offset + 1` (for a root node,
normally `1`).  `node == NULL`, `slot` is the previous slot.

Rust uses a separate `off`:

```rust
let mut off = rt_find_next_bit(node, IDR_FREE, offset as c_ulong + 1);
...
while off as c_ulong == RADIX_TREE_MAP_SIZE {
    off = ((*node).offset as c_ulong) + 1;
    node = (*node).parent;
    if node.is_null() {
        continue 'grow;   // offset NOT updated
    }
    shift = (*node).shift as c_uint;
}
offset = off as c_uint;
```

On the normal climb exit Rust correctly does `offset = off`.
On `continue 'grow` it does not.  Rust `offset` retains the
pre-search descend offset, C retains `root->offset + 1`.

After `grow:`, `offset` is first used, before any reassignment by
`rt_descend`, as the `offset` argument to
`radix_tree_node_alloc(gfp, node, root, shift, offset, 0, 0)` if
`child.is_null()`, and potentially in `set_iter_tags` if
`shift == 0`.  From supplied evidence alone that use is observable
by the callee, which sets `node->offset`.  A later climb uses
`node->offset + 1`, so a wrong root `offset` can propagate.

Under the usual upstream invariants — lock held, root existed at
climb time, `load_root` returns that internal root, `extend`
returns an internal root — the first iteration after `grow`
descends and overwrites `offset`, masking the divergence.  That
proof relies on callees not supplied here.  Strict 1:1 requires
exact state: assign `offset = off as c_uint` before
`continue 'grow`, or use `offset` directly as C does.

All other `idr_get_free` loop structure matches: `while shift`,
`shift -= RADIX_TREE_MAP_SHIFT`, alloc fall-through to descend,
`break` on non-internal non-null child leaving `slot/node/offset`
unchanged, inner climb updating `shift = parent->shift`, then
re-entering the outer while.

## MAJOR

### M1. `idr_destroy`: `radix_tree_free_nodes` argument conversion unverified

C:

```c
node = rcu_dereference_raw(idr->idr_rt.xa_head);
if (radix_tree_is_internal_node(node))
    radix_tree_free_nodes(node);   // entry
```

Rust:

```rust
if !node.is_null() && rt_is_internal(node) {
    radix_tree_free_nodes(entry_to_node(node));  // node pointer
}
```

If the Rust callee expects an entry and masks internally, passing
an already-masked node pointer is idempotent for an aligned node.
If it expects a node pointer, passing `entry_to_node(node)` is
correct.  The callee signature/body is not supplied, so strict
fidelity cannot be verified.  This is an uncertainty, not a
confirmed bug.  The added `!node.is_null()` check is benign:
C's mask test already returns false for `NULL`.

Order otherwise matches: free nodes, `xa_head = NULL`,
`root_tag_set(..., IDR_FREE)`.

### M2. Core callees/helpers not in supplied evidence

Not supplied in the Rust fragment or the helper C file:
`radix_tree_load_root`, `radix_tree_tagged`, `radix_tree_extend`,
`radix_tree_node_alloc`, `all_tag_set`, `rcu_assign_pointer_slot`,
`node_to_entry`, `entry_to_node`, `rt_is_internal`, `rt_descend`,
`tag_get_bit`, `rt_find_next_bit`, `next_index`, `node_maxindex`,
`set_iter_tags`, `root_tag_set_fn`, `xa_rcu_dereference_raw`,
`radix_tree_free_nodes`.

Usage patterns in the supplied bodies match C argument order,
tag `IDR_FREE`, and internal-entry flow, but encoding
(`entry & 3 == 2`, `node_to_entry` OR-ing, retry handling),
RCU dereference/assign semantics, descend, find-next-bit,
`next_index`, and tag setting cannot be validated from supplied
text.  Prior-region corrections are not re-validated here.

### M3. Headers/exports for `idr_get_free`, `radix_tree_tagged`, `idr_preload` not supplied

The Rust excerpt begins inside `idr_get_free`'s body; no signature
is shown for `root/iter/gfp/max`, return type, or export attribute.
`radix_tree_tagged` and `idr_preload` bodies are not in the excerpt
at all.  Upstream exports `radix_tree_tagged` and `idr_preload`
with `EXPORT_SYMBOL`, and does not export `idr_get_free` in the
supplied text.  Whether Rust matches cannot be verified from the
excerpt boundary.  This is an evidence gap, not a confirmed missing
symbol in the full file.

## MINOR

### m1. `radix_tree_init`: `BUILD_BUG_ON`s omitted

C checks, before cache creation:

```c
BUILD_BUG_ON(RADIX_TREE_MAX_TAGS + __GFP_BITS_SHIFT > 32);
BUILD_BUG_ON(ROOT_IS_IDR & ~GFP_ZONEMASK);
BUILD_BUG_ON(XA_CHUNK_SIZE > 255);
```

Rust init has no equivalent const assertions in the supplied text.
No valid-config runtime change; compile-time safety fidelity lost.

### m2. `WARN_ON(ret < 0)` becomes `WARN_ON_ONCE(1)` when `ret < 0`

Rust: `if ret < 0 { rt_warn_on_once(); }`, helper:
`WARN_ON_ONCE(1)`.  Condition is preserved at the call site, but
once-only/ratelimit semantics and the shared helper once-static
differ from C `WARN_ON`.  Init is called once, so first-warning
behavior is the same in practice.

### m3. Missing `__init` section on `radix_tree_init`

C: `void __init radix_tree_init(void)`.  Rust:
`#[no_mangle] pub unsafe extern "C" fn radix_tree_init()` with no
init-section attribute in supplied text.  Symbol remains in normal
text; no valid-init-call semantic change, section-mismatch checking
and memory freeing lost.

### m4. Plain arithmetic vs C unsigned wrap, latent

`shift -= RADIX_TREE_MAP_SHIFT`, `1 + min(max, cap)`,
`offset as c_ulong + 1` use plain Rust arithmetic, while
`maxindex.wrapping_add(1)` and `count.wrapping_add(1)` correctly
use wrapping.  C unsigned arithmetic wraps; Rust with overflow
checks could panic.  For valid inputs — shift is a multiple of
`MAP_SHIFT`, `offset <= 63`, `cap` bounded by the node's range,
`nr` guarded by `nr != 0` — overflow is unreachable.  Latent
width/fidelity issue only.  Note C `offset + 1` is `unsigned int`
arithmetic; Rust casts to `c_ulong` first, differing only for
`offset == UINT_MAX`, unreachable validly.

### m5. Test excerpt incomplete

KUnit fragment is truncated mid-test in supplied text.
`test_root()` zeroing an `xarray` matches `RADIX_TREE_INIT(,0)`
(`xa_head=NULL, xa_flags=0`), and `0xdead000` is a non-internal
data entry, but the rest of the test and
`#[cfg(CONFIG_KUNIT = "y")]` / `#[kunit_tests(...)]` handling
cannot be audited from the fragment.

---

## Verified correct in supplied bodies

**`idr_get_free` (body):** initial `node=NULL, slot=&root->xa_head,
start=iter->next_index, offset=0`; `max(start, maxindex+1)` with
wrapping; `-ENOSPC`/`-ENOMEM`/`error` returned as sign-extended
`ERR_PTR` values; `extend` then re-dereference of `xa_head`;
`start==0 && shift==0` promotion; alloc path order
`alloc -> all_tag_set -> rcu_assign_pointer(slot, node_to_entry)
-> parent count++` with `count`/`nr_values` args `0,0`;
`break` on data entry; descend/tag/find-next-bit/`next_index`
order; `start > max || start == 0` check; climb order
`off = node->offset+1; node = node->parent; shift = node->shift`;
`iter->index/next_index/node` and `set_iter_tags` order;
`next_index = 1 + min(max, start | node_maxindex(node))`.
Widths: `start/maxindex/max/index/next_index` are `c_ulong`,
`shift/offset/tag` are `c_uint`, node `shift/offset/count` are
zero-extended from `u8` fields — all matching C.

**`idr_destroy`:** RCU-dereference head, free only if internal,
then `xa_head=NULL`, then `root_tag_set(IDR_FREE)`;
`kernel::export_c_symbol!(idr_destroy)` matches C
`EXPORT_SYMBOL(idr_destroy)` (non-GPL).

**Ctor:** `write_bytes(node as *mut u8, 0, size_of::<xa_node>())`
is a full-object memset, then `INIT_LIST_HEAD(private_list)` via
helper — order and size match C.

**CpuDead:** `&per_cpu(radix_tree_preloads, cpu)` via helper;
loop `while nr != 0 { node = nodes; nodes = node->parent;
kmem_cache_free(node); nr--; } return 0` — exact order, using
`parent` as the preload-list next pointer as upstream.

**Init:** cache creation before cpuhp setup; helper
`kmem_cache_create("radix_tree_node", sizeof(node), 0,
SLAB_PANIC|SLAB_RECLAIM_ACCOUNT, ctor)` exact; cpuhp name
`c"lib/radix:dead"`, `NULL` startup, `radix_tree_cpu_dead`
teardown, state cast — exact.  No `EXPORT_SYMBOL` for init,
matching C.  Ctor/cpu_dead are private `extern "C"` functions
address-taken only, matching C `static` linkage in effect.

**Helper C:** primitive-only.  `rt_preload_per_cpu`,
`rt_kmem_cache_free`, `rt_init_list_head_private`,
`rt_create_node_cachep`, `rt_cpuhp_setup_state_nocalls`,
`rt_local_lock/unlock_preloads`, alloc/alloc_nowarn, `call_rcu`,
`in_interrupt`, `container_of_rcu`, `list_empty_private` all
faithfully expand the named upstream primitives with no added
algorithmic logic.  `DEFINE_PER_CPU(radix_tree_preloads)` with
`INIT_LOCAL_LOCK` and `EXPORT_PER_CPU_SYMBOL_GPL` are present in
the helper; the upstream definition/export line is not in the
supplied upstream snippet, so that export is noted as present
but not independently cross-checked here.
`radix_tree_node_cachep` is defined once in the helper, matching
its shared use by alloc/free/create helpers.

## Uncertainty summary

Unverified from supplied evidence: all callees in M2, headers in
M3, bindings struct layouts/sizes for `xa_node`,
`radix_tree_preload`, `radix_tree_iter`, `xarray`, and the
truncated KUnit test.  No validation beyond static reading of
the supplied text was performed.
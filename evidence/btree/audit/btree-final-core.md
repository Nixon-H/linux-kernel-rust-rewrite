# Independent audit — Linux 7.3.7 `lib/btree.c` Rust migration

**Scope:** static review only. No compilation, execution, or test run was performed.
**Materials:** upstream C and Rust transcription supplied in the prompt. No Kconfig, Makefile, headers, bindgen output, or macro definitions were supplied.
**Ground truth:** upstream C.

## Executive verdict

Core tree logic — `insert/remove/merge/rebalance/lookup/update/get_prev/last/visitor` traversal, split/merge node handling, and mempool call sites in the Rust code itself — is a faithful transcription. I found **no concrete valid-input logic divergence in those functions**, conditional on the unseen bindings wrappers being correct.

Confirmed divergences are in ABI/module/export surface. Several prior concerns **cannot be closed** from the supplied material because the relevant files/wrappers are absent.

---

## Prior concerns — verification status

| Concern | Status |
|---|---|
| Kconfig remains upstream `bool` without prompt | **UNVERIFIED** — no Kconfig/Makefile supplied. See U-01. |
| Module init semantics | **PARTIAL** — cache-create-ignoring-failure logic matches; initcall level unverified; name/exit diverge. See F-03, U-02. |
| Geometry | **VERIFIED formulas**, conditional on `L1_CACHE_BYTES`/`BITS_PER_LONG` bindings. Mutability ABI diverges. See F-01. |
| Mempool ownership | **Call-site logic VERIFIED** in Rust code; wrapper wiring **UNVERIFIED**. See V-04, U-03. |
| Rebalancing | **VERIFIED identical.** See V-03. |
| Key widths | **VERIFIED.** See V-02. |
| Exact exports | **21 names match**; extra global `btree_cachep`; ksymtab generation for data objects unverified. See F-02, U-04. |

---

## Verified core logic

### V-01 Geometry formulas
Upstream `NODESIZE = MAX(L1_CACHE_BYTES,128)`, `LONG_PER_U64 = 64/BITS_PER_LONG`:
- geo32: `keylen=1, no_pairs=NODESIZE/sizeof(long)/2, no_longs=no_pairs`
- geo64: `keylen=LONG_PER_U64, no_pairs=NODESIZE/sizeof(long)/(1+LONG_PER_U64)`
- geo128: `keylen=2*LONG_PER_U64, no_pairs=NODESIZE/sizeof(long)/(1+2*LONG_PER_U64)`

Rust `BTREE_NODESIZE`, `LONG_PER_U64`, `GEO32/64/128_PAIRS` and the three statics use identical integer arithmetic and field order (`repr(C) int,int,int`). E.g. 64-bit, `NODESIZE=128`: geo32 8 pairs, geo64 8 pairs, geo128 5 pairs — matches upstream truncation. Assumption: `size_of::<usize>() == sizeof(long)` and bindings constants equal C macros. True on LP64/ILP32 kernel targets; bindings not supplied.

### V-02 Key widths
- geo32: 1 long; `visitor32` reads `*(key as *mut u32)` — identical byte read to C cast.
- geo64: `LONG_PER_U64` longs (8 bytes on 64-bit, 4+4 on 32-bit); `visitor64` reads one `u64`.
- geo128: `2*LONG_PER_U64` longs; `visitor128` reads `key[0],key[1]` as `u64`s.
- `visitorl` reads first `unsigned long`.
- `MAX_KEYLEN = 2*LONG_PER_U64` local arrays in `btree_get_prev`/`btree_merge` match upstream.

### V-03 Insert / remove / rebalance / node merge
Line-by-line equivalence found for:
- `longcmp/longcpy/longset/dec_key/bkey/bval/setkey/setval/clearpair/keycmp/keyzero/getpos/getfill` — including `dec_key` borrow propagation and wrapping subtraction.
- `find_level` — first `keycmp<=0` slot, short-circuit `i==no_pairs || !bval(i)`, rightmost-key `setkey` update, `BUG_ON(i<0)` **after** the possible `setkey(-1)` in both versions.
- `btree_grow` — new root key = `bkey(old,fill-1)`, val = old root.
- `btree_shrink` — `BUG_ON(fill>1)`, reparent to `bval(root,0)`, free old root.
- `btree_insert_level` — duplicate `BUG_ON(pos<fill && keycmp==0)`, split when `fill==no_pairs`: recursive insert of `new` at `level+1` with key `bkey(node,fill/2-1)` **before** copying halves, copy lower half to `new`, upper half down in `node`, `clearpair` upper slots, odd-fill tail move to `node[fill/2]`, `goto retry`/`continue`, shift-insert otherwise. Error path frees `new` and returns `err` in both.
- `btree_remove_level` — `level>height` resets `height=0,node=NULL`; level-1 absent-key early return; shift left; `clearpair(fill-1)`; rebalance iff `fill-1 < no_pairs/2`, with `level<height → rebalance`, else `fill-1==1 → shrink`.
- `rebalance` — `fill==0` removes child from parent and frees it; otherwise `find_level(level+1)`, `BUG_ON(bval(parent,i)!=child)`, merge with left iff `fill+no_left<=no_pairs`, else right iff `i+1<getfill(parent,i) && fill+no_right<=no_pairs`; otherwise no steal — identical invariant comment/logic.
- `merge` (node merge) — copy `right` into `left` at `lfill`, swap parent vals `parent[lpos]=right, parent[lpos+1]=left`, `btree_remove_level(bkey(parent,lpos),level+1)`, `mempool_free(right)`. Rust `merge_nodes` preserves order and the aliasing of the key pointer into `parent` exactly as C.
- `btree_lookup_node/lookup/update/last` — descent on first `keycmp<=0`, leaf scan, `-ENOENT` paths identical.

### V-04 Mempool / slab ownership at call sites
Assuming wrappers forward correctly (U-03), every ownership transfer matches:
`btree_node_alloc` (alloc+zero), `grow` (old root retained as child), `shrink` (free old root), split-error (free `new`), split-success (`new` becomes child), node-merge (free `right` after copy+parent removal), rebalance `fill==0` (free `child` after parent removal), `btree_grim_visitor` reap (post-order free of every node), `btree_destroy` (free root only, destroy pool, `mempool=NULL`, node/height left dangling — upstream behaviour replicated), `btree_init` (`mempool_create(0,...)`, `-ENOMEM` on NULL).

### V-05 `btree_get_prev` retry logic
Rust reset of `retry_key` per retry iteration is equivalent: upstream `retry_key` is NULL on entry and cleared at the sole `goto retry`, so it is NULL at the top of every iteration. Assignment order (after NULL-child check, per level), leaf first-`<=0` handling, `__key` written only on success, and `dec_key(retry_key)` retry all match. The Rust dead `if !done.is_null()` after `have` is unreachable and harmless.

### V-06 `btree_merge` (tree merge), visitors
- Empty target: steal `node/height`, `__btree_init(victim)` (mempool not transferred) — identical.
- Loop: `btree_last → btree_insert → longcpy(dup) → btree_remove(victim)`, return `err` immediately on insert failure — identical.
- `__btree_for_each`: index order, `count` post-increment semantics, post-order reap free — identical.
- `btree_visitor`: `!func2 → empty` replacement — identical for valid inputs. `btree_grim_visitor`: reap + unconditional `__btree_init(head)` — identical.

### V-07 Export names
21 upstream `EXPORT_SYMBOL_GPL` names all present in Rust: `btree_geo32/64/128, btree_alloc, btree_free, btree_init_mempool, btree_init, btree_destroy, btree_last, btree_lookup, btree_update, btree_get_prev, btree_insert, btree_remove, btree_merge, visitorl, visitor32, visitor64, visitor128, btree_visitor, btree_grim_visitor`. Signatures are ABI-equivalent (`usize` for `unsigned long/size_t`, `*mut usize` for `unsigned long*`) on kernel targets.

---

## Concrete divergences

### F-01 — `btree_geo*` immutable in Rust, mutable in C — **Medium (ABI)**
Upstream: `struct btree_geo btree_geo32;` in `.data`, declared non-`const` in the header.
Rust: `pub static btree_geo32: BtreeGeo` (no `mut`) — typically `.rodata`.

Counterexample (valid C):
```c
extern struct btree_geo btree_geo32;
btree_geo32.no_pairs = 8; /* same value */
```
Upstream: succeeds. Rust: write to read-only static — fault/UB.

No in-tree caller is known to mutate geo, and Rust internal code only reads it, so practical impact is limited; but the exported object ABI is not exact. Fix: `pub static mut` (with raw-pointer access only).

### F-02 — Extra global symbol `btree_cachep` — **Low**
Upstream: `static struct kmem_cache *btree_cachep;` — local symbol.
Rust: `#[no_mangle] pub static mut btree_cachep` — global symbol.

Counterexample: `nm` shows `D btree_cachep` vs upstream `d`; another TU defining a global `btree_cachep` links fine upstream (local vs global) but duplicate-symbol errors with Rust. Exact-export surface is polluted (not in ksymtab, but global in the object).

### F-03 — Module identity and missing exit — **Medium if modular, Low if built-in `bool`**
Evidence in snippet:
- `name: "btree_impl"` vs upstream object/module `btree`.
- `description: "pure-Rust btree implementation"` — upstream has no `MODULE_DESCRIPTION`.
- `license: "GPL v2"` — upstream C has **no** `MODULE_LICENSE` (only two `MODULE_AUTHOR`s, which Rust matches exactly).
- `struct BtreeImpl;` with no `Drop`/exit impl — upstream `__exit` calls `kmem_cache_destroy(btree_cachep)`.

Counterexample (modular build): `insmod` then `rmmod` — Rust never destroys the `btree_node` slab cache; cachep and any surviving mempool callbacks (`btree_alloc/btree_free` in module text) dangle into unloaded text. Upstream destroys the cache on exit.

If `CONFIG_BTREE` correctly remains built-in `bool`, upstream `__exit` is also dead code and this drops to Low (name/description/license only). That conditionality is exactly why U-01 matters.

### F-04 — `btree_visitor` invalid-func handling — **Low (invalid input only)**
Valid inputs (`func2==NULL` → empty; `func2!=NULL` with valid `func`) are equivalent. For `func==NULL && func2!=NULL`: upstream calls NULL `func`; Rust `func.unwrap()` panics. Both crash, different oops. Not a valid-input divergence; noted for completeness. The `Option<fn>` ABI assumption (NULL niche) is itself unverified without the macro/ABI details.

### F-05 — `btree_node_alloc` zeroing length — **Informational**
C: `memset(node,0,NODESIZE)`. Rust: `write_bytes(node,0,NODESIZE/size_of::<usize>())` — floor division. If `NODESIZE % sizeof(long) != 0`, Rust zeroes fewer tail bytes. On all real arches `NODESIZE` is a power of two ≥128, divisible by 4/8, and valid geo accesses never touch tail padding — no observable valid-input divergence.

---

## Unverified / blocking gaps (not confirmed divergences)

### U-01 — Kconfig/Makefile absent — **High uncertainty**
No evidence supplied that `CONFIG_BTREE` remains upstream `bool` without prompt, nor how `btree.c.rs` is built/named. If changed to `tristate`/prompt or renamed object, built-in callers selecting `BTREE` break at link time and F-03 becomes functional. **Prior concern cannot be closed.**

### U-02 — Initcall level — **Medium uncertainty**
Comment asserts `module!` init == `module_init` (device_initcall, level 6). Macro expansion not supplied; cannot verify level, `__init` section placement, or ordering vs early btree users. Init body logic (ignore NULL cachep, return `Ok`) does match upstream `return 0` unconditionally.

### U-03 — Bindings wrappers absent — **High uncertainty**
All of these are opaque calls in the snippet; correctness cannot be audited:
`btree_kmem_cache_create()` (must pass `"btree_node"`, `BTREE_NODESIZE`, `SLAB_HWCACHE_ALIGN` — zero-arg wrapper hides all of it), `btree_kmem_cache_alloc`, `btree_mempool_create(0)` (must pair Rust `btree_alloc/btree_free`), `btree_mempool_alloc`, `btree_bug_on` (panic vs `BUG_ON` semantics), `mempool_free/destroy`, `kmem_cache_free`, `ENOMEM/ENOENT` sign convention (code negates `as c_int`), `L1_CACHE_BYTES/BITS_PER_LONG` values, `btree_head` layout, `btree_geo` opaque size, `gfp_t` type. A wrong wrapper (e.g. slab size 128 hardcoded on an `L1=256` arch) would corrupt nodes despite correct Rust logic above the wrapper.

### U-04 — Export macro mechanism — **Medium uncertainty**
Functions use `#[export]` + `export_c_symbol_gpl!`; geo statics use `#[no_mangle]` + `export_c_symbol_gpl!`. Macro definitions not supplied; cannot verify `__ksymtab` entries are generated correctly for **data** objects (`btree_geo*`), which modular C callers need. Built-in linking would mask a missing ksymtab entry.

---

## Shared upstream bugs replicated (not migration divergences)

- **Zero key:** absent key `0` matches empty slots (`keycmp==0`). `btree_remove(0)` on a non-empty height-1 tree deletes the last pair and returns NULL in both; `btree_update(0)` spuriously succeeds on an empty slot in both. On an empty height-1 node, `btree_remove(0)` reaches `clearpair(-1)` — UB in both (C heap underwrite; Rust `pointer.add` with huge offset wraps to `node-keylen` in practice but is UB in the Rust model). Severity Low; manifestation may differ under optimisation.
- `find_level` `setkey(-1)` and `btree_grow` with `fill==0` have the same shared-UB character on invalid/empty internal nodes.
- `btree_destroy` on a non-empty tree frees only the root — replicated.

## Test module note — **Low**
KUnit tests are `cfg`-gated and not upstream. `btree_geo_layout_exact` hardcodes 64-bit/`NODESIZE=128` values (8/8/5 pairs) and would false-fail on 32-bit or `L1>128` arches. Tests were not run for this audit.

---

## Bottom line

No valid-input divergence was found in the core B+tree algorithms as transcribed. The migration should not be accepted as “exact” until: (1) Kconfig/Makefile and bindings/macro definitions are supplied and verified (U-01–U-04), (2) `btree_geo*` are made mutable to match C ABI (F-01), (3) `btree_cachep` is made file-private (F-02), and (4) module name/exit are reconciled with upstream if a modular build is possible (F-03).
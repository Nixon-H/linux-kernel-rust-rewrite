**Verdict: FAIL — BLOCKER present. Not strict 1:1.**
Static review only. No compile/test performed. Definitions for most callees are not supplied; those items are marked unverified, not validated.

Evidence limits: `radix_tree_gang_lookup` head is truncated in supplied Rust (only tail visible, identical in structure to `gang_lookup_tag` tail); `idr_get_free` body is truncated; upstream `radix_tree_tagged` body/signature is truncated; `rt_is_internal`, `rt_iter_retry`, `radix_tree_iter_add`, `radix_tree_next_chunk`, `xa_rcu_dereference_raw`, `xa_is_value_rt`, `get_slot_offset`, `is_idr`, `node_tag_set/clear/get`, `replace_slot`, `delete_node`, `__radix_tree_lookup_impl`, `root_tag_get_fn`, `export_c_symbol!` definitions are not supplied.

### BLOCKER

**B1. Gang lookup retry path double-advances / diverges from `radix_tree_for_each_*` macro — `radix_tree_gang_lookup`, `radix_tree_gang_lookup_tag`**

Upstream (header macro, not in snippet):
```c
for_each_tagged(slot,root,&iter,first,tag){
  results[ret]=rcu_dereference_raw(*slot);
  if(!results[ret]) continue;
  if(is_internal_node(results[ret])){ slot=radix_tree_iter_retry(&iter); continue; }
  if(++ret==max_items) break;
}
```
`iter_retry`: `index=next_index; node=NULL; return NULL`. Loop increment `iter_next`: `index=next_index; tags=0; return NULL`. Net on internal: `index=old next_index (=slot+1), node=NULL, tags=0`, then `next_chunk`.

Rust supplied:
```rust
if rt_is_internal(entry){
  slot = rt_iter_retry(&mut iter);
  if slot.is_null(){ break; } // break inner
  continue; // inner, no advance
}
...
break; // null/valid
iter.index = radix_tree_iter_add(&mut iter,1);
iter.next_index = iter.index; iter.tags=0;
```
On exact `rt_iter_retry`, retry already sets `index=next_index`; Rust then `iter_add(1)` sets `index=old+2`. Counterexample: internal/retry entry at 5, valid tagged entry A at 6, B at 7. Upstream returns A first; Rust returns B, A lost. If A is sole entry, Rust returns 0 vs upstream 1.

If `rt_iter_retry` is instead a non-exact stub that does not advance `index`, helper fidelity fails and equivalence is unproven from supplied evidence. Either way strict 1:1 fails. Non-null retry branch also diverges: Rust processes retry-returned slot in inner loop with no `iter_next/next_chunk/tags` reset; upstream always overwrites it via loop increment and re-enters `next_chunk`. Dead only if retry is exact-NULL.

Non-retry paths rely on invariant `next_index==index+1` after `next_chunk` for `iter_add(1)` to equal `iter_next`; invariant is broken by retry mutation above.

### MAJOR

**M1. `radix_tree_tagged` ABI width mismatch.** Rust: `-> c_int { root_tag_get_fn(root,tag) as c_int }`. Upstream 7.3 declaration in `radix-tree.h` (not in truncated snippet) is `bool radix_tree_tagged(...)`. Bool (1 byte) vs `c_int` (4 bytes) is a strict width/ABI mismatch; may be masked on SysV/AAPCS low byte, fails LTO/CFI strictness. Uncertainty noted due to truncated upstream signature.

**M2. Core callee semantics unverified.** Call sites in deletion/gang match upstream argument order, but supplied evidence does not prove: `rt_is_internal` = `radix_tree_is_internal_node` (not `xa_is_internal`/retry encoding), `xa_is_value_rt` = `xa_is_value`, `xa_rcu_dereference_raw(slot)` = `rcu_dereference_raw(*slot)`, `radix_tree_next_chunk` tagged offset/`next_index` propagation, `get_slot_offset(NULL,slot)` handling, `node_tag_*` root-tag propagation, `replace_slot` count/`nr_values` update, `delete_node` parent propagation, `__radix_tree_lookup_impl` node/slot setting for root/IDR-free/retry cases, `root_tag_get_fn`. Prior corrections claimed for retry encoding/RCU/next_chunk cannot be validated from supplied text.

**M3. Init/hotplug unverified.** Helper primitives are exact in isolation (see below), but no supplied Rust caller for `radix_tree_init`, `radix_tree_node_ctor`, or `radix_tree_cpu_dead`. Cannot verify `kmem_cache_create("radix_tree_node",sizeof(node),0,SLAB_PANIC|SLAB_RECLAIM_ACCOUNT,ctor)`, `cpuhp_setup_state_nocalls(CPUHP_RADIX_TREE_PRELOAD,"radix_tree_preload:starting",NULL,cpu_dead)`, per-cpu preload freeing on CPU dead.

**M4. Exports unverified.** Names match upstream `EXPORT_SYMBOL` for gang/delete/tagged/preload. `kernel::export_c_symbol!` definition not supplied; cannot verify non-GPL vs GPL expansion. Helper correctly uses `EXPORT_PER_CPU_SYMBOL_GPL(radix_tree_preloads)`.

**M5. Truncated functions cannot pass strict audit.** `radix_tree_gang_lookup` head (max_items check, flags=0, iter init) and `idr_get_free` body not supplied.

### MINOR

- Dead/divergent non-null retry inner-continue in gang loops (see B1); infinite-loop risk if custom retry returns same slot.
- Helper `rust_helper_rt_bug` lacks `__rust_helper` annotation present on all other helpers; binding/used marking unverified.
- Helper `rust_helper_rt_warn_on_once` hardcodes `WARN_ON_ONCE(1)`: loses condition and call-site location.
- Helpers pass function pointers through `void*` (`call_rcu`, cache ctor, cpuhp callbacks) with casts to correct signatures; strict FFI fidelity loss, practical kernel pattern.
- Redundant `iter.next_index=iter.index; iter.tags=0` after `iter_add` masks whether `iter_add` already sets them; harmless if invariant holds.
- Casts `slot as *const *mut c_void`, `(*iter).node as *mut xa_node` lose `__rcu`/type distinction; alias unverified.
- `core::mem::zeroed()` iter vs `radix_tree_iter_init`: equivalent for `index/next_index/node/tags` supplied fields.

### Matching aspects (call-site level)

Gang: `max_items==0` early return, `results[ret]` written before null/internal checks, `ret:c_uint`/`first_index:c_ulong` widths, `RADIX_TREE_ITER_TAGGED|tag`, `gang_lookup_tag_slot` correctly has no null/internal check and stores slot directly.

Deletion: `__radix_tree_delete` ordering exact — compute `old/values/offset`, IDR set `IDR_FREE` else clear tags `0..RADIX_TREE_MAX_TAGS`, `replace_slot(slot,NULL,node,-1,values)`, `!node.is_null() && delete_node`. `iter_delete`: `index=next_index` iff node freed. `delete_item`: `!slot` check, short-circuit `entry==NULL && (!is_idr || node_tag_get(IDR_FREE))`, item check, delete, return entry — IDR free-list logic preserved. `delete` forwards to `delete_item(NULL)`.

Helper: `radix_tree_node_cachep` definition, `DEFINE_PER_CPU(...radix_tree_preloads)={.lock=INIT_LOCAL_LOCK(lock)}` + GPL percpu export, `this_cpu_ptr/per_cpu`, local_lock/unlock, `kmem_cache_alloc(_nowarn)`, `kmem_cache_free`, `call_rcu`, `in_interrupt`, `kmemleak_update_trace`, `container_of` rcu, `private_list` init/empty, cache-create name/size/flags, cpuhp cast — all match upstream primitives in isolation.

**Conclusion:** B1 alone blocks strict 1:1 merge; M1–M5 prevent validation.
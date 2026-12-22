## Verdict

**NO FINDINGS.** No remaining semantic defect identified in the post-correction `lib/group_cpus.c -> lib/group_cpus_rust.rs` migration (read-only code audit only; no build, boot, or runtime validation performed).

## Scope checked (no re-report of already-fixed items)

- **Already-fixed items (confirmed still fixed, not re-reported as findings):**
  - Overflow arithmetic: `alloc_groups_to_nodes` uses `numgrps.wrapping_mul(ncpus) / remaining_ncpus` (`lib/group_cpus_rust.rs:alloc_groups_to_nodes`); `assign_cpus_to_groups` uses `ncpus.wrapping_sub(nv_ref.ngroups().wrapping_mul(...))`; final total uses `nr_present.wrapping_add(nr_others)`. Matches C unsigned wrap semantics.
  - WARN_ON_ONCE call-site state: four dedicated `AtomicBool` statics (`GRP_WARN_SITE_ALLOC_GROUPS_NUMGRPS/NGROUPS/CLUSTER_NGROUPS/EVENLY_NGROUPS`) with per-site `grp_warn_on_once!` macro; emission only via `grp_warn_once_emit()` (`WARN_ON(1)`). Matches the 4 upstream `WARN_ON_ONCE` sites.
  - `data_race` placement: helper `rust_helper_grp_cpu_present_mask()` returns `data_race(cpu_present_mask)` (`lib/group_cpus_rust_helpers.c`); Rust calls `bindings::grp_cpu_present_mask()`.

## Algorithm/semantic correspondence checks

- **`grp_spread_init_one`**: same control flow as C (`while cpus_per_grp > 0`, `cpumask_first` + `nr_cpu_ids` guard, clear/set/decrement, sibling loop from `-1` with `cpumask_next`/`nr_cpu_ids` break/`test_and_clear` continue/set/decrement). Mutated-by-value `cpus_per_grp: c_uint` matches C.
- **`alloc_node_to_cpumask` / `free_node_to_cpumask`**: allocate `nr_node_ids` entries via `grp_zalloc_cpumask_var_array` (`kzalloc_objs(cpumask_var_t, n)`), per-node `zalloc_cpumask_var` with unwind `node-1 .. 0` then `kfree(masks)` on failure; free loops `0..nr_node_ids-1` then `kfree(masks)`. Matches C order.
- **`build_node_to_cpumask`**: iterates possible CPUs via `cpumask_next_possible` (`cpumask_next(n, cpu_possible_mask)`) until `>= nr_cpu_ids`, sets `masks[cpu_to_node(cpu)]`. Equivalent to `for_each_possible_cpu`.
- **`get_nodes_in_cpumask`**: counts/intersects over node range and sets nodemask bits; returns count. Rust uses `0..nr_node_ids` (consistent with allocation/indexing in this file); unallocated/non-possible entries are not present here because the array is sized/indexed by `nr_node_ids` and node masks are zeroed — no observable divergence for this file's invariant.
- **`alloc_groups_to_nodes`**: sorts `num_nodes` entries by `ncpus_cmp_func`, then for each node skips `UINT_MAX`, warns on `numgrps==0`, computes `max(1, numgrps*ncpus/remaining_ncpus)`, warns `ngroups > ncpus`, stores `ngroups`, decrements `remaining_ncpus`/`numgrps`. Matches C.
- **`alloc_nodes_groups`**: initializes all `nr_node_ids` entries to `{id=n, ncpus=UINT_MAX}`, visits nodes set in `nodemsk` (Rust tests `node_isset` over `0..nr_node_ids`; equivalent to `for_each_node_mask`), ANDs/weights, skips zero, accumulates `numcpus`, clamps `numgrps = min(numcpus, numgrps)`, delegates to `alloc_groups_to_nodes(..., nr_node_ids)`. Matches C.
- **`assign_cpus_to_groups`**: computes `extra_grps` as C unsigned expression (wrapping), spreads `nv->ngroups` groups with per-group `ncpus/ngroups` (+1 for extra), wraps `*curgrp` at `last_grp`, calls `grp_spread_init_one`. Matches C.
- **`alloc_cluster_groups`**: copies node cpumask to `msk`, probes clusters by first CPU + `topology_cluster_cpumask` weight + `andnot` removal; rejects `weight==0`/`ncluster==0`/`ncluster>ngroups` with no leaked allocations at those points; allocates cluster pointer array and `NodeGroups` array (overflow-checked helper), fills ids/ncpus/cluster masks, calls `alloc_groups_to_nodes`, returns `ncluster` and out pointers. Failure path frees `clusters` on `cluster_groups` allocation failure only, as C. Matches C.
- **`__try_group_cluster_cpus`**: allocates `nmsk` cpumask var, obtains clusters; on none frees `nmsk` and returns false; otherwise assigns per cluster (AND, weight, `WARN_ON_ONCE(ngroups>nc)`, `assign_cpus_to_groups`), then frees `cluster_groups`, `clusters`, `nmsk` and returns true. Matches C order/logic.
- **`__group_cpus_evenly`**: zeroes nodemask (`NODE_MASK_NONE` equivalent), empty-mask -> 0, computes nodes; `numgrps <= nodes` spreads one node per group with `and`+`or` and wraparound, returns `numgrps`; otherwise allocates zeroed `NodeGroups[nr_node_ids]` (size-mul-checked helper + `size_of` assert), allocates node groups, iterates all nodes skipping `UINT_MAX`, recomputes node cpus in mask, warns on over-allocation, tries cluster grouping then falls back to node grouping, accumulates `done`, frees node_groups, returns `done`. Matches C.
- **`group_cpus_evenly` (SMP)**: `numgrps==0` -> NULL; allocates `nmsk`/`npresmsk`/`node_to_cpumask`/`masks` with matching cleanup order; builds node map; copies present mask via data-race helper; stage 1 groups present CPUs, on error frees all including masks and returns NULL; selects `curgrp` (`0` if present exhausted else `nr_present`); computes non-present as `cpu_possible_mask & ~npresmsk` (`grp_cpumask_andnot_present`); stage 2 groups non-present; cleanup frees node_to_cpumask/npresmsk/nmsk, frees masks only on negative ret; sets `*nummasks = min(nr_present+nr_others, numgrps)`. Matches C.
- **`group_cpus_evenly` (non-SMP)**: `numgrps==0` -> NULL; allocates `numgrps` masks; copies `cpu_possible_mask` into `masks[0]`; sets `*nummasks = 1`; returns masks. Matches C.

## Surface/ABI/visibility checks

- **Export surface:** only `group_cpus_evenly` is `#[no_mangle] pub unsafe extern "C" fn` and is exported with `kernel::export_c_symbol_gpl!(group_cpus_evenly);`. No other `pub`/`no_mangle`/exported symbol in the Rust artifact.
- **Static/internal visibility:** `alloc_node_to_cpumask` and `free_node_to_cpumask` are private `unsafe fn` (no `pub`, no export). All other helpers are private.
- **Comparator:** `ncpus_cmp_func` remains private `unsafe extern "C" fn` with C-compatible signature; comparison preserves upstream unsigned-subtraction-then-`int`-return bit pattern (`wrapping_sub` then `as c_int`).
- **Helper primitive boundary:** C shims are primitive/global/macro wrappers only (no grouping/allocation-ratio/iteration logic from `group_cpus.c`).

## Residual uncertainty (not a defect claim)

- No compile/KUnit/boot/runtime validation was executed in this audit; this is a source-level semantic correspondence review only.
- Bindgen type/ABI mapping for `cpumask_var_t` (`[cpumask; 1]` noted by prompt) is assumed consistent with the shown Rust call shapes (`as_mut_ptr()` / pointer-passing) and the provided helper signatures; this was not build-validated here.
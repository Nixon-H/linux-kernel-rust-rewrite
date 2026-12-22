## Scope / method
Audit is a static semantic comparison of upstream `lib/group_cpus.c` (as provided) against the Rust draft. No build, no boot, no runtime validation, and no helper implementations were inspected; helper-related findings are therefore based on the draft’s stated helper contracts and call sites.

No semantic defects were proven by execution. Findings below are code-level mismatches/risks.

## 1) Algorithm exactness

### MAJOR — Unsigned debug overflow changes C wrapping arithmetic in group-ratio computation
- **Upstream (C):** `alloc_groups_to_nodes()` computes
  - `ngroups = max_t(unsigned, 1, numgrps * ncpus / remaining_ncpus);` (`lib/group_cpus.c`, allocation loop)
  C performs this in `unsigned int` arithmetic (modulo-2^32 wrap on overflow).
- **Rust:** `rust/src/group_cpus.rs`, `alloc_groups_to_nodes()`:
  - `let mut ngroups = numgrps * ncpus / remaining_ncpus;`
- **Why it differs:** In Rust, `c_uint` multiplication overflows panic in debug builds (and is only wrapping in release). C always uses unsigned modular arithmetic.
- **Correct behavior:** Preserve C arithmetic domain explicitly (e.g. `numgrps.wrapping_mul(ncpus) / remaining_ncpus`) or an equivalent widening formulation that yields the same `u32` result.

### MAJOR — Unsigned debug overflow in final mask-count sum
- **Upstream (C):** `group_cpus_evenly()` returns count as `min(nr_present + nr_others, numgrps)` using unsigned addition.
- **Rust:** `rust/src/group_cpus.rs`, `group_cpus_evenly()` SMP path:
  - `let total = nr_present + nr_others;`
  - `*nummasks = if total < numgrps { total } else { numgrps };`
- **Why it differs:** Same debug-overflow issue; C wraps modulo-2^32.
- **Correct behavior:** Use `nr_present.wrapping_add(nr_others)` (and keep the same min).

### MINOR — Comparator preserves likely target behavior but not C’s implementation-defined conversion textually
- **Upstream (C):** `ncpus_cmp_func()` returns `ln->ncpus - rn->ncpus;` where fields are `unsigned int`; subtraction is unsigned, then converted to `int` (implementation-defined when out of `int` range).
- **Rust:** `rust/src/group_cpus.rs`, `ncpus_cmp_func()`:
  - `ln.ncpus().wrapping_sub(rn.ncpus()) as c_int`
- **Why it differs:** Rust defines unsigned-to-signed cast as two’s-complement bit-preserving; C conversion is implementation-defined. On Linux/GCC/LLVM targets this matches expected behavior, but it is not a source-level semantic identity.
- **Correct behavior:** Keep the same ordering result as upstream on target ABI. The current form is likely acceptable in practice; strict parity would require the same C comparator or a helper.

No other algorithmic mismatch found in:
- `grp_spread_init_one()` CPU/sibling spread order and decrements.
- rounding compensation (`extra_grps = ncpus - ngroups * (ncpus / ngroups)`).
- cluster probe/skip conditions (`weight == 0`, `ncluster == 0 || ncluster > ngroups`).
- wrap-around `*curgrp >= last_grp` handling.
- node/group allocation order (including the “skip UINT_MAX” pass).

## 2) Control flow

### MAJOR — `WARN_ON_ONCE` call-site collapsing changes once-per-site behavior
- **Upstream (C):** `WARN_ON_ONCE(...)` is used at distinct source sites:
  - `alloc_groups_to_nodes()`: `WARN_ON_ONCE(numgrps == 0);` and `WARN_ON_ONCE(ngroups > ncpus);`
  - `__try_group_cluster_cpus()`: `WARN_ON_ONCE(nv->ngroups > nc);`
  - `__group_cpus_evenly()`: `WARN_ON_ONCE(nv->ngroups > ncpus);`
- **Rust:** `rust/src/group_cpus.rs` checks the condition in Rust, then calls `rust_helper_grp_warn_on_once(1)`.
- **Why it differs:** Per the draft helper contract (`Perform WARN_ON_ONCE(cond);` in one helper), the “once” state is likely inside that helper function, so one trigger suppresses warnings from all other sites. Upstream has independent once state per macro site. Rust also splits condition evaluation from the macro.
- **Correct behavior:** Preserve per-callsite `WARN_ON_ONCE` semantics (separate helpers/macros per site, or a helper that takes site identity; not one shared helper called with constant `1`).

No other control-flow mismatch found in:
- allocation/unwind paths in `alloc_node_to_cpumask()` / `free_node_to_cpumask()`.
- `alloc_cluster_groups()` early returns and `fail_cluster_groups` cleanup.
- `__try_group_cluster_cpus()` cleanup on alloc/no-cluster/success.
- `__group_cpus_evenly()` early return for empty mask, node-spread fast path, and done accumulation.
- `group_cpus_evenly()` SMP cleanup on first/second stage failure (including “second stage fails after first stage success”).

## 3) Exact integer types / overflow

### MAJOR — Signed/unsigned comparisons are likely non-compiling (type-level semantic mismatch in the draft)
- **Upstream (C):** uses `int`/`unsigned int` comparisons with usual C promotions, e.g. `if (cpu >= nr_cpu_ids)`, `sibl >= nr_cpu_ids`, `n < nr_node_ids`.
- **Rust:** `rust/src/group_cpus.rs` compares `c_int` values with `c_uint` values in several places:
  - `grp_spread_init_one()`: `cpu >= rust_helper_grp_nr_cpu_ids()`, `sibl >= rust_helper_grp_nr_cpu_ids()`
  - `build_node_to_cpumask()`: `cpu >= nr_cpu_ids` (`nr_cpu_ids` is `c_uint`)
  - `alloc_cluster_groups()`: `cpu >= nr_cpu_ids` (`nr_cpu_ids` is `c_uint`)
- **Why it differs:** Rust does not apply C usual arithmetic conversions; `i32 >= u32` is a compile error. This breaks the migration artifact.
- **Correct behavior:** Use matching integer types/casts exactly at comparison points (preserving C value domain), e.g. compare as `c_uint` after validating non-negative/sentinel semantics, or make helper return types match C.

### MINOR — Bool-returning helper usage is inconsistent with the draft’s own helper contract
- **Upstream (C):** boolean predicates/macros (`cpumask_empty`, `cpumask_intersects`, `node_isset`, `zalloc_cpumask_var`, `cpumask_test_and_clear_cpu`) used as truth values.
- **Rust:** `rust/src/group_cpus.rs` compares helper results to `0/1` integers (`== 0`, `!= 0`) while the helper spec declares several of these as returning `bool`.
- **Why it differs:** If helpers follow the stated `bool` signatures, these comparisons are type-invalid in Rust; if helpers return `int`, the spec is inaccurate.
- **Correct behavior:** Make helper signatures and call sites agree on one C-compatible representation and keep truth tests identical.

No other integer-width mismatch found for `UINT_MAX` sentinel, `min/max` logic, or unsigned division/remainder.

## 4) Helper semantics

### MAJOR — `cpu_present_mask` `data_race()` annotation is not preserved in Rust code (helper-dependent)
- **Upstream (C):** `group_cpus_evenly()` does `cpumask_copy(npresmsk, data_race(cpu_present_mask));`
- **Rust:** `rust/src/group_cpus.rs`, `group_cpus_evenly()` SMP path copies from `rust_helper_grp_cpu_present_mask()` via `rust_helper_grp_cpumask_copy(...)`; the code itself contains no `data_race`.
- **Why it differs:** The draft only notes in comments that helper (25) “must internally use `data_race(cpu_present_mask)`” for strict KCSAN parity. As written, parity depends on an unstated/unchecked helper implementation detail.
- **Correct behavior:** Ensure the present-mask read is annotated exactly as upstream (`data_race(cpu_present_mask)`) at the C boundary/helper, or document/require it as a hard contract.

### MINOR — Node-iteration helper/loop shape differs from `for_each_node` (likely equivalent, but not proven)
- **Upstream (C):** `get_nodes_in_cpumask()` uses `for_each_node(n)`.
- **Rust:** `get_nodes_in_cpumask()` and `alloc_nodes_groups()` scan linear `0..nr_node_ids` and test membership explicitly where needed.
- **Why it differs:** `for_each_node()` macro semantics are not reproduced textually; equivalence depends on node-state/ID invariants.
- **Correct behavior:** If `for_each_node()` is guaranteed equivalent to possible-node IDs `< nr_node_ids` in this context, this is fine; otherwise use a helper that mirrors `for_each_node{,_mask}` exactly.

No mismatch found in the intended semantics for the listed primitive operations where visible:
- `cpumask_first`/`cpumask_next` start conventions (`-1` for next).
- sibling-before-cluster use of `topology_sibling_cpumask` in spread and `topology_cluster_cpumask` in cluster grouping.
- `cpumask_andnot`, `cpumask_weight_and`, copy/and/or/weight/empty operations.
- `cpumask_andnot_present` hardcoding `cpu_possible_mask` matches the only upstream use.

Uncertainty: I could not verify actual helper bodies; any helper that adds hidden loops/filtering/side effects would be a semantic defect.

## 5) Non-SMP stub and exported `group_cpus_evenly`

No semantic defect found.

- `numgrps == 0` returns `NULL`: matches C.
- Allocates `numgrps` cpumasks with `kcalloc`: matches C.
- Copies `cpu_possible_mask` into `masks[0]` only: matches C.
- Sets `*nummasks = 1`: matches C.
- NULL on allocation failure: matches C.
- Export remains outside SMP/non-SMP split (`EXPORT_SYMBOL_GPL` in C; `kernel::export_c_symbol_gpl!` at module end in Rust): matches.

## 6) CONFIG structure

No semantic defect found.

- Upstream `#ifdef CONFIG_SMP` encloses all helpers/data structures and the SMP `group_cpus_evenly()` body; non-SMP provides only the stub; export is after `#endif`.
- Rust places `NodeGroups` and all internal functions under `#[cfg(CONFIG_SMP)]`, provides both SMP/non-SMP bodies inside `group_cpus_evenly()`, and exports once at module scope. This matches the upstream structure.

## 7) Missing / added behavior

### MAJOR — Missing explicit `data_race()` annotation in Rust source
- **Upstream:** `data_race(cpu_present_mask)` read.
- **Rust:** no `data_race` in source; delegated to helper comment.
- **Difference:** KCSAN/data-race annotation parity is not present in the migrated code itself (see §4).

### MINOR — Added zero-initialization not present in C
- **Upstream:** `cpumask_var_t nmsk;` / `npresmsk;` / `nodemask_t nodemsk = NODE_MASK_NONE;`
- **Rust:** uses `core::mem::zeroed()` for `nmsk`/`npresmsk` and `zeroed()+nodes_clear()` for `nodemsk`.
- **Difference:** Extra initialization steps; likely harmless, but not literally the same. `zeroed()` assumes the bindings’ `cpumask_var_t`/`nodemask_t` bit patterns are valid zeroed values.

No other missing upstream logic found (including allocation sizes, `kfree` calls, and return values). No extra runtime side effects beyond the noted initialization and helper-call structure were identified.
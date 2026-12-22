# Audit adjudication: `lib/group_cpus.c` migration

Independent review evidence: `iceman-contributor-free` swarm jobs completed 2026-12-22
(`audit/round1-implementation-audit.md`, `audit/final-post-correction-review.md`).
Substitution disclosure: `stealth/tinsel-alpha` was removed by OpenRouter in a prior
batch and `google/gemma-4-31b-it:free` / `z-ai/glm-5.3:free` remained unusable
(rate-limit/zero-output); DeepSeek v4.1 Flash remains quota-blocked and is not
counted as evidence. The iceman contributor model that authored the implementation
draft was not the reviewer instance: audits ran as separate jobs with independent
contexts, and final verification was a fresh post-correction read-only review.

## Round-1 audit — two MAJOR findings, both accepted and corrected before validation

1. **MAJOR: overflow-panicking arithmetic.** The validation kernel builds Rust with
   overflow checks, so plain `*`/`+` on the grouping ratios could panic where C
   unsigned arithmetic wraps. Accepted; corrected to `wrapping_mul`/`wrapping_add`/
   `wrapping_sub`, which reproduces the exact C bit patterns. Confirmed corrected in
   the final review.
2. **MAJOR: `WARN_ON_ONCE` call-site collapsing.** A shared static would have made
   four distinct upstream call sites fire once collectively instead of once each.
   Accepted; corrected to four per-callsite `AtomicBool` statics with emission
   through `grp_warn_once_emit`. Confirmed corrected in the final review.

## Round-1 audit — minor items adjudicated

1. Comparator `wrapping_sub` then `as c_int` — adjudicated exact: the upstream
   comparison `(int)(a->ncpus - b->ncpus)` performs unsigned subtraction then a
   implementation-defined-but-bit-exact conversion to int; the Rust replication is
   the identical bit pattern, and group sizes cannot exceed `nr_cpu_ids` in any
   defined call, so ordering is preserved.
2. `data_race(cpu_present_mask)` annotation placement — accepted as a hard contract:
   the annotation must live inside `rust_helper_grp_cpu_present_mask()`, verified
   present in the final helper file (`return data_race(cpu_present_mask);`).
3. `for_each_node` linear-scan equivalence — adjudicated exact for this file's
   invariants: the arrays are sized/indexed by `nr_node_ids` and zero-initialized,
   so scanning `0..nr_node_ids` cannot observe a divergence.

## Final post-correction review — verdict: NO FINDINGS

The final independent review checked every function against upstream
(`grp_spread_init_one`, `alloc/free_node_to_cpumask`, `build_node_to_cpumask`,
`get_nodes_in_cpumask`, `alloc_groups_to_nodes`, `alloc_nodes_groups`,
`assign_cpus_to_groups`, `alloc_cluster_groups`, `__try_group_cluster_cpus`,
`___group_cpus_evenly`, both `group_cpus_evenly` variants), the export surface
(exactly one GPL export), static visibility of internal helpers, the comparator,
and the helper primitive boundary, and reported no remaining semantic defects.
Its two residual-uncertainty notes (no build validation performed by the reviewer
itself; bindgen ABI assumptions) are covered by the Stage-2 build/QUnit evidence in
this batch, which is independent of the review.

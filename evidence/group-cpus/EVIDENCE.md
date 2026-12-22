# Evidence: `lib/group_cpus.c` Rust migration

Date: 2026-12-22
Baseline: Linux 7.3.7
Branch context: `zcode/parallel-lib-batch-20261205` after patch `0144-percpu-refcount-rust.patch`
Integration patch: `kernel-integration/linux-7.3.7/0145-group-cpus-rust.patch` (51,207 bytes)

## Scope and non-scope

Migrated implementation file:

| Upstream source | Upstream SHA256 | Rust artifact | Artifact SHA256 |
|---|---|---|---|
| `lib/group_cpus.c` (15,024 bytes, 585 lines) | `2692dc47c600d7a39fe5eea583eb5855168a30b72807182ce6e9b9ae4b733411` | `kernel-rust/lib/group_cpus.c.rs` (29,687 bytes integrated copy) | `7ed5faac4e9e434ab028f6db3b626773d402fe93f56ed5df0b49376936ad0c0e` |

This batch migrates the CPU-group spreading machinery used by multiqueue device
mapping: `group_cpus_evenly` (the sole export, `EXPORT_SYMBOL_GPL` exactly as
upstream), internal `___group_cpus_evenly`, cluster/node group allocation
(`alloc_cluster_groups`, `alloc_nodes_groups`, `alloc_groups_to_nodes`,
`assign_cpus_to_groups`, `grp_spread_init_one`), node/cpumask bookkeeping
(`alloc_node_to_cpumask`, `free_node_to_cpumask`, `build_node_to_cpumask`,
`get_nodes_in_cpumask`, `group_evenly` comparator path), and the non-SMP fallback.
`alloc_node_to_cpumask`/`free_node_to_cpumask` are `static` upstream and remain
internal-only in Rust; the export surface is exactly one GPL symbol.

## Exact integration boundary

The patch:

1. changes `group_cpus.o` to `group_cpus_rust.o` in `lib/Makefile`;
2. deletes upstream `lib/group_cpus.c` and adds `lib/group_cpus_rust.rs`;
3. adds primitive-only `rust/helpers/group_cpus.c` (4,314 bytes, SHA256
   `6106b264cf30fec4c4078b0af2b60bbd7777d874ed53f225812ebee480feb8fa`) and its
   alphabetical include in `rust/helpers/helpers.c`.

The C helpers are restricted to operations bindgen cannot express: cpumask/nodemask
macro operations (`cpumask_first/and/or/andnot/weight/clear/set/test_and_clear`,
`node_isset/nodes_andnot` family), topology accessors (`cpu_to_node`,
`topology_cluster_cpumask`), `zalloc_cpumask_var`/`free_cpumask_var` and the
`cpumask_var_t` array allocation wrapper over `kzalloc_objs`, `kfree`, `sort`,
`data_race(cpu_present_mask)` (the data-race annotation lives inside
`rust_helper_grp_cpu_present_mask()`, matching upstream exactly), and the
per-callsite `WARN_ON_ONCE` emission helpers. All grouping logic, allocation-ratio
arithmetic, iteration control flow, unwind ordering, and failure paths are Rust.

Documented implementation-strategy differences:

1. `WARN_ON_ONCE` call sites cannot share one static in Rust without collapsing
   upstream's per-callsite once-ness; the artifact uses four dedicated `AtomicBool`
   statics, one per upstream call site, with emission through a helper — exact
   upstream per-site semantics.
2. Overflow-panicking arithmetic is re-expressed with `wrapping_mul`/`wrapping_add`/
   `wrapping_sub` because the validation kernel builds Rust with overflow checks;
   the bit patterns are identical to C unsigned arithmetic in every defined input
   range, which is what upstream relies on.
3. `cpumask_var_t` is `[cpumask; 1]` under bindgen; locals use `.as_mut_ptr()`/
   `.as_ptr()` and array elements are reached through typed pointer arithmetic —
   representationally identical, no semantic difference.

## Stage 1: structural/independent review

Independent reviews are preserved under `audit/` with adjudication in
`audit-adjudication.md`. The round-1 audit of the initial draft found two MAJOR
items (overflow-panicking arithmetic; WARN_ON_ONCE call-site collapsing) plus
minor items; all valid findings were corrected before validation and the
corrections are confirmed in the final review. The final post-correction
independent review (`audit/final-post-correction-review.md`) reports **NO
FINDINGS** across every function, the export surface, visibility, the comparator,
and the helper primitive boundary.

## Stage 2: build validation in Devin cloud

All compilation and execution were performed in Devin cloud sandbox
`dd00dd070e0c480fa6bc3fee932caa76`; no kernel compilation or QEMU execution was
performed locally.

- Build tree `/home/ubuntu/simd-dim-net-clean-build`, source tree
  `/home/ubuntu/simd-dim-next-tree` (post-0144 plus only patch 0145 content).
- Final build: zero compiler warnings, zero compiler errors; `grep -cE "warning"`
  count 0 in the final build log (`bzImage ready (#13)`).
- Effective validation configuration: `CONFIG_RUST=y`, `CONFIG_SMP=y`,
  `CONFIG_KUNIT=y`, `CONFIG_NET=y`, `CONFIG_DIMLIB=y`; `CONFIG_NUMA` unset,
  `CONFIG_BLOCK` unset.
- Final bzImage SHA256 `2d55be957cbb922a3553eb670ffa3229fb46d90d46be3836c668b086e1bb22cb`.
- Object/archive evidence: `vmlinux.a` contains `lib/group_cpus_rust.o` and no
  `lib/group_cpus.o`; `nm` shows exactly one `T group_cpus_evenly` in `vmlinux`.
  (A `lib/group_cpus.o` file present in the build directory is a stale
  pre-migration byproduct, verified not an archive member.)
- A mid-batch regression was root-caused and fixed, not suppressed: the build
  config had silently lost `CONFIG_NET` (asn1-era config drift), breaking the
  batch-0143 dim helper linkage of `rtnl_lock`/`rtnl_unlock` at final link. The
  correct net-enabled validation config was restored from the proven
  `bindgen-control-build` lineage and verified (`CONFIG_NET=y`, `CONFIG_RUST=y`,
  `CONFIG_DIMLIB=y`); the evidence in this file is from the corrected config only.

## Stage 2: QEMU/KUnit runtime validation

The exact final bzImage booted under QEMU (`qemu-group-cpus.log`):

- reached `INITRAMFS_ALIVE`/`KERNEL_VERSION_END`/`INITRAMFS_TESTS_COMPLETE`;
- KUnit aggregate: 251 suites, **1653 pass / 0 fail / 28 skip / 1681 total**, zero
  `not ok` lines;
- embedded `group_cpus_rust` suite: **pass 4 / fail 0 / skip 0 / total 4**
  (`ok 121 group_cpus_rust`), covering the upstream-documented
  coverage/disjointness guarantee of the exported function (all CPUs covered, no
  CPU in multiple groups) for numgrps 1, 2, and 16 (the over-allocation path),
  plus the numgrps==0 NULL edge case;
- zero `BUG:`, zero `WARNING:`, zero `Oops`; the two `panic` string matches are the
  `panic=-1` kernel command line, not runtime events.

## Stage 2: export matrix

`Module.symvers` in the final build contains exactly:

```
group_cpus_evenly  vmlinux  EXPORT_SYMBOL_GPL
```

matching upstream's single `EXPORT_SYMBOL_GPL(group_cpus_evenly)` (upstream line
585) with no additional or missing exports.

## Validation-scope limitations (honestly disclosed)

1. `CONFIG_NUMA` is off in the validation configuration, so the multi-node
   spreading paths are compile-validated and source-verified but not runtime-
   exercised on a multi-node topology; the embedded tests exercise the real
   exported function on the boot VM's actual topology.
2. `CONFIG_BLOCK` is unset in the validation configuration, so the sole in-tree
   consumer (`block/blk-mq-cpumap.c`) is not linked; the embedded KUnit suite
   drives the exported API directly instead. This mirrors the accepted precedent
   in the percpu-refcount batch (`CONFIG_AIO`/`CONFIG_IO_URING` unset there).
3. 32-bit/non-x86 validation, lockdep configurations, loadable-module behavior,
   fuzzing, and performance parity remain unclaimed.

## Stage 3: rolling reconstruction proof

`tools/reconstruct_baseline.py` (full-series strict mode) run against the committed
series including patch 0145: **status PASS, zero errors** — 163/163 artifact rows
verified byte-exact, 160/160 deleted upstream C sources absent, 67/67 integration
control files byte-exact, 116 patches applied with observed patch failures exactly
matching the 8 documented expected anchor-collision cases
(`reconstruction-0145-summary.json`). The proof initially FAILED for a bookkeeping
reason unrelated to the artifacts: the batch-0144 commit had not added 0144 to the
manifest `patch_series` array, so strict reconstruction never applied it; this was
root-caused, fixed in commit `9161bd5` (series/manifest verified mechanically
identical, 116 entries), and the passing proof postdates the fix.

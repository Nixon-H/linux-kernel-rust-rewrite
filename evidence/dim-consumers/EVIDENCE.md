# Evidence: `lib/dim/net_dim.c` and `lib/dim/rdma_dim.c` Rust migration

Date: 2026-12-22
Baseline: Linux 7.3.7
Branch context: `zcode/parallel-lib-batch-20261205` after patch `0142-simd-dim-rust.patch`
Integration patch: `kernel-integration/linux-7.3.7/0143-dim-consumers-rust.patch` (59,347 bytes, SHA256 `46831a2cdcc66f53d88ddd60798ec9bc85e719b66e13951fbb812173818cdbe1`)

## Scope and non-scope

Migrated implementation files:

| Upstream source | Upstream SHA256 | Rust artifact | Artifact SHA256 |
|---|---|---|---|
| `lib/dim/net_dim.c` (9,438 bytes) | `298708719100dfbbd940882c49bf4d02aba491d256c3758bc2cf06000c7eedde` | `kernel-rust/lib/dim/net_dim.c.rs` (29,716 bytes) | `30666f444c7ed758139b93a802b57bcd2a1beafee98d08832214d80083ac073c` |
| `lib/dim/rdma_dim.c` (2,642 bytes) | `96ec928b798778aae3718e9991414fc1b7146e12951db1a0d0d697ea420e3d32` | `kernel-rust/lib/dim/rdma_dim.c.rs` (12,753 bytes) | `80ebab65b0518dcc8b581b6030a876ff05618bd89d32c6cc77c1b106f8974460` |

After this batch the entire `dimlib` composite (`dim_rust.o net_dim_rust.o rdma_dim_rust.o`) is Rust; `dim_kunit.o` remains upstream's own unmodified C test object exactly as before. This batch does not migrate any DIM consumer driver (mlx, RDMA NICs, netdevs); those remain consumers through the unchanged exported ABI.

## Exact integration boundary

The patch:

1. changes `dimlib-y := dim_rust.o net_dim.o rdma_dim.o` to `dimlib-y := dim_rust.o net_dim_rust.o rdma_dim_rust.o`;
2. deletes upstream `lib/dim/net_dim.c` and adds `lib/dim/net_dim_rust.rs`;
3. deletes upstream `lib/dim/rdma_dim.c` and adds `lib/dim/rdma_dim_rust.rs`;
4. adds primitive-only `rust/helpers/dim.c` and its alphabetical include in `rust/helpers/helpers.c`;
5. adds primitive `rust_helper_schedule_work` to `rust/helpers/workqueue.c`.

A full recursive diff of the pre-batch reconstruction against the validated tree contains exactly these eight file differences and nothing else. There is no C implementation of net_dim/rdma_dim logic, no C fallback object, no C export shim, and no module metadata anywhere in the artifacts. The C helpers are restricted to operations bindgen cannot express: typed `net_device` field access (the struct is opaque in bindings), RCU assign/dereference ordering (the dereference must happen inside the helper so the dependent read carries the ordering), `rtnl_dereference` including its lockdep assertion, `kmemdup` with allocation hooks, `kfree_rcu` member-offset machinery, `INIT_WORK`, `READ_ONCE`/`WRITE_ONCE`, `rtnl_lock/unlock`, and a `sizeof(struct net_device)` constant used only by embedded tests. All moderation logic, state machines, profile tables, arithmetic, and failure-path control flow are Rust.

## Stage 1: structural/independent review

Reviews and adjudication are preserved under `audit/` and `audit-adjudication.md`. Valid corrections before acceptance:

- an RCU semantic defect caught in self-review before compile: passing an `__rcu` profile pointer by value into a dereference helper would perform the load in Rust without RCU ordering; the helpers were redesigned to receive the address of the pointer field so the dependent load happens inside the helper;
- `DIM_PROFILE_RX`/`DIM_PROFILE_TX` are `BIT()` macro forms not materialized by bindgen, so the exact values are spelled out with upstream references;
- the static profile tables required a `Sync` wrapper because `dim_cq_moder` embeds `rcu_head` raw pointers; the wrapper is justified because the shared tables are immutable and their zeroed rcu heads are never accessed (RCU only ever operates on the per-device `kmemdup` copies);
- the reborrow-style internal helpers were refactored to `&mut` references end-to-end after independent review feedback;
- one embedded KUnit test had a test-side logic defect (the tired-counter step was exercised while still parked on the left edge, where `DIM_ON_EDGE` is the correct result); caught by QEMU failure, corrected, and revalidated.

DeepSeek v4.1 Flash verification was attempted and remained quota-blocked (OpenCode Go HTTP 429, zero output); it is documented and not counted as evidence. Independent review evidence comes from separated Iceman swarm reviewer jobs with the disclosure in `audit-adjudication.md`.

## Stage 2: build validation in Devin cloud

All compilation and execution were performed in Devin cloud sandbox `dd00dd070e0c480fa6bc3fee932caa76`; no kernel compilation or QEMU execution was performed locally.

- Build tree `/home/ubuntu/simd-dim-net-clean-build`, source tree clean post-0142 `/home/ubuntu/simd-dim-next-tree` plus only patch 0143 content.
- Final build `#4` shape `make O=... LLVM=1 -j16`: zero compiler warnings, zero compiler errors, zero Rust warnings (`grep -ciE "warning|error"` count 0 in the final build log).
- Effective validation configuration includes `CONFIG_RUST=y`, `CONFIG_NET=y`, `CONFIG_DIMLIB=y`, `CONFIG_KUNIT=y`, `CONFIG_DIMLIB_KUNIT_TEST=y`.
- Final bzImage SHA256 `df9bad1930c7c52c00c235b113679c5eb1a0e0439881d74907b11ada9488e94d`.
- Object/archive evidence: `lib/dim/built-in.a` members are exactly `dim_rust.o`, `net_dim_rust.o`, `rdma_dim_rust.o`, `dim_kunit.o`. (`net_dim.o`/`rdma_dim.o` files present in the build directory are stale pre-migration byproducts from before the Makefile change; they are not archive members and are not linked.)

## Stage 2: QEMU/KUnit runtime validation

The exact final bzImage booted under QEMU (`qemu-dim-consumers.log`):

- reached `INITRAMFS_ALIVE` and `INITRAMFS_TESTS_COMPLETE`;
- 146 top-level KUnit suites, aggregate 817 pass / 0 fail / 14 skip / 831 total;
- zero `not ok` lines anywhere in the boot log;
- zero panic/BUG/Oops/WARNING/call-trace/general-protection matches (the only case-insensitive substring hits are the `panic=-1` command line and the word `noops` in an unrelated test name);
- embedded `net_dim_rust` passed 5/5: exact profile-table contents and defaults, stats-comparison precedence (bandwidth → packets → events), step/parking/tired/edge state-machine behavior, start-measure ordering, and a full init/set/get/free lifecycle test exercising the real RCU/RTNL/kmemdup/kfree_rcu/workqueue paths against a zeroed `net_device`;
- embedded `rdma_dim_rust` passed 3/3: reference-scaled unsigned significant-diff arithmetic, step/stats comparison including edge behavior, and decision/start-measure control flow;
- upstream `dim` KUnit (unmodified `dim_kunit.o`) passed 2/2, confirming the Rust `dim` core continues to satisfy upstream's own tests with the Rust consumers linked.

## Stage 2: export surface

`Module.symvers` contains exactly the 13 upstream `net_dim` exports plus `rdma_dim`, each exactly once, all plain `EXPORT_SYMBOL` (non-GPL), matching the upstream export matrix exactly: `net_dim`, `net_dim_get_rx_moderation`, `net_dim_get_def_rx_moderation`, `net_dim_get_tx_moderation`, `net_dim_get_def_tx_moderation`, `net_dim_init_irq_moder`, `net_dim_free_irq_moder`, `net_dim_setting`, `net_dim_work_cancel`, `net_dim_get_rx_irq_moder`, `net_dim_get_tx_irq_moder`, `net_dim_set_rx_mode`, `net_dim_set_tx_mode`, `rdma_dim`. No additional non-helper exports are introduced.

## Byte identity

The canonical repository artifacts are byte-identical to the files compiled and booted in the validated tree: SHA256 `30666f444c7ed758139b93a802b57bcd2a1beafee98d08832214d80083ac073c` (net_dim) and `80ebab65b0518dcc8b581b6030a876ff05618bd89d32c6cc77c1b106f8974460` (rdma_dim) match on both sides.

## Rolling reconstruction

Patch 0143 was generated by pairwise unified diff of exactly the eight intended file pairs. Reconstruction proof: a byte copy of the post-0142 reconstructed tree plus `patch -p1 < 0143-dim-consumers-rust.patch` completed with rc 0 and a zero-byte recursive diff (rc 0) against the validated tree, excluding only build outputs.

## Limitations (not claimed)

- No real DIM consumer driver executes in the validation configuration: there is no mlx/RDMA NIC or DIM-using netdev in the QEMU environment, so end-to-end interrupt-moderation behavior in a live driver is not claimed. The lifecycle KUnit test exercises the real allocation/RCU/RTNL/workqueue machinery against a zeroed `net_device`, which is strong but not identical to a live driver.
- The `DIM_APPLY_NEW_PROFILE` work-scheduling edge is compile/link-validated and logic-reviewed but not runtime-executed, because driving it requires a fully initialized consumer workqueue context.
- Upstream failure-path quirks are preserved deliberately (e.g. `dev->irq_moder` is not cleared on allocation failure or after free, matching upstream exactly); this is fidelity, not an endorsement of the upstream pattern.
- 32-bit/non-x86 validation, loadable-module behavior, fuzzing, sanitizer/fault-injection coverage, and performance parity remain unclaimed.

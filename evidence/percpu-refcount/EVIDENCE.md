# Evidence: `lib/percpu-refcount.c` Rust migration

Date: 2026-12-22
Baseline: Linux 7.3.7
Branch context: `zcode/parallel-lib-batch-20261205` after patch `0143-dim-consumers-rust.patch`
Integration patch: `kernel-integration/linux-7.3.7/0144-percpu-refcount-rust.patch` (57,517 bytes, SHA256 `5b8e6982649abb25f10e6f8a59b143afb6abddf88f7a55b41c465a435e3119d7`)

## Scope and non-scope

Migrated implementation file:

| Upstream source | Upstream SHA256 | Rust artifact | Artifact SHA256 |
|---|---|---|---|
| `lib/percpu-refcount.c` (11,521 bytes) | `6e78c6f979accdd2204edcaeec4ab64812967e26d9f702ae8ae52264371b6476` | `kernel-rust/lib/percpu-refcount.c.rs` (34,491 bytes integrated copy) | `4000e3805ae849c7f2a5ab114ab785e3fba26a8993d73b9dd3e6a1e3d35d4e95` |

This batch migrates the percpu refcount core machinery: initialization, exit, atomic/percpu mode switching with RCU-callback count collection, kill/confirm/resurrect lifecycle, and exact internal copies of the header-inline fast-path semantics the implementation itself uses. The header-inline public fast-path API in `include/linux/percpu-refcount.h` (`percpu_ref_get/put/tryget*`, `percpu_ref_kill`, `percpu_ref_is_dying`) remains a separate header inventory row and is not claimed here; consumers continue using the unchanged C inlines against the migrated exported functions, exactly as upstream.

## Exact integration boundary

The patch:

1. changes `percpu-refcount.o` to `percpu-refcount_rust.o` in `lib/Makefile`;
2. deletes upstream `lib/percpu-refcount.c` and adds `lib/percpu-refcount_rust.rs`;
3. adds primitive-only `rust/helpers/percpu_ref.c` and its alphabetical include in `rust/helpers/helpers.c`.

A full recursive diff of the pre-batch reconstruction against the validated tree contains exactly these five file differences and nothing else. There is no C implementation of refcount logic, no C fallback object, no C export shim, and no module metadata anywhere in the artifacts. The C helpers are restricted to operations bindgen cannot express: `__alloc_percpu_gfp`, `per_cpu_ptr` resolution, `cpu_possible`, `this_cpu_add/sub`, `atomic_long_*` operations, `atomic_inc_return`, `READ_ONCE`/`smp_store_release` for `unsigned long`, `call_rcu_hurry`, the waitqueue wait/wake primitives, `spin_lock/unlock_irq`, `might_sleep`, and exact `WARN_ON_ONCE`/`WARN_ONCE`/`BUG_ON`/diagnostic operations. All refcount state machine logic, arithmetic, mode transitions, RCU callback chains, and failure-path control flow are Rust.

Documented implementation-strategy differences (in the artifact header):

1. `DECLARE_WAIT_QUEUE_HEAD` cannot be statically self-referential in Rust; the waitqueue head storage starts zeroed and its list head is self-linked exactly once inside the first `percpu_ref_init` call, serialized by `percpu_ref_switch_lock` (double-checked). Every wait usage requires a previously initialized ref, so initialization strictly happens-before any use; behavior is equivalent for all defined call sequences.
2. Static lock/waitqueue storage is zero-initialized, valid only in configurations without `CONFIG_DEBUG_SPINLOCK`/`CONFIG_PREEMPT_RT`/lockdep; the validation configuration satisfies this (verified: no `CONFIG_DEBUG_SPINLOCK`, `CONFIG_PROVE_LOCKING` unset), and other configurations require separate validation, exactly as documented for `lib/once.c.rs`.
3. `pr_debug`/`pr_err` diagnostic strings are helper-relative; diagnostic output only, no logic change.

## Stage 1: structural/independent review

Independent reviews are preserved under `audit/` with adjudication in `audit-adjudication.md`. The semantics audit found no CRITICAL/MAJOR defects; its ten MINOR items are adjudicated in writing (most are exact-replication misreadings refuted against the upstream macro text, the rest deliberate documented differences). The integration audit's two elevated findings were refuted with evidence: bindgen renames the `ref` field to `ref_` because `ref` is a Rust keyword (layout unchanged, proven by compilation and runtime RCU-callback execution), and `mem_dump_obj` is a bindgen-visible exported symbol requiring no helper.

Valid corrections before acceptance:

- export-type defect caught by the export-matrix check: all nine upstream exports are `EXPORT_SYMBOL_GPL`; the initial artifact used the plain export macro and was corrected before acceptance;
- an `init_dead` lifecycle test defect caught by QEMU failure: the test wrongly expected release to fire after reinit+put, but exact upstream semantics revive an `INIT_DEAD`-only ref into percpu mode (documented upstream: "same state as when it finished `percpu_ref_init()` ignoring `PERCPU_REF_INIT_DEAD`"), where a plain put only decrements the per-cpu counter; the corrected test exercises the true kill/confirm/count-collection path and passes;
- warning-semantics defects caught in self-review before compile: unconditional `WARN_ON(true)` placeholders were replaced with exact `WARN_ON_ONCE`/`WARN_ONCE` helpers before any validation counted;
- bitfield accessor type corrections (Rust `bool`, not integer) found by compile iteration;
- verification-model substitutions documented: `stealth/tinsel-alpha` was removed by OpenRouter entirely (HTTP 404 model-unavailable), `google/gemma-4-31b-it:free` remained rate-limited (HTTP 429), and the completed independent review evidence comes from `openrouter/free` auto-routed jobs. DeepSeek v4.1 Flash remains quota-blocked and is not counted as evidence.

## Stage 2: build validation in Devin cloud

All compilation and execution were performed in Devin cloud sandbox `dd00dd070e0c480fa6bc3fee932caa76`; no kernel compilation or QEMU execution was performed locally.

- Build tree `/home/ubuntu/simd-dim-net-clean-build`, source tree clean post-0143 `/home/ubuntu/simd-dim-next-tree` plus only patch 0144 content.
- Final build: zero compiler warnings, zero compiler errors, zero Rust warnings (`grep -ciE "warning:|error:"` count 0 in the final build log).
- Effective validation configuration includes `CONFIG_RUST=y`, `CONFIG_SMP=y`, `CONFIG_KUNIT=y`; no `CONFIG_DEBUG_SPINLOCK`, no `CONFIG_PREEMPT_RT`, no `CONFIG_PROVE_LOCKING`.
- Final bzImage SHA256 `110b4e89401262d8b87dd138e50bca6ea755ad4ddd682026f2c7b0b8a2e50c06`.
- Object/archive evidence: `lib/built-in.a` contains `percpu-refcount_rust.o` and no `percpu-refcount.o`. (A `percpu-refcount.o` file present in the build directory is a stale pre-migration byproduct; it is not an archive member and is not linked.)

## Stage 2: QEMU/KUnit runtime validation

The exact final bzImage booted under QEMU (`qemu-percpu-refcount.log`):

- reached `INITRAMFS_ALIVE` and `INITRAMFS_TESTS_COMPLETE`;
- aggregate KUnit 821 pass / 0 fail / 14 skip / 835 total;
- zero `not ok` lines anywhere in the boot log;
- zero panic/BUG/Oops/WARNING matches other than the benign `panic=-1` command line and unrelated test-name substrings;
- embedded `percpu_refcount_rust` passed 4/4: atomic-mode init/get/put lifecycle with exact zero-count release semantics; `INIT_DEAD` zero-state plus reinit/revive through the real kill/confirm/RCU count-collection path; kill-and-confirm collection with an outstanding percpu reference (exact bias arithmetic verified end-to-end); and the atomic→percpu→atomic mode cycle including synchronous collection. The lifecycle tests execute the real percpu allocator, RCU callback machinery, waitqueue wakeups, and spinlock paths;
- a repeated boot of the same final binary also passed 4/4 with zero failures (timing-hardened poll budget of 10s for boot-time RCU grace-period delays; correct implementations complete within milliseconds);
- export matrix verified in `Module.symvers`: exactly the nine upstream exports, each exactly once, all `EXPORT_SYMBOL_GPL`, matching upstream exactly. No additional non-KUnit exports are introduced.

## Byte identity

The canonical repository artifact is byte-identical to the file compiled and booted in the validated tree: SHA256 `4000e3805ae849c7f2a5ab114ab785e3fba26a8993d73b9dd3e6a1e3d35d4e95` matches on both sides. The helper file is byte-identical on both sides: SHA256 `d931b11aa30fb6ddeb7a0101b859f9b84f70ef13f52f6b4641329cb83adf1701`.

## Rolling reconstruction

Patch 0144 was generated by pairwise unified diff of exactly the five intended file pairs. Reconstruction proof: a byte copy of the post-0143 reconstructed tree plus `patch -p1 < 0144-percpu-refcount-rust.patch` completed with rc 0 and a zero-byte recursive diff (rc 0, 0 bytes) against the validated tree, excluding only `.git`.

## Limitations (not claimed)

- No real percpu-refcount consumer stress is claimed: the validation configuration has `CONFIG_AIO` and `CONFIG_IO_URING` unset, so live consumer concurrency (ioctx teardown, blk-cgroup, loop) is not exercised end-to-end; the embedded tests drive the exported API and the real RCU/waitqueue/percpu machinery directly, which is strong but not identical to contended multi-CPU consumer load.
- The SMP runtime evidence is limited: the harness requests `-smp 2` but prior audits found archived logs generally activate only CPU0; treat results as CPU0 runtime evidence plus SMP-enabled compile/link coverage, not multi-CPU races exercised.
- The mode-switch and kill paths are validated on a quiet boot-time system; contention between concurrent get/put and switching is compile/logic/review validated but not stress-tested.
- The `WARN_ONCE`/`mem_dump_obj` underflow diagnostic path is unreachable in correct operation and is compile/logic validated only.
- 32-bit/non-x86 validation, `CONFIG_DEBUG_SPINLOCK`/`PREEMPT_RT`/lockdep configurations, loadable-module behavior, fuzzing, and performance parity remain unclaimed.

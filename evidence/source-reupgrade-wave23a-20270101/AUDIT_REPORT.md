# kernel/rcu/tree Rust-port audit report

Date: 2027-01-02 (wave-24a validation pass)
Artifacts:
- oracle: `oracle-tree.o`, sha256 `83bf22767a3bdcad924b87b693dc8cf16c12c50fb6a63218cfe9a23758a30e1c`
- final localized Rust object: `tree.c.o` in this evidence directory (compiled as `/tmp/tree-validate/tree.c.o`), sha256 `07f01ba7496e0d7db095fa7a9b7c20e8bf4fa4c9b8c09c44a9deb3eef1e383ec`
- canonical crate root: `kernel-rust/kernel/rcu/tree.c.rs`; integrated source copy: `/home/nixon/kernel-build-env/tree/kernel/rcu/tree_rust.rs`

This report now covers both the object/source semantics audit and the final quick/soak runtime verdict. The runtime-driven expedited-work lifetime repair is documented in section 3.1 and `runtime/RUNTIME_CRASH_ROOT_CAUSE.md`.

## 1. Configuration and compile gate

Relevant fixed-configuration facts from the migration build:

- `CONFIG_TREE_RCU=y`, non-preemptible tree RCU, `CONFIG_NR_CPUS=2`.
- One-level/one-node RCU geometry in this config: `RCU_NUM_LVLS=1`, `NUM_RCU_NODES=1`; the root node is the only leaf node and covers CPUs 0..1.
- `CONFIG_PREEMPT_COUNT=y`, `CONFIG_RCU_STALL_COMMON=y`, `CONFIG_RCU_CPU_STALL_TIMEOUT=21`.
- `CONFIG_RCU_NOCB_CPU` absent/off, `CONFIG_RCU_LAZY` off, `CONFIG_RCU_BOOST` off, `CONFIG_NO_HZ_FULL` off, `CONFIG_DEBUG_OBJECTS` off, `CONFIG_PROVE_RCU` off, `CONFIG_BUG` off, lockdep proper off.
- `CONFIG_IRQ_WORK` is present; `CONFIG_RCU_CPU_STALL_CPUTIME` is not.
- Build configuration records `CONFIG_RUSTC_VERSION_TEXT="rustc 1.100.1 (20ddd0171 2026-11-25)"`; the standalone compile wrapper sources the migration environment and sets `RUSTUP_TOOLCHAIN=1.100.1`.

Final standalone compile command/result is preserved in `final-compile.log`:

- rustc/kbuild compile completed with zero warnings.
- 123 oracle-local symbols were localized.
- output: `COMPILE CLEAN: /tmp/tree-validate/tree.c.o`.

The localization mechanism was independently checked: the generated list derived from oracle-local exact names intersected with Rust emissions exactly matches the 123 names in the integrated `rust-localize/tree_rust.list`. The additional local symbols in the Rust object are already local and require no objcopy action.

## 2. Interface gate

`final-interface.json` is a full-match result:

```json
{
  "match": true,
  "shim_contamination": [],
  "missing_defined": [],
  "extra_defined_flagged": [],
  "missing_undefined": [],
  "extra_undefined": [],
  "extra_undefined_flagged": [],
  "binding_mismatches": [],
  "pristine_defined_count": 366,
  "rust_defined_count": 286
}
```

The only unflagged extra defined symbols are three Rust-mangled crate-local zero-sized lockdep-key objects. `data/oracle-accepted/kernel_rcu_tree.accepted` documents all 17 oracle-local noise symbols accepted by the gate:

- four `__func__` labels,
- seven zero-sized `__key.*` labels,
- four compiler-generated initcall record labels,
- `gp_state_names`,
- `state_char.17`.

The acceptance is evidence-backed rather than cosmetic:

- `rcu_fwd_progress_check` and `rcu_watching_snap_recheck` occur as standalone NUL-terminated strings in Rust `.rodata.str1.1`; `sync_rcu_do_polled_gp` and `sanitize_kthread_prio` are folded byte-exactly into their complete printk format strings.
- `state_char.17` is exactly `RSDTtXZPI\0` in both objects.
- `gp_state_names` is a nine-entry pointer table in both objects. Relocation targets decode to the same strings in the same order: `RCU_GP_IDLE`, `RCU_GP_WAIT_GPS`, `RCU_GP_DONE_GPS`, `RCU_GP_ONOFF`, `RCU_GP_INIT`, `RCU_GP_WAIT_FQS`, `RCU_GP_DOING_FQS`, `RCU_GP_CLEANUP`, `RCU_GP_CLEANED`.
- Both objects have `.initcallearly.init` size 12 with three PC32 records and `.initcall4.init` size 4 with one PC32 record. Record bytes are all zero before relocation in both. Oracle uses section-plus-addend relocations after localization; Rust names the target functions directly. Slot order and final target functions match: `rcu_spawn_gp_kthread`, `check_cpu_stall_init`, `rcu_sysrq_init`, and `init_rcu_stall_sysctl`.

## 3. Validation fixes made during this audit

Three fidelity defects were found and corrected before the final object used here:

1. `kernel-rust/kernel/rcu/tree_plugin.rs:13` — `rcu_rdp_is_offloaded()` now returns compile-time `false` in the active configuration. Upstream `rcu_segcblist_is_offloaded()` is `IS_ENABLED(CONFIG_RCU_NOCB_CPU) && flag-test`; the old Rust version omitted the config conjunct and read the flag anyway. The fix is exact for the active non-NOCB build and also removes dead runtime flag tests.
2. `kernel-rust/kernel/rcu/tree_plugin.rs:161` — `rcu_watching_snap_recheck()` no longer coalesces all `jiffies` reads into one temporary. Upstream performs independent volatile jiffies samples at each comparison/store. The final Rust object now has seven `jiffies` relocation references in this function, exactly the same count as the oracle.
3. `kernel-rust/kernel/rcu/tree_exp.rs:616` — `synchronize_rcu_expedited()` now preserves the stack-allocated `struct rcu_exp_work` lifetime across the asynchronous kthread handoff with a semantically inert volatile completion-time read of `rew.rew_s`. See section 3.1; without this anchor, LLVM reused the queued work-item bytes for the wait-queue entry and the first quick boot crashed in `rcu_exp_gp_kthr`.

All fixes compile warning-free and the canonical/tree copies are byte-synchronized.

## 3.1 Runtime-driven expedited-work lifetime repair

The first quick SMP2 boot of the otherwise final pre-repair kernel crashed deterministically in `rcu_exp_gp_kthr` after 77 KUnit suites / 603 passes. `kthread_worker_fn` executed `call *0x10(%rbx)` with a corrupted `kthread_work.func` pointer and jumped into `.data`. The pre-repair disassembly showed that `rew` and the later wait-queue entry both began at `%rsp` in `synchronize_rcu_expedited()`: LLVM had ended the Rust local's live range after queueing and reused its storage even though the worker still had the object queued.

Upstream C gives the function-scope `rew` storage for the whole activation. The Rust port now mirrors that required storage lifetime explicitly. The final disassembly allocates disjoint storage: `rew` at `%rsp+0x08..0x37`, the wait-queue entry at `%rsp+0x38..0x5f`, with the volatile anchor after `mutex_unlock`. The added read is semantically inert because completion implies the worker has already consumed `rew_s` and neither the callback nor the kthread worker writes the object afterward. Full evidence, sequence-lifetime reasoning, object hashes, and before/after disassembly excerpts are in `runtime/RUNTIME_CRASH_ROOT_CAUSE.md`, `runtime/synchronize_rcu_expedited-prefix.objdump.txt`, and `runtime/synchronize_rcu_expedited-runtimefix.objdump.txt`.

## 4. Per-function extern-reference scan

Methodology: `final-extern-ref-set-diff.txt` compares relocation-reference sets within each common function, not merely object-level undefined symbols. Compiler noise thunks are excluded. `final-extern-ref-full-common.txt` preserves the complete common reference multisets for the 25 functions with presence differences.

### 4.1 Classification of every presence difference

| function | verdict and evidence |
|---|---|
| `call_rcu` | Accepted inlining-boundary representation. Oracle calls object-local `rcu_is_watching()` at two sites; LLVM inlines it in Rust, exposing `__preempt_count`, `context_tracking`, and `preempt_schedule_notrace_thunk`. Source/disassembly comparison shows the same ordering: store callback fields, save/disable interrupts, conditional early-boot cblist init, overload accounting, segcblist enqueue, watching check/conditional `invoke_rcu_core`, interrupt restore, then the overload/GP-acceleration tail. The core segcblist and locking calls are common. See `tree_core.rs:1982` and `:2039`. |
| `force_qs_rnp` | Accepted inlining-boundary representation. The extra `const_current_task` is the task-state read inside the inlined `cond_resched_tasks_rcu_qs()` composition; oracle leaves that helper out-of-line. Lock/unlock, per-cpu scan, and `resched_cpu` references are unchanged. |
| `invoke_rcu_core` | Accepted percpu-lowering/CSE representation. Oracle direct `%gs` accesses hide `this_cpu_off`; Rust uses the upstream `this_cpu_ptr` composition (`this_cpu_off` plus static template address) for rcuc fields. Rust reloads `current` where GCC CSEs one copy. cpu-online test, softirq selection, IRQ save/restore, has_work store, current-task comparison, status test, and wake-up logic match. See `tree_core.rs:629`. |
| `rcu_all_qs` | Accepted inlining-boundary representation. `rcu_momentary_eqs()` is inlined at the heavy-QS call site, exposing `context_tracking` and `const_current_task`. The urgent-QS acquire test, clear, optional heavy-QS IRQ-protected momentary EQS, lightweight `rcu_qs`, and preempt enable/schedule edges match. See `tree_plugin.rs:318`. |
| `rcu_barrier` | Accepted small-config cpumask lowering. Rust's `for_each_possible_cpu`/`cpumask_next` loop references runtime `nr_cpu_ids`; GCC uses constant-width bit scanning for `NR_CPUS=2`. Possible CPUs are never numbered at or above `nr_cpu_ids`, so the bounded scans are equivalent. Mutex, sequence start/end, barrier lock, completion, IPI, retry sleep, acquire snapshot, and per-cpu callback scan backbone match. See `tree_sync.rs:404`. |
| `rcu_core` | Accepted helper-inlining representation. LLVM inlines `rcu_jiffies_till_stall_check()` into the `rcu_check_gp_start_stall()` edge, exposing direct `rcu_cpu_stall_timeout` reads/writes. Oracle emits a call to the exported helper. The clamp/writeback semantics are the same; all callback-list, locking, timing, and current/preempt references otherwise line up. |
| `rcu_cpu_kthread_should_run` | Accepted pure percpu-lowering representation. Oracle reduces the one-byte `this_cpu_read(rcu_data.rcu_cpu_has_work)` to a direct `%gs` load with no extern references. Rust uses `this_cpu_ptr` and therefore references `this_cpu_off`; both read offset `0x16c` of the same 560-byte percpu object. See `tree_core.rs:1838`. |
| `rcu_exp_handler` | Accepted inlining-boundary representation. LLVM inlines both `rcu_is_cpu_rrupt_from_idle()` (exposing `context_tracking`) and `rcu_report_exp_rdp()` (exposing `_raw_spin_lock_irqsave`); oracle tail-calls object-local helpers. The expmask/grpmask guard, already-requested guard, preempt/BH-enabled predicate, immediate report versus `rcu_exp_need_qs()` decision, and release-ordered urgent-QS publication match. See `tree_exp.rs:575`. |
| `rcu_exp_jiffies_till_stall_check` | Accepted direct-inline representation. Rust's exported function itself inlines the normal timeout helper, hence direct `rcu_cpu_stall_timeout` references in addition to the expected expedited-timeout references. The zero/negative clamp and writeback semantics match upstream. See `tree_stall.rs:155`. |
| `rcu_exp_wait_wake` | Accepted with a documented cold-diagnostic simplification. The functional GP wait/wake path is intact: swait timeout loop, emergency-console enter/exit, stall timeout recalculation, `panic_on_rcu_stall`, mutex serialization, expedited sequence end, per-node `exp_seq_rq` update under `exp_lock`, full memory barrier, wake-up, mutex unlock. Oracle-only cpumask/percpu references belong to the detailed expedited-stall pretty-printer; Rust's simplified diagnostics scan via `nr_cpu_ids` and omit some pretty-printed suffixes and the internal blocked-node hierarchy dump. `rcu_stall_is_suppressed()` inlining exposes suppression/boot variables. The `finish_swait`/`prepare_to_swait_event` multiplicity is loop-layout duplication of one logical swait composition, not multiple simultaneous waits. See `tree_exp.rs:454`, `:516`, and `:537`. |
| `rcu_force_quiescent_state` | Accepted percpu-lowering representation. The extra `this_cpu_off` is from current-CPU rdp access in the inlined snapshot/report path; lock/trylock/unlock shape is otherwise unchanged. |
| `rcu_fwd_progress_check` | Accepted percpu-access representation. Extra `this_cpu_off`/`__per_cpu_offset` are explicit base/offset calculations LLVM did not fold into direct percpu forms. Print, preempt, possible-mask, and jiffies references match. |
| `rcu_gp_cleanup` | Accepted helper-inlining representation. Extra `const_current_task` is the task-state read in the inlined `cond_resched_tasks_rcu_qs()` edge. GP cleanup locks, completion, jiffies, percpu accesses, and work queueing are common. |
| `rcu_gp_fqs_loop` | Accepted timeout-helper inlining. `rcu_jiffies_till_stall_check()` is inlined and exposes `rcu_cpu_stall_timeout`; the FQS sleep/timeout, swait, lock, first-FQS/backoff, and forced-QS control flow is unchanged. Current-task count differences are compiler CSE of the same waiting-condition composition. |
| `rcu_gp_init` | Accepted timeout/helper inlining. `rcu_jiffies_till_stall_check()` exposes `rcu_cpu_stall_timeout`; `const_current_task` comes from the inlined cond-resched/QS composition. GP-sequence/mask initialization locking structure is unchanged. |
| `rcu_init` | Accepted small-config cpumask/percpu lowering. Rust performs more explicit `nr_cpu_ids` loop bounds and one `this_cpu_off` composition; oracle uses constant-width masks/direct percpu forms in more places. Exactly 26 `_printk` references occur in both objects, and the initializer/export/workqueue/softirq/early-test call set matches. |
| `rcu_note_context_switch` | Accepted inlining-boundary representation. `rcu_momentary_eqs()` is inlined, exposing `context_tracking`; current-task count differences are CSE. Lightweight QS, urgent-QS acquire/clear/heavy-QS branch, and tasks-QS update ordering match. See `tree_plugin.rs:341`. |
| `rcu_preempt_deferred_qs` | Accepted helper-inlining representation. In the non-preemptible flavor the function only tests `cpu_no_qs.b.exp` and calls `rcu_report_exp_rdp`. Oracle tail-calls that object-local helper; LLVM inlines it, exposing the node-lock `_raw_spin_lock_irqsave`. See `tree_plugin.rs:355` and `tree_exp.rs:186`. |
| `rcu_qs` | Same adjudication as `rcu_preempt_deferred_qs`: the extra lock reference is from inlining `rcu_report_exp_rdp`; the `.norm` clear and conditional `.exp` report match exactly. See `tree_plugin.rs:305`. |
| `rcu_report_qs_rdp` | Accepted dead-warning evaluation. With `CONFIG_BUG` off, upstream's standalone wrong-CPU `WARN_ON_ONCE` is a discarded pure condition; GCC eliminates it, while Rust retains the same percpu `cpu_number` load for fidelity. It does not affect control flow. The lock-protected stale-GP check, `.norm` writeback, `core_needs_qs` clear, qsmask test, acceleration/urgency cleanup, and upward report order match. See `tree_core.rs:1333`. |
| `rcu_sched_clock_irq` | Accepted inlining/CSE representation after source/disassembly comparison. Oracle calls object-local `rcu_is_cpu_rrupt_from_idle`, `rcu_stall_is_suppressed`, `rcu_stall_kick_kthreads`, `print_cpu_stall_info`, `rcu_get_n_cbs_cpu`, and panic helpers. LLVM inlines several of them into the tick function, exposing `context_tracking`, stall suppression/boot variables, `rcu_cpu_stall_timeout`, boot-ended state, and more explicit percpu base calculations. Locking, emergency-console pairing, printk count, callback-list predicates, preempt/current/cpu-number references, QS handling, urgent/heavy-QS updates, and invoke-rcu-core decision remain aligned. See `tree_core.rs:1603`. |
| `rcu_spawn_gp_kthread` | Accepted small-config cpumask lowering (`nr_cpu_ids`) plus exact publication ordering. Source comparison confirms activity timestamps are written under the root lock before `smp_store_release(&rcu_state.gp_kthread, t)`, then unlock/wake and spawn the rnp/core/expedited threads. See `tree_core.rs:2644`. |
| `rcu_watching_snap_recheck` | Accepted inlining/CSE representation. The extra `context_tracking` is the inlined remote watching snapshot; `jiffies` count is now exactly 7 in both objects after the validation fix. `kernel_cpustat`/`kstat` count differences are base-address recomputation/CSE, not different counters: cpustat field offsets `0x10/0x18/0x20`, hardirq sum, ten-entry softirq sum, context-switch count, irq-work queueing, urgent/heavy-QS release publication, and resched timing all match. See `tree_plugin.rs:161`. |
| `sync_rcu_exp_select_node_cpus` | Accepted active-geometry cpumask-scan representation plus inlining. Rust scans CPU indexes bounded by `nr_cpu_ids` and tests masks, whereas oracle bit-scans the leaf mask. In this fixed config there is one root/leaf node with `grplo=0`, `grphi=1`, so the scan set is exactly CPUs 0..1 and no out-of-node shift wrap can participate. The upstream algorithm otherwise matches: node lock, self/offline mask handling, `ct_rcu_watching_cpu_acquire()` snapshot, offline idle retry with IPI/timeout, and final QS reporting. See `tree_exp.rs:384`. |
| `synchronize_rcu_normal` | Accepted GCC-clone-boundary representation. Oracle puts the completion initialization and wait in object-local `synchronize_rcu_normal.part.0`, so the extern scan of the parent shows only `__wait_rcu_gp`. The oracle `.part.0` clone itself references `__init_swait_queue_head` and `wait_for_completion`; Rust keeps the logic in the parent, producing exactly those two additional parent-function references. This is not an extra wait or extra completion. See `tree_sync.rs:199`. |

No presence difference is an unexplained external service, no shim symbol appears, and no required oracle extern disappears.

### 4.2 Count-only divergences

The scan's presence-only output hides relocation-count differences. The count-level samples in `final-extern-ref-full-common.txt` were reviewed and fall into these classes:

1. direct `%gs` percpu addressing versus explicit `this_cpu_off + static-template` composition;
2. object-local helper inlining, especially watching/stall/cond-resched/reporting helpers;
3. compiler CSE or reload of `current`, jiffies-independent state, percpu base addresses, and cpumask bases;
4. small-`NR_CPUS` constant-width bit scanning versus runtime `nr_cpu_ids` loop bounds;
5. LLVM tail/loop duplication, especially the swait loop in expedited wait;
6. diagnostic simplification confined to expedited stall pretty-printing.

The `jiffies` count in `rcu_watching_snap_recheck` is now exactly seven in both objects. This was deliberately preserved because jiffies is a volatile timing input, unlike ordinary compiler-CSEable state.

## 5. Memory-layout audit

The layout probe in `layout-probe.txt` was compared with Rust compile-time layout assertions in `tree_abi.rs` (assertions begin at lines 324 and 459) and with object symbols.

Key exact facts:

- `struct rcu_data` size 560 (`0x230`), same in both objects.
- `struct rcu_node` size 640 (`0x280`).
- `struct rcu_state` size 1280 (`0x500`).
- Both objects define local percpu object `rcu_data` in `.data..percpu..shared_aligned`, size 560, alignment 64; the raw 560 initial bytes are byte-identical.
- Representative `RcuData` offsets match: `cpu_no_qs` 0x10, `mynode` 0x20, `grpmask` 0x28, `watching_snap` 0x138, `rcu_need_heavy_qs` 0x13c, `rcu_urgent_qs` 0x13d, `barrier_seq_snap` 0x140, `rcu_cpu_kthread_task` 0x160, `rcu_cpu_kthread_status` 0x168, `rcu_cpu_has_work` 0x16c, `cpu` 0x228.
- Representative `RcuNode` offsets match: `lock` 0, `gp_seq` 8, `qsmask` 0x20, `expmask` 0x40, `grpmask` 0x70, `parent` 0x88, `exp_seq_rq` 0x188.
- Representative `RcuState` offsets match: `gp_kthread` 0x2d0, `gp_seq` 0x2c0, `barrier_mutex` 0x320, `barrier_cpu_count` 0x338, `barrier_completion` 0x340, `barrier_sequence` 0x360, `barrier_lock` 0x368, `expedited_sequence` 0x3a0.

The upstream `union rcu_noqs` representation is two byte fields plus a combined 16-bit view. Rust uses offset `+0x10` for `.norm` and `+0x11` for `.exp`, matching the oracle object accesses. Endianness/layout are therefore correct on x86_64.

## 6. Memory-ordering audit

The ordering primitives in `tree_abi.rs` are explicit and were checked against generated code:

- `smp_mb()` is exactly `lock addl $0,-4(%rsp)` on x86 (`tree_abi.rs:862`), the same instruction shape as oracle.
- `smp_load_acquire()` is volatile load followed by a compiler barrier (`:872`), correct on x86 TSO.
- `smp_store_release()` is compiler barrier followed by volatile store (`:879`), correct on x86 TSO.
- `ct_state_inc()` uses the same `lock xaddl` atomic RMW shape (`:1413`).
- `smp_mb__after_unlock_lock()` is a compile-time no-op on x86, matching upstream because x86 does not select the weak-release/acquire architecture option.

Specific ordering-critical paths checked:

1. `rcu_seq_start()` increments the sequence then executes a full barrier; `rcu_seq_end()` executes a full barrier before publishing the end value (`tree_abi.rs:1670` and `:1680`). Rust `rcu_seq_end` disassembly has the same locked stack-add fence as oracle.
2. `sync_exp_work_done()` executes `smp_mb()` after observing expedited-GP completion, pairing with `rcu_seq_end()` and ordering pre-/post-GP accesses (`tree_exp.rs:195`). The fence is present in the final Rust object.
3. `rcu_exp_gp_seq_end()` ends the polled and expedited sequences and then executes the consecutive-GP serialization `smp_mb()` (`tree_exp.rs:46`), exactly as upstream.
4. `rcu_exp_need_qs()` writes `.cpu_no_qs.b.exp` before `smp_store_release(&rcu_urgent_qs, true)` and then requests reschedule (`tree_exp.rs:565`), matching upstream's store-release ordering comment.
5. `rcu_report_exp_rdp()` clears `.cpu_no_qs.b.exp` under the node lock before the upward expedited report (`tree_exp.rs:186`).
6. `rcu_spawn_gp_kthread()` writes `gp_activity` and `gp_req_activity` under the root lock, then uses `smp_store_release` to publish `gp_kthread`, then unlocks and wakes the thread (`tree_core.rs:2644`). This is the upstream ordering edge.
7. `rcu_barrier()` uses sequence snap/start/end barriers, `smp_load_acquire` on `barrier_seq_snap`, completion initialization before callback entrainment, and the two-count completion protocol exactly as upstream (`tree_sync.rs:404`).
8. `ct_rcu_watching_cpu_acquire()` is a volatile read followed by compiler barrier (`tree_abi.rs:1405`), matching the acquire edge relied upon by expedited CPU selection.
9. `rcu_watching_snap_recheck()` writes `rcu_need_heavy_qs` before `smp_store_release` of `rcu_urgent_qs` (`tree_plugin.rs:161`), preserving upstream's ordering comment.
10. `rcu_all_qs()` rereads `rcu_urgent_qs` with `smp_load_acquire` before clearing it and deciding whether a heavy EQS is needed (`tree_plugin.rs:318`).

No missing hardware fence or lock operation was found. Most release/acquire edges compile to plain x86 loads/stores plus compiler barriers in both objects; that is architectural correctness, not omission.

## 7. Object-shape / byteverify adjudication

Final section sizes are in `final-size-A.txt`:

| section | oracle | Rust | adjudication |
|---|---:|---:|---|
| `.text` | 21509 | 23872 (+2363) | Accepted compiler-lowering growth. Main contributors are helper inlining/tail duplication in hot scheduler/GP paths, explicit percpu base composition, LLVM control-flow duplication, extra endbr64 entries, and the +43-byte expedited-work lifetime-preservation repair in `synchronize_rcu_expedited` (total delta for that function is +90 versus oracle). Largest positive function deltas include `rcu_sched_clock_irq` +500, `synchronize_rcu_normal` +235, `call_rcu` +141, `force_qs_rnp` +138, `rcu_gp_init` +136, `rcu_gp_fqs_loop` +131. These were source/disassembly adjudicated in section 4. `rcu_exp_wait_wake` is 207 bytes smaller because detailed stall diagnostics were simplified. |
| `.init.text` | 2119 | 2317 (+198) | Almost entirely `rcu_init` +209 from cpumask/percpu loop lowering and initializer branch layout; boot init only. Same 26 printk references and same initcall registration. |
| `.text.unlikely` | 1176 | 1498 (+322) | Fully cold diagnostic growth. The section consists of the same five cold functions in both objects (`show_rcu_node`, `rcu_dump_cpu_stacks`, `rcu_check_gp_kthread_starvation`, `rcu_check_gp_kthread_expired_fqs_timer`, `rcu_fwd_progress_check`); growth is dominated by cold diagnostic lowering, cpumask scan state machines, and LLVM branch duplication. (`rcu_check_boost_fail` is separately responsible for +205 bytes of main `.text` growth in both objects' layout.) |
| `.data` | 1540 | 1545 (+5) | Accepted object-order/alignment padding. Every named semantic object exists with identical size and identical initial scalar bytes. `rcu_state` (1280 bytes), `rcu_cpu_thread_spec` (96), and `rcu_panic_block` (24) are byte-identical before relocation. Both have exactly 68 nonzero bytes in `.data`; the whole-section hash differs only because object order/padding differs. |
| `.bss` | 138 | 153 (+15) | Accepted object-order/alignment padding plus Rust's three one-byte ZST lockdep keys. After excluding compiler key noise, the object inventory is exactly the same, every object size matches, and the summed semantic object sizes are both 118 bytes. |
| `.data..read_mostly` | 24 | 24 | Same six 32-bit objects and same per-object initial values; byte order within the section differs because LLVM chose a different object order. |
| `.data..percpu..shared_aligned` | 560 | 560 | Byte-identical raw contents and same single `rcu_data` object. |
| `.export_symbol` | 640 | 640 | Raw section bytes byte-identical; all 40 relocation records identical in order and target name. |
| `__param` | 960 | 960 | Raw section bytes byte-identical; 24 records, stride 40, same names/order/perms/ops/target variables. Relocation syntax differs only where localized oracle targets are section-plus-addend while Rust retains names. |
| `.modinfo` | 713 | 713 | Byte-identical. |
| `.initcallearly.init` / `.initcall4.init` | 12 / 4 | 12 / 4 | Byte-identical zero-filled records and same relocation count/slot order/final function targets. |
| `.rodata` | 1122 | 816 (-306) | Accepted string/table layout representation. Oracle places standalone `__func__` and state-character arrays in `.rodata` and aligns each module-parameter name string to large boundaries; Rust mergeable strings live in `.rodata.str1.1` and are tightly packed. The same parameter names occur in the same order, and the nine-entry GP-state pointer table relocates to the same nine strings in the same order. |
| `.rodata.str1.1` | 4124 | 4065 (-59) | Mergeable-string layout representation. Required diagnostic/format strings are present; two `__func__` names are folded into complete printk literals as documented in the accepted file. |
| `.discard.addressable` | 352 | absent | Accepted discarded-linker artifact. Oracle's section contains only zeroed pointer slots relocated at exported/address-taken functions to keep them addressable for compiler/LTO machinery; the linker discards the section. Rust emits the authoritative `.export_symbol` records byte-for-byte and all target functions are already present, so there is no final-link semantic content to reproduce. |
| `.comment` | 32 | 46 | Toolchain identification noise, no runtime semantics. |

Totals: oracle section total 35057/file 99752; Rust section total 37257/file 102768. The size growth is therefore accounted for by executable compiler lowering, cold diagnostic lowering, the small lifetime-preservation repair, object-order padding, and rodata packing differences, not by missing semantic state or extra interface state.

## 8. Remaining deliberate nonblocking divergences

1. Expedited-stall diagnostics are less detailed in Rust. Functional stall detection, cpumask collection, emergency-console pairing, `dump_cpu_task`, timeout escalation, and panic-on-stall consumption remain. Omitted content is pretty-print detail: some per-CPU suffix bits, root task-list marker, and internal blocked-node hierarchy lines.
2. Several cpumask scans use runtime `nr_cpu_ids` bounds rather than GCC's constant-width bitscan. This is exact for `NR_CPUS=2` and the one-node geometry validated here. It is not a generic large-NR_CPUS port claim.
3. Code size and some hot-path instruction counts are higher because Rust/LLVM does not use all of GCC's direct `%gs` forms and chooses different inlining/tail duplication. This is a performance/codegen residual, not a correctness divergence. Runtime behavioral validation is still the gate.
4. The object is not byte-identical and is not expected to be. The proof unit is semantic layout, ordering, interface, linker metadata, control-flow equivalence for externally visible behavior, and runtime validation.

## 9. Audit conclusion

The final localized Rust object passes the strict oracle interface gate with zero shim contamination and zero unexplained undefined/binding divergence. Every extern-reference presence difference has a function-specific adjudication. Semantic data inventories, export metadata, module parameters, modinfo, initcall slots, percpu image size/content, and key structure layouts match. Memory-ordering primitives and the critical publication/completion edges match the oracle's x86 composition.

The static object audit verdict is **PASS with documented representation/diagnostic divergences**. Integrated-build and runtime evidence is consolidated below.

## 10. Integrated build and runtime verdict

### 10.1 Integrated object and full kernel

The final integrated object is `/home/nixon/kernel-build-env/build/kernel/rcu/tree_rust.o`, 102784 bytes, sha256 `267fc2b66dd48130a547ac0bc4616112b4ec25e8bf6e66e9ae062407614e9e50`. Its semantic payload sections and relocation-section payloads are byte-identical to the final standalone object; only crate-name metadata in `.symtab`/`.strtab` differs. The machine comparison is preserved in `integrated-section-compare.txt` and `full-build-adjudication.txt`. A direct interface-gate run against the integrated object is also MATCH (`integrated-interface.json`): zero shim contamination, no missing/extra undefined divergence, no binding mismatch, and only the same three unflagged crate-local lockdep-key names under the `tree_rust` crate hash.

The final kernel build completed with `BUILD_RC=0` and produced:

- `vmlinux`, 17230880 bytes, sha256 `803f3f3d95e6ee96e8e8ff2863016153b2d5aecc7fb5e8c20e1d795695eb60ab`
- `arch/x86/boot/bzImage`, 2151424 bytes, sha256 `4ad7e2eba82f72f32342cb412c3bd483cd55578979bba21fa1a780df53f63d7f`

No warnings reference the owned RCU tree sources/objects. The whole tree retains pre-existing unowned warnings in other lanes; they are enumerated honestly in `full-build-adjudication.txt`. That file also records the external wave22 concurrency caveat: the incremental build reused the already-built genuine `build_policy_rust.o` artifact because regenerated shared bindings currently expose a sched-class pointer-mutability incompatibility in that unowned source. No wave22 source or object content was modified by this lane; `tree_rust.o` itself was recompiled from the repaired source in the final build.

### 10.2 Quick SMP2 boot validation

`runtime/stress-quick-runtimefix-smp2.kernel.log` and `runtime/stress-quick-runtimefix-smp2.stress.log`:

```text
STRESS_AUDIT status=PASS qemu_rc=0 elapsed_seconds=36 mode=quick tests_started=11 stress_pass_lines=10 stress_fail_lines=0 stress_skip_lines=4 unique_passed_tests=10 unique_failed_tests=0 battery_complete=1 battery_tests=11 battery_failures=0 initramfs_alive=1 activated_cpus=2 cpureport_affinity=2 cpureport_sysconf=2 cpureport_sysfs_online=unavailable clean_shutdown=1 kernel_anomaly_lines=0
STRESS_AUDIT_KUNIT top_level_ok_suites=88 pass=651 fail=0 skip=7 total=658
STRESS_AUDIT_KERNEL_PATTERNS kernel_panic:0 bug:0 warning:0 oops:0 kunit_not_ok:0 call_trace:0 rip:0 general_protection:0 rcu_stall:0 hung_task:0 soft_lockup:0 hard_lockup:0 null_pointer:0 unable_to_handle:0 oom:0 oom_kill:0 memory_corruption:0
```

This is the canonical population result and explicitly has zero RCU stalls. It also passes the boot phase at which the pre-repair kernel deterministically crashed.

### 10.3 Unshortened 240-second SMP2 soak

`runtime/stress-soak-runtimefix-smp2.kernel.log` and `runtime/stress-soak-runtimefix-smp2.stress.log` used `STRESS_SOAK_SECONDS=240`, mode `soak`, true two-socket/one-core SMP2 topology, and a 360-second outer timeout. Result:

```text
STRESS_AUDIT status=PASS qemu_rc=0 elapsed_seconds=270 mode=soak tests_started=2 stress_pass_lines=2 stress_fail_lines=0 stress_skip_lines=2 unique_passed_tests=2 unique_failed_tests=0 battery_complete=1 battery_tests=2 battery_failures=0 initramfs_alive=1 activated_cpus=2 cpureport_affinity=2 cpureport_sysconf=2 cpureport_sysfs_online=unavailable clean_shutdown=1 kernel_anomaly_lines=0
STRESS_AUDIT_KUNIT top_level_ok_suites=88 pass=651 fail=0 skip=7 total=658
STRESS_AUDIT_KERNEL_PATTERNS kernel_panic:0 bug:0 warning:0 oops:0 kunit_not_ok:0 call_trace:0 rip:0 general_protection:0 rcu_stall:0 hung_task:0 soft_lockup:0 hard_lockup:0 null_pointer:0 unable_to_handle:0 oom:0 oom_kill:0 memory_corruption:0
```

The final mixedsoak machine line is:

```text
STRESS_PASS mixedsoak implementation=processes duration_s=240 mmap_ops=6851670 file_ops=792250 syscall_ops=3839424 sched_ops=1939906315 sched_increments=1939906315 forks=57321 pipes=2866 elapsed_ms=240006
```

Thus the unshortened soak completed approximately 6.85 million mmap-oriented operations, 3.84 million syscalls, 57,321 forks, and 2,866 pipe operations on two CPUs with zero failures, zero kernel anomalies, and zero RCU stalls.

### 10.4 Final verdict

The modular genuine Rust port passes the strict oracle interface gate, warning-free owned-file compile, integrated-object equivalence check, full-kernel link, canonical quick SMP2 population boot, and unshortened 240-second SMP2 soak. The final wave verdict is **PASS** within the fixed x86-64 migration configuration and the documented scope limits in section 8.

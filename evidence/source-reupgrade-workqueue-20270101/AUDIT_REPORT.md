# kernel/workqueue.c source-level Rust port — audit report

Object under audit: modular handwritten Rust port of Linux 7.3.7
`kernel/workqueue.c` (8644 lines C) in `kernel-rust/kernel/workqueue.c.rs` +
six implementation modules (`workqueue_abi`, `workqueue_alloc`,
`workqueue_api`, `workqueue_init`, `workqueue_pool`, `workqueue_pwq`).
Oracle: `/home/nixon/kernel-build-env/build/kernel/workqueue.o` (GCC, 81656
bytes, text 29989 / data 3827 / bss 938). Port object: 86032 bytes, text
30230 / data 3827 / bss 938 — data and bss sizes exact, text +241 bytes.

## Gate results

- Standalone compile (`tools/compile_genuine_port.py`, exact replicated kbuild
  rustc invocation): warning-free, COMPILE CLEAN.
- Interface gate (`tools/oracle_interface_diff.py`): VERDICT MATCH — no
  missing defined/undefined symbols, no binding mismatches, no unmangled
  extras. Sole extra defined symbol is the Rust-mangled crate-local
  `_RNv...workqueue_pwq16wqattrs_pod_type` (mangled ⇒ acceptable per gate
  rules). Evidence: `interface-gate.txt`.

## Method: extern-reference set comparison

Compiler-representation noise (GCC inlines intra-unit statics aggressively;
rustc preserves exact-name helper boundaries) dominates any naive object
comparison. The high-value semantic signal is therefore the per-function
*set of extern (undefined) relocation targets*: which kernel interface
functions/data each function body references. Inlining choices inside the
unit cannot manufacture or erase extern references; only semantic
composition can. Methodology and full output: `relcmp3.py`,
`extern-ref-set-diff.txt`.

Result: exactly 7 of 162 common functions carry any extern-set difference.
Each was manually resolved against the C source and both disassemblies:

1. `__flush_workqueue` — oracle-only `__init_swait_queue_head`. The C
   on-stack completion initializer (`COMPLETION_INITIALIZER_ONSTACK_MAP`)
   always calls the extern even with CONFIG_LOCKDEP off. The port
   inline-composes the identical stores (done=0, raw lock zeroed, task_list
   self-init) which is exactly what the extern performs when lockdep is
   compiled out. Semantically identical; unobservable.
2. `__queue_delayed_work` — oracle-only `__cpu_online_mask`. Dead
   `WARN_ON_ONCE(cpu != WORK_CPU_UNBOUND && !cpu_online(cpu))` condition
   evaluation: with CONFIG_BUG unset the warning emits nothing, and the
   condition is a side-effect-free mask load. GCC retains the volatile-asm
   percpu/cpumask loads; LLVM eliminates the dead evaluation. Unobservable.
3. `alloc_pwq` — oracle-only `nr_cpu_ids`. Runtime `BITS_TO_LONGS` width
   computation for the cpumask jhash inside inlined `get_unbound_pool`.
   With NR_CPUS=2, `nr_cpu_ids ∈ [1,2]` so the width is invariably one
   u64 word; the port hashes exactly one word (documented at
   `workqueue_pwq.rs:458`). Identical hash input for every feasible runtime
   value.
4. `alloc_workqueue_attrs_noprof` — rust-only `kmalloc_caches` /
   `__kmalloc_cache_node_noprof`. The port uses the constant-size kmalloc
   fast path (cache-indexed, flags 0xdc0 = GFP_KERNEL|__GFP_ZERO, node -1)
   where the oracle calls `_kzalloc_noprof(0x28, 0xcc0)` (which applies
   __GFP_ZERO internally). Both produce a zeroed 40-byte allocation from the
   same kmalloc-64 cache. Semantically identical allocation.
5. `apply_wqattrs_prepare` — rust-only `kfree`. The port inlined the
   intra-unit static `free_workqueue_attrs` error path; the oracle keeps
   the out-of-line call. Representation only.
6. `process_scheduled_works` — oracle-only `cpu_number`. Dead
   `WARN_ON_ONCE(... raw_smp_processor_id() != pool->cpu)` condition
   evaluation inside inlined `process_one_work` — same class as (2).
   Unobservable.
7. `workqueue_set_max_active` — rust-only `_printk`. Attribution artifact:
   the oracle emits the `pr_warn` inside the `wq_clamp_max_active.isra.0`
   clone (verified present in the oracle at .rodata.str1.1+0x362 with the
   same "out of range" message), while the port inlines the clamp into the
   caller. Same message, same condition (max_active outside [1,2048]),
   same clamp behavior. Semantically identical.

Count-level (multiset) diffs in `worker_thread`, `rescuer_thread`,
`bh_worker`, `__queue_work`, `pwq_tryinc_nr_active`, `pwq_dec_nr_in_flight`,
`create_worker`, `put_unbound_pool`, `free_node_nr_active` and others were
sampled and all resolve to the same classes: loop rotation/duplication of
lock call sites (identical per-path locking), loop unrolling changing
static-call-site counts (e.g. `free_node_nr_active` kfree ×2 vs looped ×1),
inlined trivial pass-through wrappers (`cancel_work_sync` →
`__cancel_work_sync(work, 0)`), and CSE of repeated `raw_smp_processor_id`
percpu loads inside preempt-disabled regions.

## Spot-verified hot-path composition

- `worker_thread`: all three rust `_raw_spin_lock_irq` sites identified —
  initial entry, inlined `manage_workers` re-lock after `timer_delete_sync`,
  loop back-edge after `schedule()`. Matches the oracle's locking exactly.
- `workqueue_init`: percpu composition verified correct —
  `__per_cpu_offset[cpu]` loaded per cpu and combined with
  `.data..percpu..shared_aligned` static displacements, same as oracle.
  BUG_ON(IS_ERR) composition equivalent (`ud2` boundary tests at -4095);
  division-by-500000 magic-multiply lowering verified exact because the
  scaling branch is only reachable when `loops_per_jiffy < 8000000`
  (no-overflow range); branch boundary at lpj == 8000000 exactly matches
  the C `bogo < 4000` test.
- `jhash`: mixing-round rotate constants sequence 4,6,8,16,19,4 present in
  both objects; init composition `initval + length + 0xdeadbeef` present in
  both; loop-exit conditions equal. Size delta (+212) is tail-switch layout
  and scheduling.
- `rescuer_thread`: rust `unbind_worker` call inside inlined
  `worker_detach_from_pool` matches the C exactly — C `detach_worker` is
  `unbind_worker` + `list_del`; not a bug.
- WARN/WARN_ON/WARN_ON_ONCE compile to evaluate-only under the active
  config (CONFIG_BUG unset, `HAVE_ARCH_BUG` keeps BUG/BUG_ON as bare
  `ud2`); the port matches this in every examined instance and additionally
  elides side-effect-free dead warning conditions, which is unobservable.

## Divergence classes accepted as compiler representation

These classes are documented as genuine object-level divergences that are
not semantic defects:

- **inlining-boundary**: GCC inlines intra-unit statics (list helpers,
  rcu/preempt helpers, small pool/pwq helpers) into callers; the port
  preserves exact-name helper function boundaries. Per-function call shape
  differs; semantics identical.
- **dead-warn-eval**: volatile-asm condition loads of compiled-out warnings
  retained by GCC, eliminated by LLVM. Unobservable.
- **alloc-fastpath**: constant-size allocations lowered to cache-indexed
  fast path in one object and generic `_kzalloc`/`kmalloc` entry in the
  other (both directions occur). Same cache, same zeroing, same flags.
- **loop-layout**: rotation/unrolling/duplication differences changing
  static call-site counts without changing per-path semantics.
- **percpu-width-fold**: runtime `nr_cpu_ids` width computations folded to
  the exact constant width they must have under NR_CPUS=2.
- **cold-outlining**: oracle has 0x509 bytes of `.text.unlikely` cold
  blocks; the port emits all blocks in `.text`. Total text +241 bytes.
- **retpoline/endbr/scheduling**: `endbr64` emission and instruction
  scheduling differ per compiler; branch composition of equivalent idioms
  (e.g. `decq;jne` vs `decq;sete;test;jne` in `__rcu_read_unlock`) differs.

## Semantic conclusion

No semantic divergence was found in the extern-reference scan, the locking
composition review, the percpu access review, the allocation-path review,
the init/topology/param composition review, or the WARN/BUG lowering
review, within the fixed x86-64 migration configuration
(CONFIG_SMP=y, NR_CPUS=2, HZ=250, PREEMPTION=y without PREEMPT_DYNAMIC,
HOTPLUG_CPU=y, CPU_ISOLATION=y, SYSFS off, WQ_WATCHDOG off,
WQ_CPU_INTENSIVE_REPORT off, DEBUG_OBJECTS off, LOCKDEP off,
CPUMASK_OFFSTACK off, MAX_NUMNODES=1). This is not a proof of equivalence;
end-to-end boot/stress validation is the next evidence layer.

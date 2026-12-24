# Batch 0194 — kernel/irq/cpuhotplug.c + resend.c evidence

Second multi-file cluster; deepest irq-adjacent composition surface migrated
to date. Two coupled files closed in one cycle.

## Scope

- kernel/irq/cpuhotplug.c (247 lines upstream): irq_needs_fixup,
  migrate_one_irq, irq_migrate_all_off_this_cpu, hk_should_isolate,
  irq_restore_affinity_of_irq, irq_affinity_online_cpu
- kernel/irq/resend.c (194 lines upstream): resend_irqs tasklet callback,
  irq_sw_resend, clear_irq_resend, irq_resend_init, try_retrigger,
  check_irq_resend; irq_inject_interrupt config-verified absent
  (GENERIC_IRQ_INJECTION unset upstream — exclusion is exact, not omission)

## Composition resolutions (all documented in artifact headers)

- pr_debug/pr_debug_ratelimited: config-verified no-ops (no DYNAMIC_DEBUG,
  no DEBUG) — zero runtime behavior exact
- pr_warn_ratelimited: embedded per-site ratelimit static through the
  batch-0192 zeroed-init composition; `__ratelimit(state)` =
  `___ratelimit(state, __func__)` exact two-arg composition
- smp_processor_id: DEBUG_PREEMPT unset → raw_smp_processor_id
- RAII guards (guard/scoped_guard raw_spinlock[_irq]): explicit lock/unlock
  pairing; equivalence argued per-site — all guarded bodies are single basic
  blocks with no early exits (resend_irqs loop verified against upstream:
  the guard release is exactly the post-loop unlock)
- DECLARE_TASKLET static: count=ATOMIC_INIT(0), callback union variant,
  use_callback=true — field-exact against bindgen layout
- DEFINE_RAW_SPINLOCK static: config-verified all-zero (no DEBUG_SPINLOCK,
  no DEBUG_LOCK_ALLOC — dep_map/magic fields compile out)
- hlist machinery: exact pointer compositions; hlist_entry via
  core::mem::offset_of! — the identical offsetof subtraction
- for_each_active_irq: nested-loop expansion transcribed as while-loop over
  irq_get_next_irq chaining, identical iteration order
- container_of-class: irq_common_data first-field direct cast (0192/0193
  precedent); resend_node non-zero offset via offset_of!
- desc->handle_irq Option unwrap: upstream non-null structural invariant —
  unwrap preserves exact failure semantics (fatal either way)

## New helper shims (control-file extensions)

- rust/helpers/cpumask.c: cpumask_any_but, cpumask_subset
- rust/helpers/spinlock.c: raw_spin_lock_irq, raw_spin_unlock_irq

## Harness-caught defects during transcription

1. ratelimit_state hand-composed layout was wrong (guessed field order/types
   — printed/missed don't exist; actual layout has rs_n_left atomic) —
   caught by bindgen-layout verification BEFORE compile, corrected to the
   0192 zeroed-init precedent. The continuation-surface note
   (RATELIMIT_INITIALIZED=BIT(1) static-init) was itself wrong: flags start
   zero and initialization is lazy inside ___ratelimit — corrected.
2. cpumask_any_but shim signature drifted (unsigned vs int cpu) — caught by
   E0308 at compile, exactness restored against upstream prototype.
3. arch_spinlock_t is the qspinlock UNION — struct-literal init invalid;
   zeroed const-block composition (exact per ATOMIC_INIT(0)).
4. Rust 2024 unsafe-op-in-unsafe-fn: pointer sub needed explicit block.
5. tasklet_schedule is NOT an extern symbol — it is a static-inline
   composition over test_and_set_bit(TASKLET_STATE_SCHED=0) +
   __tasklet_schedule (link-stage undefined-symbol catch). Transcribed as
   the exact inline composition; new bitops shim test_and_set_bit added.
6. raw_smp_processor_id manual extern duplicated the existing helper-shim
   binding — the manual declaration linked against a nonexistent raw symbol
   (link-stage catch). Corrected to the canonical helper path.

## Validation matrix

- compile gate: zero errors, zero warnings, both objects
- symbol coverage: all 5 cross-object exports present (check_irq_resend,
  clear_irq_resend, irq_resend_init, irq_migrate_all_off_this_cpu,
  irq_affinity_online_cpu); consumers in chip.o/manage.o/cpu.o satisfied

### Boot-coverage honesty

- check_irq_resend: called from chip.c irq_startup/enable paths —
  BOOT-ACTIVE (every IRQ enable during boot)
- irq_affinity_online_cpu: cpuhp state-machine callback — fires during SMP
  boot when CPU1 onlines (boot uses -smp 2) — BOOT-ACTIVE
- resend_irqs tasklet path: fires only on actual resend events — edge/edge-
  trigger dependent, partial coverage honest
- irq_migrate_all_off_this_cpu: CPU-offline events only — NOT exercised in
  tiny boot (no hotplug-down); validated by compile/link/LTO-level type
  checking and upstream-exact transcription only — documented gap, same
  class as batch-0193 move paths

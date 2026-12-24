# Batch 0200 — kernel/rcu/sync.c — evidence

## Scope

kernel/rcu/sync.c — RCU-based lightweight reader-writer synchronization
(the GP state machine). First waitqueue-class migration.

## New infrastructure classes banked

- **wait_event macro expansion** — the full init_wait_entry /
  prepare_to_wait_event / schedule / finish_wait loop with the exact
  double condition-check ordering and the pre-check fast path;
  TASK_UNINTERRUPTIBLE constant-folds the interruptible branch out
  (documented). Kernel-wide reusable — hundreds of wait_event sites.
- **waitqueue head composition** — init_waitqueue_head stringification
  exactness ("&rsp->gp_wait" exactly as the preprocessor produces),
  lock_class_key ABI static with LOCKDEP unset.
- **spinlock-to-raw layout cast** — spinlock_t single-member union
  composition documented; raw helpers consumed exactly.

## Config-verified reductions

- CONFIG_RCU_LAZY unset: call_rcu_hurry = passthrough to call_rcu
- CONFIG_DEBUG_ATOMIC_SLEEP unset: might_sleep noop
- WARN_ON_ONCE config-collapse (batch-0198 precedent)
- CONFIG_LOCKDEP unset: lock class keys inert

## Validation teeth

rcu_sync is consumed by percpu-refcount and cgroup paths; the GP state
machine executes when those subsystems flip reader fastpaths during boot.

## Harness catches this batch

1. raw_spin_lock_irqsave family treated as linkable helper symbols —
   LINK FAILURE root-caused: they are macro pass-throughs to the exported
   _raw_spin_* symbols (typecheck compiles away, spinlock.h-verified).
   Corrected to #[link_name] underscore-symbol linkage — the exported
   symbols already embody the full irq/preempt instrumentation chain.
2. helpers `__rust_helper` static-inline semantics clarified: helpers
   are inline-only for the kernel crate proper; separate object crates
   must use real symbols or explicit shims.
3. Crate-attribute convention: kernel objects take ONLY
   #![allow(improper_ctypes)] — the crate framework provides no_std.

## Stage-3 review — PASS

- gp_count pre-decrement-then-test exactness (`if (!--rsp->gp_count)`)
  verified pointwise — decrement inside lock, test on new value
- WRITE_ONCE/READ_ONCE volatility audit: all 7 WRITE_ONCE sites volatile,
  wait-condition reads volatile, in-lock plain reads plain — exact
- spinlock union-member-at-offset-0 layout cast verified against
  spinlock_types.h — single-member union in this config
- wait_event double condition-check ordering verified against wait.h
  macro expansion including the pre-check fast path
- interruptible-branch elimination correct for TASK_UNINTERRUPTIBLE

# Batch 0198 — kernel/exec_state.c evidence

The first RCU-class migration: per-task exec-state lifecycle with full
memory-ordering exactness. Consumed by EVERY fork/clone at boot — maximum
validation teeth in the process-creation hot path.

## Scope

- alloc/put/copy/replace/rcu/get/set_dumpable lifecycle, RCU callback
  free path with container_of composition, kmem_cache creation at init

## Memory-ordering exactness — the batch's core achievement

- rcu_dereference = volatile read (x86 TSO hardware dependency ordering;
  all PROVE_RCU checking config-verified dead)
- rcu_assign_pointer = pure compiler barrier (asm memory clobber — no CPU
  fence on x86) + volatile store; Rust compiler_fence+write_volatile exact
- rcu_replace_pointer composition chain exact
- rcu_dereference_protected = plain copy (documented divergence from the
  volatile form — upstream exact)

## Config-verified compositions

- CONFIG_BUG unset: WARN_ON_ONCE collapses to pure condition value — three
  use sites transcribed as conditions with zero emission machinery. NOT
  dropped — the macro is exactly the condition in this config.
- MEMCG unset: SLAB_ACCOUNT=__SLAB_FLAG_UNUSED(0); flag bits config-
  positioned exact (HWCACHE_ALIGN=BIT(4), PANIC=BIT(8))
- MEM_ALLOC_PROFILING unset: alloc_hooks passthrough to alloc_noprof

## Structural adaptations — documented

- task_exec_state opaque in bindgen (ns_common anonymous-member extension
  defeats bindgen): layout manually reconstructed — count@0/dumpable@4/
  user_ns@8/rcu@16 total 32 — the mirror is layout-identical and
  kmem_cache sizeof consumption consistent by construction
- get_user_ns/put_user_ns whole-composition shims (rust/helpers/userns.c):
  the ns_tree ns_id access lives in bindgen-flattened padding — the C shim
  preserves exactness BY CONSTRUCTION. Established shim-layer pattern.
- container_of rcu offset 16 hardcoded from the verified mirror layout
- guard(rcu) explicit pairing (established pattern)

## Harness/self-review catches

1. WARN_ON_ONCE initially dropped as reduction — caught in self-review
   BEFORE compile; investigation revealed CONFIG_BUG-unset collapse making
   the condition-only transcription exact — documented correctly
2. rust_helper binding prefix — generated bindings strip the prefix;
   corrected to unprefixed names

## Process defect found: toolchain leakage

Build failures with E0658 c_variadic on the PREVIOUSLY-CLOSED seq_buf
artifact traced to unsourced direct `make` invocations: rustc 1.95.0
(system default) instead of pinned 1.100.1. RUSTUP_TOOLCHAIN=1.100.1 in
env.sh is load-bearing. Lesson: ALL build/compile invocations must source
env.sh in the same shell command; direct make invocations without it are
invalid diagnostics. Documented as a hard rule for future sessions.

## Stage-3 review results — PASS

- get_dumpable read window: dereference+dumpable read inside lock scope in
  both upstream RAII and explicit pairing — ordering exact
- rcu_assign_pointer branch analysis: v is never compile-time-null at any
  call site — unconditional release-store path exact per upstream expansion
- copy vs replace composition distinction verified: copy uses direct
  assign, replace composes protected-read+assign — matches macro expansion
- container_of offset 16 verified against refcount_struct{atomic_t{c_int}}
  layout chain (4+4+8+16=32, align 8)
- Harness catches this batch: (1) toolchain leakage on unsourced makes —
  env.sh RUSTUP_TOOLCHAIN=1.100.1 load-bearing, documented as hard rule;
  (2) __kmem_cache_create inline composition (not a symbol) — root-caused
  to _Generic default branch and replicated exactly;
  (3) exec_state_init __init section missed in first draft — caught in
  self-review post-build, corrected and full revalidation executed

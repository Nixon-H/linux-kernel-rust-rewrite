# Batch 0198 continuation — exec_state.c: the first RCU-class migration

Status: TRANSCRIBED — in validation/closure (this document now historical; see evidence/kernel-exec-state/EVIDENCE.md) kernel/exec_state.c (119 lines)
is the gateway to the RCU composition class — the highest memory-ordering
risk in the kernel. Hundreds of files use RCU; this infrastructure is
kernel-wide reusable.

## Composition inventory (partially resolved)

Resolved:
- call_rcu: main bindings. refcount_set/dec_and_test: helper bindings.
- rcu_read_lock/unlock: helper bindings. lockdep_is_held: main bindings.

Unresolved / extraction-required:
1. kmem_cache_alloc/kmem_cache_create — ABSENT from bindings: slab-cache
   infrastructure class needed (kmem_cache_create at __init with
   SLAB_HWCACHE_ALIGN|SLAB_PANIC|SLAB_ACCOUNT flags; exact flag values)
2. get_user_ns/put_user_ns — user_ns refcounting inlines (refcount on
   user_namespace.count?) — chain extraction needed
3. rcu_dereference_check/protected exact compositions:
   - __rcu_dereference_check expansion: smp_load_acquire-style volatile
     dependency-ordering load — THE memory-ordering core. With
     CONFIG_PROVE_RCU unset (verify!), the check machinery may reduce
   - rcu_dereference_protected(p, true) — constant-condition variant
   - rcu_assign_pointer: smp_store_release composition exact
   - rcu_replace_pointer: RCU_INIT_POINTER + rcu_assign pattern
4. guard(rcu)() — rcu_read_lock/unlock pairing adaptation (documented
   pattern established in irq batches)
5. WARN_ON_ONCE composition — warn-once shim pattern exists (0195a)
6. task_exec_state struct layout — verify bindgen presence
7. TASK_DUMPABLE enum values (OFF/ON/ROOT)
8. init_task_exec_state extern; current->exec_state field access
9. kmem_cache_create SLAB_PANIC semantics — cache creation failure panics;
   exact flag bit values needed

## Memory-ordering exactness requirements

rcu_dereference on x86: the load is volatile with dependency ordering
(x86 TSO makes this a plain volatile load in practice, but the alpha
read_barrier_depends composition must be verified config-exact).
rcu_assign_pointer is smp_store_release — on x86 a volatile store with
compiler barrier. These MUST be transcribed with exact ordering semantics
— write_volatile/read_volatile compositions matching the upstream inline
asm or compiler barriers. Do NOT weaken to plain accesses.

## Validation teeth

exec_state is consumed by fork/clone on EVERY process creation — boot
workload exercises it heavily (every KUnit test process). Strong teeth.


## Resolution progress — this turn's completed work

### RCU memory-ordering chain — FULLY RESOLVED (the hard part)

- CONFIG_PROVE_RCU/PROVE_LOCKING/KCSAN all UNSET: RCU_LOCKDEP_WARN,
  rcu_check_sparse, kcsan_release compile out
- rcu_dereference_check(p,c) = READ_ONCE(p) volatile read ONLY in this
  config (dependency ordering is hardware-provided on x86 TSO)
- rcu_dereference_protected(p,true) = plain (p) — NO volatile even
- rcu_assign_pointer(p,v): constant-null → WRITE_ONCE; otherwise
  smp_store_release = x86 composition: barrier() + WRITE_ONCE(*p,v)
  where barrier() is a PURE COMPILER BARRIER (asm volatile memory clobber,
  no CPU fence). Rust exact: core::sync::atomic::compiler_fence(SeqCst) +
  write_volatile — ordering documented
- rcu_replace_pointer = rcu_dereference_protected-read + rcu_assign +
  return old — composition exact
- RCU_INIT_POINTER = WRITE_ONCE plain

### Struct layout — RESOLVED

task_exec_state is OPAQUE in bindgen (_unused[0]) — manual layout required:
{ count: refcount_t(=atomic_t wrapper), dumpable: enum(c_int),
  user_ns: ptr, rcu: rcu_head } — from include/linux/sched/exec_state.h.
TASK_DUMPABLE: OFF=0, OWNER=1, ROOT=2 (coredump.h).

### Bindings inventory — RESOLVED

Present in main bindings: call_rcu(head, rcu_callback_t), kmem_cache_free,
lockdep_is_held. Helpers: refcount_set/dec_and_test/inc/read,
rcu_read_lock/unlock, get_current. kmem_cache_alloc/create NOT directly
present — macro-chain composition required (see below).

### Remaining extraction work — next turn starts here

1. kmem_cache_alloc chain: kmem_cache_alloc(...) macro →
   alloc_hooks(kmem_cache_alloc_noprof(...)) — alloc_hooks is in
   alloc_tag.h memory-accounting machinery, CONFIG-dependent (check
   CONFIG_MEM_ALLOC_PROFILING) — kmem_cache_alloc_noprof IS in bindings.
2. kmem_cache_create chain: _Generic dispatch on __args type — the call
   here uses legacy form (..., NULL) — exact expansion to
   __kmem_cache_create_args or legacy wrapper needed; check which symbol
   the call resolves to in the built kernel (nm vmlinux).
3. ns_ref_inc/put chain: macro → __ns_ref_inc(to_ns_common(ns)):
   - to_ns_common composition (type-pun to &ns->ns)
   - is_ns_init_id composition (inum-based init check — extract exact)
   - __ns_ref is inside ns_common's bindgen anon union — access path
     ns.__bindgen_anon_1.__ns_ref (verify union member name)
   - refcount_inc/dec_and_test on it
   - VFS_WARN_ON_ONCE — warn-once variant, shim or composition
   - put_user_ns: if (ns && ns_ref_put(ns)) __put_user_ns(ns) —
     __put_user_ns extern (still-C user_namespace.c)
4. get_user_ns = if(ns) ns_ref_inc(ns); ns — straightforward given above.
5. alloc_lock/exec_update_lock lockdep asserts — PROVE_LOCKING unset,
   no-op exact; lockdep_is_held in the check condition dead-code
   eliminated with the warn — verify the exact deadness composition.
6. guard(rcu)() — explicit rcu_read_lock/unlock pairing (established
   pattern); scoped in task_exec_state_get_dumpable only.
7. kmem_cache SLAB flag bit values: SLAB_HWCACHE_ALIGN/PANIC/ACCOUNT use
   __SLAB_FLAG_BIT enum — extract exact numeric values from slab.h enum.
8. init_task_exec_state manual extern (absent from bindings).

### File content

The complete upstream file was read verbatim (all 119 lines across two
extractions this session). Re-read before transcription per hard rule.

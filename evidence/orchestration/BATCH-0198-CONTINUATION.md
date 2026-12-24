# Batch 0198 continuation — exec_state.c: the first RCU-class migration

Status: SCOPED, transcription not started. kernel/exec_state.c (119 lines)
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

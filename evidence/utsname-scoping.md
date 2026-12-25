# Batch 0216 scoping — kernel/utsname.c (continuation surface)

## Target
kernel/utsname.c (164 lines) — UTS namespace lifecycle: clone/copy/free,
proc_ns_operations table, uts_ns_init kmem_cache creation.

## Dependency inventory (composition resolution required)
- ucounts machinery: inc_ucount/dec_ucount (UCOUNT_UTS_NAMESPACES) —
  cross-object extern references to unmigrated kernel/ucount.c
- user_namespace: get_user_ns/put_user_ns — unmigrated kernel/user_namespace.c
- nsproxy/task: task_lock/task_unlock composition, task->nsproxy access,
  CLONE_NEWUTS constant
- ns_capable — capability check composition
- kmem_cache machinery: kmem_cache_create_usercopy/zalloc/free — the
  kmalloc-cache chain partly banked (batch 0212 async evidence)
- kfree_rcu(ns, ns.ns_rcu) — rcu-callback field composition
- nstree: ns_tree_add/remove — check migration state of kernel/nstree.c
- rwsem: down_read/up_read on uts_sem (banked compositions?)
- proc_ns_operations const table emission — static table with fn pointers
  (banked: similar tables in prior artifacts)
- ERR_PTR/IS_ERR machinery — banked
- current_euid() — cred access composition

## Open questions for next turn
1. Check whether kernel/nstree.c / kernel/ucount.c are already migrated
   (affects extern vs local composition resolution)
2. kmem_cache_create_usercopy exact composition — object-level check
3. initcall status: uts_ns_init is __init called explicitly? check caller
4. Alternative candidates if utsname proves too entangled: continue mm/
   vein or lib/ stragglers

## Program state at banking
243 artifacts audit-clean through batch 0215 (commit c40940d+).
Both systematic debt sweeps closed (0213 DEBUG_LIST, 0214 EXPORT_GPL).

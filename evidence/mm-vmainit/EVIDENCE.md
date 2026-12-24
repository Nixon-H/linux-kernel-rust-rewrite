# Batch 0205 — mm/vma_init.c — Evidence

## Scope
Full-file migration of the VMA slab-cache initialization and allocation
lifecycle: vma_state_init, vm_area_alloc, vm_area_dup, vm_area_free. The
core of the VMA memory-management substrate.

## Config-verified composition resolutions (upstream-verified)
- ANON_VMA_NAME/SWAP/NUMA/USERFAULTFD unset; MMU=y: five field-copy classes
  compile out upstream; pfnmap tracking never defined in-tree — the entire
  vma_pfnmap_track_ctx machinery is the no-op stub family. Documented
  eliminations, not omissions.
- vm_userfaultfd_ctx is the EMPTY struct in this config — its memcpy is a
  zero-byte copy — documented nothing.
- PER_VMA_LOCK=y selects the real vma_lock_init; DEBUG_LOCK_ALLOC unset
  removes the lockdep map init.
- DEBUG_VM/KCSAN unset: assert family and VM_WARN_ON_ONCE_VMA compile out;
  data_race() is its exact passthrough annotation.
- vma_flags_t single-word bitmap representation: clear-all/overwrite-word
  exact expansions.
- __vma_set_anon_pgoff/vma_start_anon_pgoff hi/lo split reconstruction exact.
- refcount_set = atomic_set = __WRITE_ONCE — volatile write exact.
- offsetof(vm_freeptr) computed as the union's own offset — documented
  equivalence.
- SLAB flag positions + kmem_cache_create_args composition: batch-0198
  banked pattern with new freeptr/sheaf fields exact.

## Harness/self-review catches this batch
- c-string literal type: core c_char(i8) vs kernel ffi c_char(u8) — cast.
- Missing __init section on vma_state_init — batch-0198 lesson applied.
- atomic volatility at refcount_set — resolved to WRITE_ONCE before compile.

## Validation teeth
vma_state_init executes during mm_init at boot; vm_area_alloc/dup/free run
on EVERY process VMA creation/teardown — fork, exec, exit hot paths. This
is among the highest-traffic allocation infrastructure in the kernel.

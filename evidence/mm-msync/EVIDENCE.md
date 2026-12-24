# Batch 0204 — mm/msync.c — evidence

## Scope decision

msync migrated SOLO. vma_init.c was the intended pair; resolution revealed
the composition web (vma_init/vma_lock_init/numab-state/anon-vma-name/
flags-type-system/slab-args-new-fields) exceeds remaining careful
capacity. Per the anti-shallow mandate, vma_init deferred with resolution
state captured — a thin-but-deep batch beats a rushed pair.

## Validation teeth

msync(2) is a real syscall now implemented in Rust — but not provably
invoked during the QEMU boot workload. Validation is compositional +
linkage + boot-regression (no mmap breakage). Honest coverage noted.

## Composition resolutions

- SYSCALL_DEFINE3 template (batch-0197) reused exactly: di/si/dx
- untagged_addr: LAM alternative-patching composition — established
  rust_helper_userstr_untagged_addr shim implements the identical
  primitive (composition-exact reuse, name historical)
- mmap_read_lock = down_read + trace no-op eliminations
- vma layout: 7.3.7's NEW nested-anonymous-union layout — vm_start/vm_end
  through __bindgen_anon_1.__bindgen_anon_1, vm_flags through
  __bindgen_anon_2 union (vm_flags_t/flags same storage)
- vma_start_pgoff = plain vm_pgoff field in this layout version
- VM_SHARED=BIT(3)/VM_LOCKED=BIT(13) DECLARE_VMA_BIT positions exact
- goto-cascade restructure: the locked-state tracking replicates the
  exact upstream unlock-skip semantics of the MS_SYNC path's goto out
- error ?: unmapped_error GNU elvis exact

## Harness catches

1. mm_struct nested-anon-union mmap_lock path — compile-caught, fixed
2. redundant locked-assignment — lint-caught, removed with exactness
   preserved (already-false state documented)
4. get_file treated as real extern — LINK FAILURE root-caused: it is
   file_ref_inc(&f->f_ref) = atomic_long_fetch_inc_relaxed composition in
   the NEW 7.3.7 file_ref_t representation. Corrected to exact inline
   composition through the established rust_helper_atomic64_fetch_inc_relaxed
   primitive; WARN_ONCE config-collapse documented.

## vma_init continuation surface (next batch)

Resolution state captured: kmem_cache_args with NEW fields
(use_freeptr_offset/freeptr_offset/sheaf_capacity); kmem_cache_create/
alloc/free all real symbols; config gates needed: ANON_VMA_NAME/SWAP/
NUMA/PFNMAP_TRACKING (MMU=y confirmed); composition chains remaining:
vma_init body, vma_lock_init variants, vma_numab_state_init/free,
dup/free_anon_vma_name, vma_assert family, vm_flags_init, data_race
annotation semantics, vma_start_pgoff/anon-pgoff accessor pair.

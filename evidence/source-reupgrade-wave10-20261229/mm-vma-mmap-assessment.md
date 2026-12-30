# `mm/vma.c` and `mm/mmap.c` conversion-cost assessment (wave 10)

## Verdict

Neither unit is a valid wave-10 add-on.  Both are dedicated-wave or
multi-wave conversions comparable in validation cost to the xarray/maple work,
not small-unit filler.  `mm/interval_tree.c` was converted in this wave partly
because it is a real dependency-chain increment toward these units, but that
increment does not make either parent unit tractable in the same wave.

## Measured scale

Active x86-64 oracle measurements:

| unit | upstream lines | oracle `.text` | executable bytes | semantic externs | exports | notable non-text composition |
|---|---:|---:|---:|---:|---:|---|
| `mm/vma.c` | 3,574 | 16,350 | 16,370 | 63 semantic (`nm` shows 64 including linker-alias `const_current_task`) | 0 | `.bss` 24, `.altinstructions` 28, `.altinstr_replacement` 20 |
| `mm/mmap.c` | 1,894 | 8,038 | 8,228 | 76 semantic (`nm` shows 77 including `const_current_task`) | 4 | `.init.text`, `.initcall4.init`, init/setup/rodata, parameter data, once/read-mostly/ro-after-init data, altinstructions/aux, tracepoint composition |

The line count alone understates `mm/vma.c`: its internal companion header
`mm/vma.h` is another 854 lines and contains much of the VMA descriptor,
bit-flag, iterator, policy, and merge-state machinery used by the C file.
`mm/mmap.c` additionally defines the mmap tracepoints through
`CREATE_TRACE_POINTS`, so section/interface fidelity is broader than ordinary
function conversion.

`mm/mmap.c` has four ordered export records:

1. `mm_get_unmapped_area`
2. `find_vma_intersection`
3. `find_vma`
4. `vm_munmap`

`mm/vma.c` has no export records but 30 global text definitions used across
mm, including `mmap_region`, `do_vmi_munmap`, `do_brk_flags`, `split_vma`,
`vma_expand`, `vma_merge_new_range`, `vma_modify_*`, `mm_take_all_locks`, and
`mm_drop_all_locks`.  `mm/mmap.c` has 35 global defined symbols when data and
text are counted together.  These are broad ABI/internal-interface surfaces,
not leaf helpers.

## Dependency inventory after the wave-10 interval/refcount conversions

The classification below treats this wave's `mm/interval_tree.c` and
`lib/refcount.c` conversions as genuine, even though bookkeeping is updated
only after final validation.  `const_current_task` is a linker-script alias
for the x86 per-CPU `current_task`, not an independent missing implementation.

### `mm/vma.c`

Of 64 raw undefined names:

- 33 are now source-level genuine or architecture/handwritten boundary
  implementations outside the transcription population:
  - maple/VMA-lock/rwsem/mmu-gather/vma-init infrastructure already genuine:
    16 maple iterator/store/destroy operations, mmap-lock seqcount/start-write
    helpers, rwsem operations, TLB gather/finish, `vm_area_alloc`,
    `vm_area_dup`, `vm_area_free`, and `vma_dummy_vm_ops`;
  - this wave adds `anon_rmap_tree_insert/remove`,
    `mapping_rmap_tree_insert/remove`, and `refcount_warn_saturate` to the
    genuine set;
  - `mmap_min_addr` is already genuine;
  - `get_gate_vma` and `vm_get_page_prot` are architecture objects outside
    the manifest transcription population;
  - `const_current_task` is a linker alias.
- 28 remain object-level transcription providers.  The largest clusters are:
  - `mm/rmap.c`: `__anon_vma_prepare`, `anon_vma_clone`,
    `unlink_anon_vmas`;
  - `mm/util.c`: memory-accounting/sysctl/compat helpers including
    `__vm_enough_memory`, `compat_vma_mmap`, `mmap_action_prepare`,
    `mmap_action_complete`, `vm_committed_as`;
  - `mm/mmap.c` itself: `find_vma_intersection`, `find_vma_prev`,
    `may_expand_vm`, `mlock_future_ok`, `stack_guard_gap`,
    `vm_stat_account`, `vma_set_page_prot`;
  - `mm/memory.c`: `free_pgtables`, `unmap_vmas`;
  - mutex, percpu-counter, file-table, backing-dev, perf-event,
    commoncap, shmem, and mm-init transcription units.

### `mm/mmap.c`

Of 77 raw undefined names:

- 31 are now source-level genuine or architecture/handwritten boundary
  implementations outside the transcription population:
  - existing genuine maple, mmap-lock, rwsem, spinlock, mlock, mmu-gather,
    vma-init, and min-addr providers;
  - this wave adds `mapping_rmap_tree_insert_after` and
    `refcount_warn_saturate` to the genuine set;
  - six architecture providers (`arch_get_unmapped_area*`, pkeys, TLB flush,
    boot CPU data, page-protection conversion) are outside the manifest
    transcription population;
  - `const_current_task` is again a linker alias.
- 39 remain object-level transcription providers.  Most importantly:
  - `mm/vma.c` itself supplies about a dozen central operations:
    `__install_special_mapping`, `__vm_munmap`, `do_brk_flags`,
    `do_vmi_align_munmap`, `do_vmi_munmap`, `expand_downwards`,
    `mmap_region`, `remove_vma`, `unmap_region`, `unmapped_area`,
    `unmapped_area_topdown`, and `vma_wants_writenotify`;
  - `mm/memory.c`, `mm/gup.c`, `mm/rmap.c`, `mm/util.c`, `mm/shmem.c`,
    `mm/vmstat.c`, `mm/mm_init.c` remain large transcription dependencies;
  - `_printk`, `simple_strtoul`, file/exec/fork/security/percpu-counter and
    parameter support remain transcription providers.

## Cyclic dependency problem

`mm/vma.c` and `mm/mmap.c` are mutually dependent:

- `vma` calls lookup/policy/accounting helpers implemented in `mmap`;
- `mmap` calls central unmap/map/expand/special-mapping operations implemented
  in `vma`.

Byte-exact transcriptions are ABI-compatible execution boundaries, so this is
not a hard conversion-order blocker.  It is, however, a validation-cost
multiplier: converting either unit alone leaves many of its most important
dynamic interactions on transcription code, while converting both together
creates a very large blast radius and requires a combined stateful oracle
model.

## Principal semantic cost centers

### `mm/vma.c`

- VMA merge state machine (`vma_merge_struct`) across before/after/middle
  cases, anon-vma compatibility, file equality, mempolicy equality, and exact
  pgoff/anon-pgoff adjacency;
- VMA prepare/commit/detach/reattach paths using maple-tree states and the
  detached-tree `mt_detach` machinery;
- mmap prepare/complete driver-hook ordering, file pinning/replacement,
  userfaultfd context lists, KSM flag timing, and error unwinding;
- unmap gather/complete/abort state (`vma_munmap_struct`) including partial
  failure and `MAP_FIXED` gap behavior;
- file-rmap and anon-rmap linking/unlinking order, batching, and lock ordering;
- `mm_take_all_locks()`/`mm_drop_all_locks()` nested anon-vma/mapping lock
  acquisition, deadlock avoidance, and exact unlock ordering;
- stack expansion and unmapped-area search in both directions, including
  guard gaps, alignment, address wrapping, and architecture callbacks;
- internal bit-flag `vma_flags_t` representation and exact use of the new
  split file/anon pgoff words in `vm_area_struct`;
- alternative-instruction patching metadata and nonempty `.bss` state.

### `mm/mmap.c`

- `brk`/`mmap`/`munmap` system-call ABI behavior, error paths, rlimit and
  accounting decisions, populate semantics, and mmap-lock killable/downgrade
  ordering;
- `mmap_region` interaction with the VMA unit, filesystem `mmap_prepare` /
  `mmap` hooks, security hooks, mempolicy/KSM/hugetlb/shmem branches,
  userfaultfd, perf, audit, uprobes, and write-notify behavior;
- `exit_mmap` teardown order across detach, unmap, free_pgtables, TLB gather,
  file closing, and mm accounting;
- `dup_mmap` fork duplication, anon-vma forking, maple duplication, file
  references, mmseq/mm-wide state, and error unwinding;
- special-mapping vm_ops and architecture hooks;
- initcall/core-param/module-param metadata, `.init.text`, `.init.setup`,
  once data, read-mostly and ro-after-init placement;
- `CREATE_TRACE_POINTS` mmap tracepoint composition;
- alternative-instruction patching and `.altinstr_aux` composition;
- four exact ordered export records.

## Required validation shape for a future conversion

A credible conversion must include at least:

1. exact layout assertions for `vm_area_struct` including the split
   file/anon pgoff words and shared rb/augmented fields, `mm_struct`,
   `vma_merge_struct`, `mmap_state`, `vma_munmap_struct`, maple iterator
   states, file/inode/address_space, anon-vma chain, and vm_flags storage;
2. oracle-co-linked stateful differential testing of merge/split/expand/
   shrink/modify/mmap/munmap/brk/fork/exit sequences, not only return-value
   unit tests;
3. exact ordered maple/rmap/locking/alloc/file/TLB event comparison;
4. overlapping ranges, duplicate pgoffs, anon/file mappings, guard gaps,
   stack growth directions, `MAP_FIXED` replacement and abort paths,
   near-`ULONG_MAX` addresses, split-word anon pgoff boundaries, mempolicy/
   writenotify flag classes, userfaultfd-present/absent cases, and error
   injection at allocation/preallocation/file/driver-hook boundaries;
5. integration boot plus mmap-heavy smp stress and a long soak because these
   units are on essentially every process-memory operation;
6. exact non-text section placement for `mmap`'s init, parameter, once,
   read-mostly, ro-after-init, tracepoint, alternative-instruction, and export
   metadata.

## Recommended ordering

Do not start either parent unit in the next small-unit wave.  A reasonable
future sequence is:

1. continue with leaf mm dependencies (`mm/mincore.c`, `mm/pagewalk.c`,
   `mm/readahead.c`, selected `mm/util.c` pieces only if the unit boundary
   remains coherent) and synchronization infrastructure as separate waves;
2. convert `mm/vma.c` as a dedicated large wave after rmap/memory/util
   dependency inventory is intentionally narrowed and a reusable mmap-state
   oracle harness exists;
3. convert `mm/mmap.c` immediately afterward or as the second half of a
   planned two-stage program, reusing the same harness and then extending it
   to syscall/brk/exit/fork sequences.

Attempting both in one ordinary wave would likely reproduce the maple-scale
cost several times over while producing weaker evidence.  Attempting either
one casually as a fourth wave-10 unit would have invalidated the wave-size
and validation-depth doctrine.

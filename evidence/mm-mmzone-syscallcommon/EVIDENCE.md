# Batch 0203 — kernel/entry/syscall-common.c + mm/mmzone.c

## Scope

syscall trace wrappers (object-level-verified empty in this config) and
the pgdat/zone iteration machinery plus lruvec initialization.

## Validation teeth

lruvec_init executes for every memory cgroup/node lruvec during mm
initialization at boot — genuine boot coverage. next_zone/zonelist
iteration is memory-allocator-adjacent hot infrastructure.

## Composition resolutions

- Object-level ground truth: upstream's own syscall-common.o compiles to
  endbr64;ret — the empty-body transcription is byte-level exact, the
  gold standard of config-resolution evidence
- Macro dead-argument exactness: next_online_node discards its argument
  textually — pgdat->node_id is never evaluated upstream; no spurious
  read transcribed (self-review catch pre-compile)
- WRITE_ONCE volatility in __list_del: prev->next volatile write exact,
  next->prev plain — the batch-0194 volatility class recurring correctly
- NUMA-unset constant chains: NODE_DATA=&contig_page_data,
  first_online_node=0, next_online_node=MAX_NUMNODES — all documented
  constant-folds with structure preserved
- LIST_POISON values with ILLEGAL_POINTER_VALUE config exactness
- zone_in_nodemask constant-true structural preservation

## Harness catches

1. dead macro-argument spurious read — self-review pre-compile
2. WRITE_ONCE volatile requirement — caught in write-order verification
3. addr_of_mut static-mut safety reclassification (newer rustc)

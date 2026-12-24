# Stage-3 independent review — batch 0193 (migration.c + affinity.c)

First execution of the goal-mandated Stage-3 process: semantic divergence
review of closed-batch artifacts against upstream, independent of the
compile/boot gates.

## Method

Line-by-line control-flow comparison of each transcribed function against
verbatim upstream, plus expansion-chain verification of every macro/inline
composition to its final primitive (not merely its first expansion level).

## Findings

### F1 — REAL DIVERGENCE (corrected, re-validated through all stages)

affinity.c `kzalloc_objs(*masks, nvecs)` composition omitted the
`size_mul` SATURATING-multiplication semantics: the expansion chain
(kzalloc_objs → __alloc_objs → size_mul) saturates to SIZE_MAX on overflow,
which kmalloc then fails. The initial transcription used plain usize
multiplication — identical behavior for all realistic nvecs but divergent
in the overflow edge. Corrected to checked_mul/None→usize::MAX exact
saturation. Full expansion chain additionally verified: default_gfp() with
no args = GFP_KERNEL exact; alloc_hooks is pass-through with
CONFIG_MEM_ALLOC_PROFILING unset (verified absent from .config);
_kzalloc_noprof adds __GFP_ZERO exactly.

### F2 — verified exact (no divergence)

- migration.c control flow: all five functions — branch order, early-return
  order, EBUSY reschedule path, mask/unmask pairing — exact.
- irq_force_complete_move iteration protocol exact (parent chain walk with
  first-hit return).
- Unsigned arithmetic semantics: nvecs - post_vectors potential-underflow
  sites — release-mode Rust wrapping matches C defined wrapping; same
  reachability both sides.
- irqd bit compositions, cpu_online_mask composition, array-decay of
  irq_default_affinity, cpumask_var_t forms — verified exact.
- assert_raw_spin_locked SMP-active (not debug-gated) verified — a naive
  reading would have dropped it as debug-only; it is NOT.

## Process verdict

The expansion-chain verification depth is the key differentiator from
Stage-1 structural audit: F1 was invisible to name-coverage analysis
(functions matched, exports matched, boot passed) because the divergence
was inside a macro expansion two levels deep. Stage-3 review protocol for
future batches: every macro/inline composition must be expanded to its
final primitive with config-verified resolution at each level.

Re-closure executed: corrected artifact rebuilt, re-booted, patch
regenerated, audit re-run.

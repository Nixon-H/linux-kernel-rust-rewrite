# Batch 0193 candidate — kernel/irq affinity+migration cluster

Status: SCOPED, transcription not started. Sized for fresh-session execution.

## Cluster composition (multi-file batch — amortizes closure fixed cost)

- kernel/irq/affinity.c (124 lines): default_calc_sets, irq_create_affinity_masks,
  irq_calc_affinity_vectors — group-spread affinity mask construction
- kernel/irq/migration.c (139 lines): irq_fixup_move_pending, irq_force_complete_move,
  irq_move_masked_irq, __irq_move_irq, irq_can_move_in_process_context — SMP irq
  migration fixup machinery

Both linked in validation config, both boot-active (smp=2 boot exercises irq
migration paths). Zero exports between them — pure internal machinery.

## Coupling analysis (the depth warnings)

1. migration.c: irqd_* accessor compositions (irqd_clr_move_pending,
   irqd_irq_disabled, irqd_irq_masked, irqd_get_parent_data) — bit-test/set
   inlines on irq_data state; irq_data_to_desc container_of (solved pattern
   from batch-0192 — direct cast). cpumask operations heavy: cpumask_and/
   cpumask_any/cpumask_empty etc — VERIFY which are bindgen-available vs
   header-inline requiring composition before transcription.
2. affinity.c: allocation machinery (kzalloc/kfree of cpumask arrays,
   cpumask_var_t) — the allocation-composition question needs the established
   pattern check (how prior migrations compose kmalloc-family; kunit_kzalloc
   absence precedent from printf batch).
3. Both consume struct irq_affinity_desc layout — verify bindgen presence.

## Execution sequence

scaffold extraction is generated (tools/scaffold_migration.py per file).
Transcribe per the raw-extraction discipline, compile-gate both objects,
wire both in kernel/irq/Makefile single batch, boot regression is the
differential validation (SMP irq machinery is boot-exercised), close through
driver batch id 0193.

## Alternative candidates if cluster proves too coupled

- kernel/irq/resend.c (194) — resend machinery, moderate coupling
- arch/x86/kernel/irq_64.c (77) — x86 irq entry support, boot-critical,
  different migration class (arch)
- kernel/locking/qrwlock.c (92) — queued rwlock, extreme validation teeth
  (lock primitives constantly exercised) but subtle-memory-ordering risk class

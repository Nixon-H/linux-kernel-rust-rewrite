# Batch 0193 — kernel/irq migration.c + affinity.c cluster migration evidence

First multi-file cluster batch: two coupled irq-subsystem files closed
together, amortizing closure fixed cost per the bulk mandate.

## Content

migration.c (139 lines): irq_fixup_move_pending, irq_force_complete_move,
irq_move_masked_irq, __irq_move_irq, irq_can_move_in_process_context — SMP
irq migration fixup machinery.

affinity.c (104 lines): default_calc_sets, irq_create_affinity_masks,
irq_calc_affinity_vectors — multiqueue affinity mask construction.

## Composition decisions (all config-verified)

1. irqd_* accessors: bit operations on common->state_use_accessors with exact
   IRQD bit values (SETAFFINITY_PENDING=BIT(8), PER_CPU=BIT(11),
   IRQ_DISABLED=BIT(16), IRQ_MASKED=BIT(17)); the __irqd_to_state ACCESS_PRIVATE
   expansion verified against the bindgen irq_common_data layout.
2. cpumask operations: three new helper shims added to the canonical helper
   layer (cpumask_intersects, cpumask_clear in helpers/cpumask.c;
   warn_on_once single-site + raw_spin_is_locked in helpers/bug.c) — the
   program's established mechanism for header-inline machinery. Existing
   shims reused (cpumask_empty/copy/weight).
3. cpu_online_mask composition: &__cpu_online_mask exactly as the upstream
   macro. irq_default_affinity: cpumask_var_t single-element array
   (CPUMASK_OFFSTACK unset).
4. WARN_ON_ONCE single-site shim: function-local static IS the exact
   per-expansion-site state since upstream has exactly one expansion.
5. assert_raw_spin_locked is SMP-active (not debug-gated): BUG_ON composition
   through the raw_spin_is_locked shim.
6. kzalloc_objs exact composition: __kmalloc_noprof with GFP_KERNEL|__GFP_ZERO.
7. irq_do_set_affinity/group_cpus_evenly extern against still-C objects —
   cross-object linking documented (manage.c/group_cpus.c migration pending).
8. c_bool does not exist in this toolchain's core::ffi — C bool ↔ Rust bool
   direct (ABI-identical).

## Validation coverage honesty

- irq_calc_affinity_vectors/irq_create_affinity_masks: consumed by
  drivers/base/platform.c during device init — boot-exercised for platform
  devices requesting affinity.
- irq_move machinery: fires on cpuhotplug/vector-cleanup paths — lightly or
  not exercised in tiny-config boot (no CPU hotplug events). Compile+link
  validation strong (all externs resolved), boot regression validates
  non-corruption of executed paths. Gap documented as inherent to the
  validation config.
- Boot regression itself: SMP irq setup exercises irq subsystem continuously.

## Validation matrix

(pending)
| Gate | Result |
|---|---|
| Compile | zero errors zero warnings both objects — after c_bool→bool correction (c_bool absent in this toolchain core::ffi), improper_ctypes precedent allow, redundant-extern removal (helper bindings auto-generate), masks single-binding correction |
| Full boot regression | **1224 pass / 0 fail, boot complete, zero genuine adverse lines** — pure-Rust irq migration+affinity linked through SMP boot |
| Patch verify | byte-exact both directions — 7-path cluster patch (2 artifacts, Makefile, 2 deletions, 2 helper control files) |

Cluster economics note: first multi-file batch — two files closed in one
closure cycle, amortizing the fixed boot+verify+audit cost per the bulk
mandate. Helper-shim additions (cpumask_intersects/clear, raw_spin_is_locked,
warn-on-once single-site) are reusable infrastructure for all future irq/mm/
sched migrations.

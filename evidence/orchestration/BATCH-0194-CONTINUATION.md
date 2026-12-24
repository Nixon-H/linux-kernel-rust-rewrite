# Batch 0194 — kernel/irq cpuhotplug.c + resend.c continuation surface

Status: composition inventory partially resolved, transcription NOT started.
Execute with fresh budget — this is the deepest irq-adjacent batch so far.

## Config facts (verified)

- CONFIG_GENERIC_IRQ_EFFECTIVE_AFF_MASK=y — effective-affinity real variant
- CONFIG_HARDIRQS_SW_RESEND=y — full resend content live (tasklet machinery)
- CONFIG_SMP=y, NR_CPUS=2, GENERIC_PENDING_IRQ=y

## cpuhotplug.c composition inventory

RESOLVED:
- irqd accessors follow batch-0193 pattern exactly; additional bits needed:
  IRQD_IRQ_STARTED=BIT(22), IRQD_AFFINITY_MANAGED=BIT(21),
  IRQD_MANAGED_SHUTDOWN=BIT(23), IRQD_SINGLE_TARGET=BIT(24),
  IRQD_HANDLE_ENFORCE_IRQCTX=BIT(27) — plus irqd_is_managed_and_shutdown
  (compound: MANAGED | MANAGED_SHUTDOWN both set — verify exact upstream def)
- irq_data_get_affinity_mask/effective_affinity_mask: direct field reads
  (d->common->affinity / ->effective_affinity, cpumask_var_t arrays — as_ptr)
- irq_desc_get_pending_mask: desc->pending_mask (internals.h inline)
- irq_data_get_irq_chip: d->chip trivial inline

UNRESOLVED — extract carefully at transcription time:
- cpumask_any_but, cpumask_test_cpu, cpumask_subset — helper shims needed
  (add to helpers/cpumask.c per established pattern; cpumask_test_cpu is a
  const-bitop — check for existing helper first)
- cpumask_pr_args — printk %*pbl cpumask-format argument pair composition
  (expands to nr_cpu_ids, cpumask_bits(m) — two variadic args; exact)
- pr_warn/pr_debug/pr_debug_ratelimited/pr_warn_ratelimited — printk-level
  wrappers; ratelimited variants embed per-site ratelimit statics (0192
  pattern) — pr_debug may compile to dynamic-debug or no-op depending on
  DEBUG/dynamic config — VERIFY CONFIG_DYNAMIC_DEBUG first
- smp_processor_id — debug-smp-processor-id composition (config-verify
  CONFIG_DEBUG_PREEMPT effect; raw_smp_processor_id variant)
- housekeeping_enabled/housekeeping_cpumask(HK_TYPE_MANAGED_IRQ) —
  housekeeping subsystem cross-link (still-C — extern)
- irq_shutdown_and_deactivate, irq_startup_managed, irq_set_affinity_locked —
  internals.h cross-links to still-C manage.o/irqdesc.o (extern decls)
- for_each_active_irq/irq_to_desc/irq_lock_sparse scoped iteration and the
  scoped_guard(raw_spinlock_irq, ...) RAII composition — RESTRUCTURE
  CAREFULLY: scoped guards are C cleanup-attribute machinery; the Rust
  equivalent is explicit lock/unlock pairing — DOCUMENT the adaptation and
  demonstrate equivalence per goal section 2 (behavioral equivalence, not
  blind syntax). lockdep/irq variants: raw_spin_lock_irq+unlock_irq exact.
- irq_migrate_all_off_this_cpu tail extraction incomplete — finish reading
  raw file lines 150-190

## resend.c composition inventory

UNRESOLVED MAJORITY — key pieces:
- HLIST_HEAD/HLIST machinery — hlist_entry/hlist_del_init/hlist_empty —
  pointer-chase compositions over bindgen hlist layout (check bindgen)
- DEFINE_RAW_SPINLOCK static + tasklet DECLARE_TASKLET static — the tasklet
  struct layout + tasklet_schedule/tasklet_setup interface — resend_irqs is
  the callback; desc->handle_irq(desc) invocation inside lock-dropped window
  — EXACT lock protocol transcription is the correctness-critical piece
- guard(raw_spinlock_irq) RAII — same restructure class as above
- irqd_is_handle_enforce_irqctx, irq_settings_is_nested_thread — bit/field
  accessors (irq_settings in internals.h — the settings-use-accessors word)
- irq_set_irqchip_state extern (still-C manage/chip), IRQCHIP_STATE_PENDING
  const, scoped_irqdesc_get_and_buslock — deeper scoped machinery
- irq_inject_interrupt: GENERIC_IRQ_INJECTION config — VERIFY config status
  first; if unset the function compiles out upstream and the migration must
  match (config-verified absence documented)

## Validation design

cpuhotplug paths fire only on CPU hotplug events — NOT exercised in tiny
boot (same inherent gap as migration move paths; document honestly).
resend machinery fires on retrigger paths — partial boot coverage possible.
Primary validation remains compile+link plus full boot regression; consider
whether the irq KUnit configs (IRQ_KUNIT_TEST, REFCOUNT_INTERRUPT) exercise
any of these paths — investigate before dismissing supplementary validation.

## Execution discipline reminder

- Scaffold extraction first per file; transcribe from raw text only
- New helper shims extend the control-file set — manifest control updates
- Batch id 0194; patch reference recon-0193
- Stage-3 review after closure per the new mandatory protocol

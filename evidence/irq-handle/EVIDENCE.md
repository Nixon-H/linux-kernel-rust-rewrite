# Batch 0195a — kernel/irq/handle.c evidence

The core interrupt handling file — deepest boot-critical-path migration to
date: every interrupt in the system flows through this code. Split from the
originally-planned handle+spurious cluster (0195b = spurious.c follows;
note_interrupt cross-links exactly as upstream's object separation).

## Scope

- handle_bad_irq (EXPORT_SYMBOL_GPL), no_action (EXPORT_SYMBOL_GPL),
  warn_no_thread, __irq_wake_thread, the irqhandler-duration-check machinery
  (static key + __setup boot param + ratelimited warn), __handle_irq_event_percpu,
  handle_irq_event_percpu, handle_irq_event
- print_irq_desc debug.h inline — verbatim duplication of batch-0192
  composition (C static-inline duplication semantics)
- CONFIG_GENERIC_IRQ_MULTI_HANDLER absent — handle_arch_irq/set_handle_irq/
  generic_handle_arch_irq compile out upstream — config-verified exclusion

## Config-verified eliminations (all documented in artifact header)

- TRACEPOINTS absent → trace_irq_handler_entry/exit are empty static inlines
- LOCKDEP absent → lockdep_hardirq_threaded() = do{}while(0)
- JUMP_LABEL absent → static keys reduce to atomic-count reads

## New infrastructure — kernel-wide reusable

Whole-composition shims in rust/helpers/irq.c (verbatim upstream inlines in C,
documented FFI-composition surface, elimination candidates for deep migration):
kstat_incr_irqs_this_cpu, local_clock, irqs_disabled, local_irq_disable,
irq_settings_can_thread, irq_settings_no_debug, static_branch_unlikely_false,
static_branch_enable_false, warn_once_irq_enabled (the full WARN_ONCE macro
with embedded once-static).

The .init.setup linker-section mechanism: first __setup boot-parameter
registration in Rust — exact __setup_param expansion (string in .init.rodata,
obs_kernel_param layout reconstructed field-for-field in .init.setup,
init-only function in .init.text). Zero reduction: the
irqhandler.duration_warn_us boot param is live exactly as upstream.

## Type-exactness milestones

- irqreturn_t newtype (irqreturn(pub c_uint)) used exactly — bitwise-or
  composition on .0 with reconstruction
- irqaction dev_id accessed through the anonymous union __bindgen_anon_1
  (exact upstream layout)
- C implicit conversions made explicit and documented: irq as c_int at
  handler call boundary, add_interrupt_randomness c_int parameter
- kstrtoul composed exactly: 64-bit inline over migrated kstrtoull symbol

## Harness-caught defects during transcription

1. print_irq_desc body initially hand-waved — caught in self-review BEFORE
   compile (memory-transcription trap class); replaced with verbatim
   batch-0192 composition
2. WARN_ONCE initially mangled (condition/print polarity inverted) — caught
   in self-review; redesigned as whole-macro shim preserving exact semantics
   (print-once but condition-true-every-time)
3. obs_kernel_param absent from bindgen — layout reconstructed from init.h
4. dev_id union access, c_ulong/c_long kernel-ffi type divergence, static
   mut Sync requirements — compile-caught mechanical fixes

## Validation design

MAXIMUM boot teeth: every interrupt during boot flows through
handle_irq_event → __handle_irq_event_percpu → note_interrupt. The boot
regression is comprehensive differential validation of the exact transcription.
Adverse-line discipline: zero tolerance for spurious-irq reports, handler
warnings, IRQ timing complaints, missed interrupts in boot log.

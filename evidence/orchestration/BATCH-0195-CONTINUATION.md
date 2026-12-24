# Batch 0195 — kernel/irq handle.c + spurious.c continuation surface

Status: inventory complete, transcription NOT started. Multi-session depth —
the irq flow-handling core proper. Boot-critical-path validation teeth:
every interrupt in the system flows through this code.

## Symbol inventory — handle.c (295 lines)

- handle_arch_irq: __ro_after_init fn-pointer global (CONFIG-dependent)
- handle_bad_irq — EXPORT_SYMBOL_GPL; uses print_irq_desc (ALREADY
  transcribed in dummychip.c.rs batch-0192 — reuse composition),
  kstat_incr_irqs_this_cpu (per-cpu composition), ack_bad_irq extern
- no_action — EXPORT_SYMBOL_GPL trivial
- warn_no_thread: test_and_set_bit(IRQTF_WARNED) — shim EXISTS; direct printk
- __irq_wake_thread: action->thread->flags & PF_EXITING (task_struct flags
  access — NEW coupling), wake_up_process machinery (scheduler cross-link)
- irqhandler_duration_check: DEFINE_STATIC_KEY_FALSE + __setup boot param +
  duration timing — static-key machinery NEW coupling (config-check
  CONFIG_IRQ_TIMINGS or similar first — may be config-gated out!)
- __handle_irq_event_percpu / handle_irq_event_percpu / handle_irq_event:
  the irqaction traversal loop — for_each_action_of_desc macro, IRQTF_*
  thread flags, irqreturn_t bit compositions, tracepoints
  (trace_irq_handler_entry/exit — tracepoint macro machinery, NEW deep
  coupling — check whether CONFIG_TRACEPOINTS even enables these)
- set_handle_irq __init + generic_handle_arch_irq (noinstr, asmlinkage) —
  the arch entry path itself

## Symbol inventory — spurious.c (419 lines)

- poll_spurious_irqs + DEFINE_TIMER static — timer_list machinery NEW
  coupling (timer_setup/mod_timer compositions)
- irq_poll_cpu global export
- try_one_irq/misrouted_irq/poll_spurious_irqs: the poll machinery
- bad_action_ret/__report_bad_irq/report_bad_irq: printk compositions
- note_interrupt: the core spurious-detection state machine — irqreturn_t
  values, IRQS_* state bits, desc->irqs_unhandled fields, random irq
  injection for testing (get_random_u32?), the 99k/100k unhandled threshold
  logic with panic/warn paths
- noirqdebug __read_mostly + noirqdebug_setup + __setup
- check_irq_resend consumption etc.

## NEW coupling classes to resolve BEFORE transcription

1. tracepoint machinery: trace_irq_handler_entry/exit — verify
   CONFIG_TRACEPOINTS and whether these compile to no-ops in validation
   config (likely yes — tracepoints compile to static-key-gated near-noops
   when disabled; composition may be documentable as config-verified)
2. static keys: DEFINE_STATIC_KEY_FALSE/static_branch composition
3. timer_list: DEFINE_TIMER static init + timer_setup/mod_timer externs
4. wake_up_process/sched thread flags: PF_EXITING value, task_struct field
   access through bindgen
5. kstat per-cpu irq counters: kstat_incr_irqs_this_cpu composition
6. irqreturn_t bit values: IRQ_NONE/IRQ_HANDLED/IRQ_WAKE_THREAD exact
7. asmlinkage/noinstr annotations: Rust-side equivalents (noinstr is a
   compiler instrumentation directive — document as non-semantic for
   behavioral equivalence or find the kernel-rust convention)
8. irq_desc_get_irq inline: desc->irq_data.irq trivial
9. get_random_u32/get_random_once — random subsystem cross-link

## Established reusable surface (do NOT re-resolve)

- print_irq_desc composition: dummychip.c.rs batch-0192
- test_and_set_bit shim, all spinlock variants, cpumask family
- irqd accessor pattern, IRQS_* internals values, istate field access
- hlist/tasklet/ratelimit compositions: batch-0194 artifacts as reference
- RAII-guard explicit-pairing pattern with per-site equivalence argument

## Validation design

MAXIMUM boot teeth: every interrupt during boot flows through
handle_irq_event and note_interrupt — the entire boot interrupt workload
validates the migration. Boot regression 1231/0 baseline is the acceptance
gate. Watch for: missed interrupts (device timeouts), spurious-irq reports
in boot log, IRQ timing warnings — zero-tolerance adverse-line discipline.

## Execution discipline

Given depth: consider splitting into 0195a (handle.c) and 0195b (spurious.c)
if coupling resolution diverges. Both files in one closure preferred for
amortization but quality gates dominate. Batch id 0195; patch reference
recon-0194.

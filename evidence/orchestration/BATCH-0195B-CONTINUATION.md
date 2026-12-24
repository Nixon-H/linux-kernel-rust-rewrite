# Batch 0195b — kernel/irq/spurious.c continuation surface

Status: COMPLETE verbatim extraction captured (all 419 lines read raw),
composition inventory ~90% resolved. Transcription not started.

## Config facts

- CONFIG_PREEMPT_RT absent (count 0) — the IS_ENABLED(PREEMPT_RT) branches
  compile to false — the irqfixup/irqpoll setup functions take the
  non-RT path exactly. IS_ENABLED composition documented.
- Batch-0195a dependency: handle_irq_event cross-links to the MIGRATED
  handle_rust implementation — direct extern, exact.

## Fully-resolved constants

IRQF_SHARED=0x80, __IRQF_TIMER=0x200, IRQF_IRQPOLL=0x1000,
IRQS_SPURIOUS_DISABLED=0x2, IRQS_POLL_INPROGRESS=0x8, IRQS_PENDING=0x200,
IRQ_PER_CPU=(1<<9) for irq_settings_is_per_cpu, SPURIOUS_DEFERRED=0x80000000,
IRQ_NONE=0/IRQ_HANDLED=1/IRQ_WAKE_THREAD=2 (irqreturn_t .0 values),
POLL_SPURIOUS_IRQ_INTERVAL=(HZ/10).
desc fields verified in bindgen: depth, irq_count, irqs_unhandled,
last_unhandled (c_ulong), threads_handled (atomic_t),
threads_handled_last (c_int — NOTE: signed!).

## Composition inventory

SOLVED PATTERNS (reuse exact):
- guard(raw_spinlock) → explicit pairing (try_one_irq — no early exits in
  the guarded body? VERIFY — there ARE return statements inside! The guard
  releases on all exits — the explicit-pairing adaptation needs care here:
  transcribe with unlock before EACH return or restructure to single-exit —
  document whichever is chosen with equivalence argument)
- for_each_irq_desc — DIFFERENT from for_each_active_irq: iterates
  irq_to_desc with null-skipping — extract exact expansion from irqnr.h
- smp_processor_id, irqd accessors, istate access, print compositions
- atomic_inc_return/atomic_dec/atomic_read — check helpers first
- READ_ONCE volatile reads (istate, desc->action) — read_volatile exact
- pr_err/pr_emerg/pr_info/pr_cont level prefixes: 3/0/6/6-cont/4 — pr_cont
  has NO level prefix (KERN_CONT = empty string "")
- time_after(jiffies, x) = ((long)((b)-(a)) < 0) signed-wrap comparison
- jiffies extern (global in bindings?)

NEW INFRASTRUCTURE REQUIRED:
1. timer machinery: DEFINE_TIMER static composition (timer_list layout,
   TIMER_INITIALIZER field-exact), mod_timer extern, timer_setup — extract
   exact struct layout from bindgen timer_list
2. module_param machinery: kernel_param struct + linker section emission
   (like .init.setup but param sections) — NOIRQDEBUG/IRQFIXUP params;
   CONFIG_MODULES status check first — may simplify or not; the params are
   builtin-only here. VERIFY how deep: module_param_named expansion chain
3. irq_disable extern (internals cross-link, still-C manage.o)
4. dump_stack extern (main bindings)
5. local_irq_enable shim needed (disable exists; add enable counterpart)
6. irq_settings_is_polled — _IRQ_IS_POLLED bit — IRQ_IS_POLLED value still
   needed from irq.h enum extraction
7. __read_mostly section annotation — link_section .data..read_mostly?
   verify exact section name
8. misrouted_irq/poll loops use for_each_irq_desc — see above
9. noirqdebug/irqfixup __setup entries — .init.setup mechanism SOLVED in
   batch-0195a (exact pattern reusable)
10. irq_poll_cpu/irqfixup/noirqdebug globals — noirqdebug is EXPORTED?
    check upstream export status (it's extern-consumed by other files —
    module_param machinery implies sysfs visibility)

## High-risk transcription notes

- note_interrupt is an intricate state machine — transcribe from the raw
  extraction ONLY, especially: the threads_handled_last SPURIOUS_DEFERRED
  bit logic, the IRQ_WAKE_THREAD deferral branches, irqs_unhandled
  decrement ordering in the misrouted path, the 99900/100000 threshold
  logic with irq_count reset placement
- desc->irqs_unhandled -= ok — unsigned arithmetic wraparound exactness
- try_one_irq early-exit RAII adaptation — see above
- irqreturn_t comparisons use .0 extraction exactly as batch-0195a
- bad_action_ret takes irqreturn_t BY VALUE — bit composition exact

## Validation design

MAXIMUM boot teeth: note_interrupt executes for EVERY interrupt at boot.
The boot regression interrupt workload exercises the state machine
comprehensively. Watch adverse lines: "nobody cared", "Disabling IRQ",
"bogus return value", spurious counts — zero tolerance.

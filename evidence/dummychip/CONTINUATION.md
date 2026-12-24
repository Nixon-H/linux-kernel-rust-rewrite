# Batch 0192 — kernel/irq/dummychip.c continuation surface

Status: ANALYSIS COMPLETE — transcription not started. All binding resolution
and composition decisions mapped below. Execution is mechanical from here.

Note: this batch was originally assigned to the cloud pilot (blocked on org
quota). If the pilot ever runs it will use the same file set — coordinate
before executing locally (check for a batch-0192-dummychip branch on origin).

## Complete upstream content (verbatim extraction — do NOT re-extract from memory)

kernel/irq/dummychip.c in full: static fns ack_bad (print_irq_desc + ack_bad_irq),
noop (empty), noop_ret (return 0); struct irq_chip no_irq_chip (.name="none",
irq_startup=noop_ret, irq_shutdown/enable/disable=noop, irq_ack=ack_bad,
flags=IRQCHIP_SKIP_SET_WAKE); struct irq_chip dummy_irq_chip (.name="dummy",
same plus irq_mask/irq_unmask=noop, irq_ack=noop NOT ack_bad);
EXPORT_SYMBOL_GPL(dummy_irq_chip) ONLY.

## Composition resolution (verified against tree)

1. print_irq_desc — static inline in kernel/irq/debug.h, NOT in bindings.
   Must be transcribed into Rust as part of ack_bad's composition:
   - static DEFINE_RATELIMIT_STATE(ratelimit, 5*HZ, 5) — Rust static mut
     ratelimit_state; check bindgen ratelimit_state layout for field order
     (interval/burst), initialize exactly as the macro does
   - `if (!__ratelimit(&ratelimit)) return;` — composition: ___ratelimit (3
     underscores — the migrated+exported implementation in
     kernel-rust/lib/ratelimit.c.rs, export_c_symbol!(___ratelimit)) with
     func name c-string "print_irq_desc" — upstream __ratelimit is the
     2-underscore header inline passing __func__
   - printk sequence EXACT format strings (from debug.h verbatim):
     "irq %d, desc: %p, depth: %d, count: %d, unhandled: %d\n" (irq, desc,
       desc->depth, desc->irq_count, desc->irqs_unhandled)
     "->handle_irq():  %p, %pS\n" (desc->handle_irq twice)
     "->irq_data.chip(): %p, %pS\n" (desc->irq_data.chip twice)
     "->action(): %p\n" (desc->action)
     if action non-null: "->action->handler(): %p, %pS\n" (handler twice)
   - flag decode series EXACTLY in order, each `if desc->status_use_accessors & F:
     printk("%14s set\n", "F")`: IRQ_LEVEL IRQ_PER_CPU IRQ_NOPROBE IRQ_NOREQUEST
     IRQ_NOTHREAD IRQ_NOAUTOEN — then SAME FORMAT against desc->istate for:
     IRQS_AUTODETECT IRQS_REPLAY IRQS_WAITING IRQS_PENDING — IRQS_INPROGRESS/
     IRQS_DISABLED/IRQF_MASKED are ___PD = no-ops (FIXME comment upstream)
   - irq_desc layout fully in bindgen (depth/irq_count/irqs_unhandled/
     handle_irq/action/status_use_accessors verified); istate field is in
     irq_common_data or irq_desc — verify exact field path at transcription time
   - constants IRQ_LEVEL/IRQ_NOPROBE present in bindgen; verify each of the
     others + IRQS_* at transcription time
2. irq_data_to_desc — container_of(data->common, irq_desc, irq_common_data)
   composition — data->common is a *mut irq_common_data; container_of is
   byte-offset subtraction: (common as usize - offset_of!(irq_desc, irq_common_data))
   as *mut irq_desc
3. ack_bad_irq — extern, present in bindings
4. irq_chip statics — bindgen layout verified: all fn fields are
   Option<unsafe extern "C" fn(*mut irq_data) [-> c_uint]>. Rust statics must
   initialize ALL fields — explicit full-field initialization with None for
   unassigned (C zero-fill semantics exact). String fields are *const c_char
   (c"none"/c"dummy" literals — use core::ffi c"" with the documented x86
   signedness handling). flags field type c_uint with IRQCHIP_SKIP_SET_WAKE
   (present in bindgen).
   HAZARD: statics containing raw pointers/Options are fine in Rust statics
   only if the type is Sync-free — kernel precedent: use `static` with unsafe
   Sync wrapper per existing migration pattern (inspect how prior migrations
   declare bindgen-typed statics — grep for `static` in kernel-rust artifacts).
5. noop/noop_ret signatures must match the Option<fn> field types exactly.

## Validation design

irq subsystem is boot-critical — no_irq_chip/dummy_irq_chip are referenced
during irq setup. Full-boot regression zero-failure IS the differential
validation. print_irq_desc only fires on bad-irq events (not boot-exercised)
— documented coverage gap, acceptable since the struct instances (the actual
migration content) ARE boot-referenced.

## Closure

Standard driver sequence per batch-0191: compile → wire (kernel/irq/Makefile
— inspect pattern) → build → boot full → patchgen (recon ref batch-0191) →
verify → manifest → audit → commit. Batch id 0192.

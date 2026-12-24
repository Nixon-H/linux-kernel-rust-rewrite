# Batch 0192 — kernel/irq/dummychip.c migration evidence

First kernel/irq subsystem batch. The dummy interrupt chip implementation:
trivial surface, non-trivial depth — the composition required transcribing
the kernel/irq/debug.h print_irq_desc static inline in full (ratelimited
debug dump) since it is not a linkable symbol.

## Composition decisions (all verified against the tree)

1. print_irq_desc transcribed exactly: embedded static ratelimit state
   initialized as DEFINE_RATELIMIT_STATE does (lock zero/unlocked,
   interval=5*HZ, burst=5, flags=0); ___ratelimit composition through the
   migrated+exported ratelimit implementation with the exact __func__
   semantics; exact printk format strings and flag-decode series order
   (status_use_accessors: LEVEL/PER_CPU/NOPROBE/NOREQUEST/NOTHREAD/NOAUTOEN,
   then istate: AUTODETECT/REPLAY/WAITING/PENDING; the ___PD trio are
   upstream no-ops).
2. istate = macro over core_internal_state__do_not_mess_with_it (bindgen
   field verified).
3. IRQS_* constants absent from bindgen (internals.h private enum) — values
   transcribed exactly with provenance comments.
4. irq_data_to_desc container_of resolves to a direct cast — irq_common_data
   is the first field of irq_desc (verified bindgen layout).
5. printk = macro over _printk — composition uses bindings::_printk with
   the established .cast() discipline for kernel c_char (u8) vs c"" literal
   (i8) signedness.
6. irq_chip statics: full 35-field explicit initialization — C designated-
   initializer zero-fill semantics exactly. no_irq_chip NOT exported
   upstream; dummy_irq_chip EXPORT_SYMBOL_GPL — ksymtab registration
   verified present in object.
7. IRQCHIP_SKIP_SET_WAKE flags value from bindgen (16).

## Validation design

Pointer-identity coupling: chip.c compares `irq_data->chip == &no_irq_chip`
throughout irq core setup — boot-critical differential teeth. Any content
error (wrong fn pointers/flags) breaks interrupt handling catastrophically
and immediately during boot. print_irq_desc itself fires only on bad-irq
events — documented coverage gap for the debug-dump path (inherent, not
implementation defect).

## Validation matrix

(pending)
| Gate | Result |
|---|---|
| Compile | zero errors zero warnings — after c_char signedness casts (kernel u8 vs c"" i8), _printk composition, usize flags type |
| Full boot regression | **1224 pass / 0 fail, boot complete, zero adverse lines, zero irq-adverse lines** — pure-Rust dummy chip carrying interrupt-core pointer-identity comparisons through boot |
| Symbol registration | dummy_irq_chip + no_irq_chip data symbols + __export_symbol ksymtab entry verified in object |
| Patch verify | byte-exact both directions |

Harness-caught defects during closure: (1) link failure on `printk` — the
macro resolves to `_printk`, composition corrected to bindings::_printk per
established precedent; (2) kernel c_char=u8 vs c"" literal i8 signedness —
the batch-0186 lesson recurring at variadic boundaries, resolved with the
established .cast() discipline; (3) flags field type usize not c_ulong —
compiler authoritative over bindgen reading.

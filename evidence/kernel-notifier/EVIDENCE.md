# kernel/notifier.c — batch 0218 evidence

## Scope
kernel/notifier.c (602 lines): notifier chain core — atomic/blocking/raw/
srcu variants plus the die chain. 26 functions, 21 EXPORT_SYMBOL_GPL.
CONFIG_KPROBES=y — NOKPROBE_SYMBOL machinery live (first-in-program).

## Object-verified composition resolutions
- DEBUG_NOTIFIERS unset: validity guard compiles out.
- TRACEPOINTS unset: trace_notifier_* compile to zero.
- CONFIG_BUG unset: WARN zero-byte; BUT BUG() compiles to ud2 even
  without CONFIG_BUG — object-verified in srcu_init_notifier_head
  (js/ud2 sequence). Transcribed as asm ud2 exactly.
- spin_lock_irqsave/irqrestore: direct _raw_spin_lock_irqsave/
  _raw_spin_unlock_irqrestore extern calls — object-verified.
- rcu_read_lock/unlock: banked preempt composition with the asm-call
  preempt_schedule_thunk exactness (0210/0211-verified form).
- rcu_assign_pointer: barrier + WRITE_ONCE volatile store (x86 release
  is fence-free); dereference/access: volatile reads.
- rwsem/mutex/srcu/synchronize externs: consumption exactly as upstream
  inline chains reduce. mutex_init -> mutex_init_generic direct;
  init_srcu_struct -> init_srcu_struct_generic direct.
- system_state boot-time locking bypasses: live in all three variants.
- die_chain: all-zero static composition (banked zero-init spinlock
  finding) — 16 bytes .bss, LOCAL, exactly matching pristine.
- srcu_notifier_head field offsets object-verified: mutex 0, srcu
  0x190, head 0x1b0 — bindgen layout confirmed exact.

## First-in-program: NOKPROBE_SYMBOL emission
Exact upstream shape via global_asm: local 8-byte objects in
_kprobe_blacklist ("aw" flags), three entries, no .globl (LOCAL binding
exact). The internal notifier_call_chain references through a sym
operand — relocates correctly (expressed section-relative, cosmetic
difference from upstream's named local, accepted corpus-wide for
internal symbols). Section merged singular 0x18 exactly as pristine.

## Object verification results
- Undefined symbols: IDENTICAL (16 externs)
- Exported function set: IDENTICAL (21 GPL exports)
- .export_symbol: identical 0x130 sections
- die_chain: 16 bytes LOCAL both objects
- Documented tolerances: internal-function inlining decisions differ
  cosmetically (optimizer domain); the kbl relocation for the internal
  function is section-relative rather than name-relative — same final
  address, no semantic content.

## Review catches during transcription
- panic_const_sub_overflow emission from plain `-=` subtraction —
  upstream C subtraction is wrapping — corrected with wrapping_sub.
- fn-pointer call composition: unconditional transmute call, no NULL
  test (the batch-0212 rule).
- Rust-static kbl emission created fragmented sections + wrong bindings;
  replaced with exact global_asm emission.

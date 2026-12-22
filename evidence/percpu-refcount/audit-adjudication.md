# Audit adjudication: `lib/percpu-refcount.c` migration

Independent review evidence: `openrouter/free` auto-routed jobs completed 2026-12-22
(`audit/semantics-audit.md`, `audit/integration-audit.md`). Substitution disclosure:
`stealth/tinsel-alpha` was removed by OpenRouter (404 model-unavailable);
`google/gemma-4-31b-it:free` remained upstream rate-limited (429) after retries;
`z-ai/glm-5.3:free` consumed its entire token budget on hidden reasoning and produced zero
content. DeepSeek v4.1 Flash remains quota-blocked and is not counted as evidence.

## Semantics audit — verdict: no CRITICAL/MAJOR findings, ten MINOR items

Adjudication of the MINOR items:

1. "wrapping vs C signed-overflow UB" in the collection delta — rejected as a defect. The
   upstream expression `(long)count - PERCPU_COUNT_BIAS` is evaluated in unsigned arithmetic
   modulo 2^N by C's usual arithmetic conversions (unsigned long wins over long), so wrapping
   is the exact upstream-defined behavior, not a divergence. The Rust wrapping ops reproduce
   the identical bit pattern, which is what the runtime validation confirms end-to-end.
2. "write_volatile stricter than plain assignment" in per-cpu zeroing — accepted as a
   documented strictness choice, not a defect: the store must not be elided or reordered
   before the release store that publishes the mode change; volatile is the correct Rust
   primitive for the upstream plain store's required effect.
3. "guard on confirm_switch call" — equivalent by construction: the callback site always
   has confirm_switch set (user callback or noop), so the guard can never change behavior.
4. "double condition check in the wait loops differs from upstream" — rejected with evidence:
   the upstream `___wait_event` macro expansion in 7.3.7 explicitly contains a second
   `if (condition) break;` after `cmd` (include/linux/wait.h lines 320-323), and the Rust
   replication matches it exactly, including in `wait_event`/`wait_event_lock_irq`.
5. "explicit finish_wait is a structural difference" — rejected with evidence: the same macro
   expansion calls `finish_wait(&wq_head, &__wq_entry)` after the loop (line 325); the Rust
   replication is exact.
6. "lazy waitqueue initialization divergence" — accurate observation, already a documented
   implementation-strategy difference in the artifact header and EVIDENCE.md; soundness
   argument verified: initialization strictly happens-before any defined use.
7. "missing tryget/tryget_live header inlines" — intentional scope boundary, documented: the
   public inline fast-path API belongs to the header inventory row; the implementation's
   internal copies cover everything `lib/percpu-refcount.c` itself uses.
8. Remaining strictness/config notes — consistent with documented scope; no action.

## Integration audit — verdict: surface clean; two elevated findings refuted with evidence

1. "`ref_` vs `ref` field-naming critical defect" — refuted. bindgen renames C fields that
   collide with Rust keywords; `ref` becomes `ref_` while the layout is byte-identical to the
   upstream struct because the bindings are generated from the upstream header itself. The
   `offset_of!`/`container_of` math is computed on that same bindgen layout, so it is
   self-consistent by construction. Empirically refuted by the compilation and by the QEMU
   runs in which the RCU callback chain executes correctly through `data_from_rcu` (the
   kill/confirm lifecycle tests pass; count reaches exactly zero).
2. "missing mem_dump_obj helper" — refuted with evidence: `mem_dump_obj` is an exported
   kernel symbol present in the generated bindings (`pub fn mem_dump_obj` at line 19140 of
   `rust/bindings/bindings_generated.rs` in the validation build); no helper is required and
   the final build links warning-free.

One valid integration-level correction was driven by the export-matrix check rather than the
audit: the initial artifact emitted plain `EXPORT_SYMBOL` for all nine functions while
upstream uses `EXPORT_SYMBOL_GPL`. This was corrected before acceptance and verified in
`Module.symvers` (all nine `EXPORT_SYMBOL_GPL`).

## Test-logic defect found by validation (fixed before acceptance)

The first QEMU run failed `init_dead_then_reinit_revives`. Root-cause analysis against the
upstream documentation and source showed the implementation was correct and the test wrong:
`percpu_ref_reinit` restores the state after init *ignoring* `PERCPU_REF_INIT_DEAD`, so an
INIT_DEAD-only ref revives into percpu mode, where a plain put can never fire release. The
corrected test exercises the true kill/confirm/count-collection path. The corrected suite
passes 4/4 on the final binary across repeated boots.

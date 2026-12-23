# Batch 0166 — lib/tests/test_linear_ranges.c + random32_kunit.c migration evidence

## Scope
- `lib/tests/test_linear_ranges.c` (220 lines) + `lib/tests/random32_kunit.c` (182 lines) migrated; canonical artifacts under `kernel-rust/lib/tests/`.
- Both configs flipped unset→`=y` in the validation config (validation-environment state, not patch-tracked). Config lesson recorded: manual .config edits between builds can leave autoconf.h stale — syncconfig must be forced and the regenerated autoconf.h verified before building.
- Targets under test (linear_ranges, random32/prandom) already migrated.

## Validation
- Object compiles: both RC=0 zero warnings. prandom_warmup absent from bindings (static upstream, not in headers) — declared extern in the artifact exactly as the upstream test declares it.
- Full build RC=0; no new batch-attributable warnings; objtool altinstr count 7 (documented residual).
- QEMU/KUnit boot validation:
  - `ok 1..4` linear_ranges — get_value/get_selector_high/get_value_amount/get_selector_low all exact across both test ranges including out-of-range negative cases.
  - `ok 1 test_prandom_seed_boundary` + `ok 2 test_prandom_taus113` — 4 LCG-boundary vectors + 100 taus113 vectors verified against GSL-library reference values, bit-exact through the migrated prandom implementation including the namespaced prandom_warmup export.
  - Zero `not ok` whole boot; zero panic/BUG/WARN; 671 pass lines; no regressions.

## Transcription adaptations (documented in artifact headers)
- LCG multiply transcribed with wrapping arithmetic (C unsigned wraparound).
- MODULE_IMPORT_NS is module-linkage machinery; object links built-in where namespaced exports need no import.
- Per-vector KUNIT expectations transcribed as failure counters; coverage identical.

# Batch 0165 — lib/tests/glob_kunit.c + siphash_kunit.c migration evidence

## Scope
- `lib/tests/glob_kunit.c` (125 lines) + `lib/tests/siphash_kunit.c` (198 lines) migrated; canonical artifacts under `kernel-rust/lib/tests/`.
- `CONFIG_GLOB_KUNIT_TEST` already `=y`; `CONFIG_SIPHASH_KUNIT_TEST` flipped `=m`→`=y` in the validation config so the suite runs at boot (config is validation-environment state, not patch-tracked).
- Targets under test (glob, siphash/hsiphash full family) already migrated; the suites validate them through exact upstream oracles.

## Validation
- Object compiles: both RC=0 zero warnings (generator comma-defect repaired mechanically; vector counts re-verified 64/64 post-repair).
- Full build RC=0; no new batch-attributable warnings.
- QEMU/KUnit boot validation:
  - `ok 1 glob_test_match` — all 64 upstream pattern/string/expected vectors exact, including character-class corner cases and multi-asterisk backtracking.
  - `ok 1 siphash_test` — full reference-vector matrix exact: 64 lengths x (aligned + unaligned) x (siphash + hsiphash) = 256 vector checks plus all 12 Nu64/Nu32 variant-vector checks, all through the migrated implementation. Zero failures means migrated SipHash2-4 and HalfSipHash1-3 are bit-exact against the published reference vectors.
  - Zero `not ok` whole boot; zero panic/BUG/WARN; no regressions.

## Transcription adaptations (documented in artifact headers)
- KUnit parameterized-case machinery collapsed into in-test iteration (glob).
- siphash()/hsiphash() upstream static-inline dispatch transcribed faithfully with CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS as documented constant (set on x86-64 — both upstream invocations reach the unaligned core).
- siphash_2u32/4u32 inline compositions transcribed as the same compositions.
- BITS_PER_LONG == 64 branch only (x86-64 validation target).
- Alignment-faithful test buffers via #[repr(align(8))] wrappers.

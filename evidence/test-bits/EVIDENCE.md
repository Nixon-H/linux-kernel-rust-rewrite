# Batch 0172 — test_bits migration evidence

## Scope
`lib/tests/test_bits.c` -> `lib/tests/test_bits_rust.rs` (canonical
`kernel-rust/lib/tests/test_bits.c.rs`). Validates the const-eval
GENMASK/BIT macro family semantics (linux/bits.h) through exact
upstream known-answer vectors.

## Validation
- Compile: RC=0, zero warnings.
- Full build: RC=0.
- QEMU boot (`logs/boot-0172.log`): `bits_test_rust: pass:4 fail:0`,
  `ok 65 bits_test_rust`; zero boot-wide failures, no panic/Oops.
- Patch byte-exact verified forward (Makefile wiring + C deletion +
  artifact creation) and reverse (pristine restore).

## Transcription adaptations (documented in artifact header)
- GENMASK family transcribed as width-monomorphic Rust const fns with
  upstream-exact arithmetic `(!0 - (1<<l) + 1) & (!0 >> (BITS-1-h))`;
  arithmetic model cross-verified in Python against all upstream
  vectors before compile.
- C `_Generic`/static_assert type checks and TEST_GENMASK_FAILURES
  compile-failure negative cases are C-compiler-machinery tests with no
  Rust analogue (Rust const-eval failure is itself a compile error —
  same enforcement class); documented, not transcribed.
- GENMASK_INPUT_CHECK always evaluates to 0 at runtime upstream
  (BUILD_BUG_ON_ZERO compile-time machinery); runtime-value
  expectations transcribed identically.

## Scoping decisions
- shdi3_kunit descoped: CONFIG_SHDI3_KUNIT_TEST depends on
  ARM||XTENSA||MICROBLAZE||((RISCV||SPARC)&&!64BIT) — arch-inapplicable
  to the x86_64 validation target; the symbols are never linked in this
  config. Cannot boot-validate, violating batch closure discipline.
- is_signed_type_kunit descoped: tests C type-system signedness
  semantics (including kernel -funsigned-char environment coupling);
  a Rust transcription would be circular/tautological rather than
  validating migrated kernel behaviour.
- bitops_kunit descoped pending x86 atomic bitops (set_bit/clear_bit/
  test_and_*) inline-asm migration infrastructure — a dedicated
  infrastructure batch.

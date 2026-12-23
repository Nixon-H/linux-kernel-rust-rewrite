# Batch 0171 — prime_numbers_kunit migration evidence

## Scope

- `lib/math/tests/prime_numbers_kunit.c` (1 test case) →
  `lib/math/tests/prime_numbers_kunit_rust.rs`; Makefile wiring switched;
  CONFIG_PRIME_NUMBERS_KUNIT_TEST=y already set.

## Target under test

Validates the migrated `lib/math/prime_numbers_rust.rs` — the deepest
single-test validation in the math vein: cross-checks
slow_is_prime_number vs is_prime_number for every x in 2..65536
(65534 iterations) and chains next_prime_number across all 6542 primes
in range. slow_is_prime_number/with_primes are private-header test hooks
exported by the migrated implementation itself.

## Validation evidence

- Object compile: RC=0 zero warnings (kernel FFI c_ulong = usize fix).
- Full kernel build: RC=0.
- QEMU boot validation (`logs/boot-0171.log`):
  `ok 1 prime_numbers_test` + `ok 56 math_prime_numbers_rust`;
  zero `not ok` lines boot-wide; 667 pass lines.

## Adaptations (documented in artifact header)

- Private-header symbols declared extern locally (bindgen input does not
  include prime_numbers_private.h), exactly as upstream includes it.
- Informational suite_exit bitmap dump not transcribed — no assertions;
  check coverage identical.

## Closure

- Series patch `0171-prime-numbers-kunit-rust.patch` byte-exact verified
  both directions. Upstream-whitespace fidelity of the Makefile verified
  explicitly (single-tab line preserved).
- Manifest: patch_series 141, artifacts 195, deletions 192, control file
  `lib/math/tests/Makefile` bytes+sha256 refreshed.

## Addendum — anchor-collision closure lesson

First reconstruction audit FAILED: the series patch's Makefile hunk
carried context lines assuming sibling rust wirings (int_log/int_pow/
polynomial) whose own series patches are in the reconstruction tool's
documented eight-patch overlapping-anchor expected-failure set. At
0171 application time those wirings are absent (they arrive via the
tool's deterministic integration repairs), so the context mismatched
and the hunk rejected — even though the patch applied cleanly to the
final converged state in isolation.

Fix: regenerated the Makefile hunk zero-context (`git diff -U0`), so
application depends only on the prime_numbers line itself, which no
other patch touches. Verified: applies at the true anchor-drifted
application-time state, converges byte-exactly after repairs, reverse
application restores pristine bytes exactly. Closure lesson for all
future batches touching anchor-collision files (lib/math/tests/Makefile,
lib/Makefile ts_bm/ts_fsm region, bindings_helper.h): derive context
requirements from the reconstruction-time state, not the converged
state — or use zero-context hunks.

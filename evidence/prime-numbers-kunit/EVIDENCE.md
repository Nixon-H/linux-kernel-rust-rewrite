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

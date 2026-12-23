# Evidence: lib/math/prime_numbers.c pure-Rust migration (batch 0150)

Completes `lib/math/` entirely — 11/11 files migrated.

## Artifact identity (byte-exact, canonical == tested)
- Rust artifact `lib/math/prime_numbers_rust.rs`
  sha256 `4f263b85ad9c5b1e6066732c2536d31ee88ebba49f3292e1102fb268ea8f653b`, 15,633 bytes, 451 lines
- Migration helpers `rust/helpers/prime_numbers.c`
  sha256 `a7a1df1a9de0c41debd4ba91054733c2d6e7b26575aca9ab45a99426e39a5e88`, 3,362 bytes, 103 lines
- Upstream reference `lib/math/prime_numbers.c` (7.3.7), untouched by all prior series patches

## Pre-integration desk catches
- memset element-vs-byte semantics corrected; wrapping arithmetic at overflow-load-bearing sites
- Direct extern linkage of `rcu_read_lock`/`rcu_read_unlock` (static inlines upstream)
  corrected to verified `bindings::` precedent
- **IS_ENABLED-semantics cfg-gate bug**: upstream exports `with_primes`/`slow_is_prime_number`
  under `IS_ENABLED(CONFIG_PRIME_NUMBERS_KUNIT_TEST)` (true for both y and m); artifact
  initially gated only on `=y` — fixed all four gates to in-tree `any(y,m)` precedent
- Layout cross-check oracle: Rust-replicated struct vs real C struct offsetof assertion at init

## Build validation
- Per-object compile `lib/math/prime_numbers_rust.o`: RC=0, **zero errors, zero warnings**
- Full kernel build: RC=0, bzImage ready
- Compile-cycle fix: kernel assert macros do not accept format-string arguments (4 sites);
  `#[export]` stock RfL attribute corrected to migration `#[no_mangle]` mechanism (4 sites)

## Runtime validation (QEMU boot)
- Embedded suite `prime_numbers_rust`: **pass 5 / fail 0 / total 5**
  including `sieve_agrees_with_trial_division` (differential across expansion boundary)
- **Upstream `math-prime_numbers` KUnit test: pass** — sieve expansion verified correct
  through the full range (last=65521, sz=65536, complete prime chain exact)

## Export matrix (binary-verified)
- 4/4 exports present with correct gating: `is_prime_number`/`next_prime_number` unconditional;
  `with_primes`/`slow_is_prime_number` present exactly when IS_ENABLED(KUNIT_TEST) —
  all plain EXPORT_SYMBOL, zero GPL — exact upstream matrix

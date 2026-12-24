# Batch 0184 — overflow_kunit migration evidence

## Scope

lib/tests/overflow_kunit.c (1262 lines) → lib/tests/overflow_kunit_rust.rs
(1404 lines). Complete migration: all 22 upstream test cases, zero reduction.

## Validation chain

1. **Mechanical extraction with model verification (pre-kernel)**:
   - arithmetic tables: 154 rows, 12 type-combination families; constant
     evaluator handles C literal typing and type-conversion of negative
     literals in unsigned fields. Model (infinite-precision + type-fit)
     verified 0 mismatches / 770 op-checks.
   - shift rows: 113 rows, 4 families; check_shl_overflow transcribed with
     exact upstream decomposition (overflow.h:173-202 — roundtrip, sign,
     in-range shift); model verified 0 mismatches. The naive shift model
     was WRONG and corrected before kernel validation.
   - overflows_type: 163 rows, representability model verified 0 mismatches.
2. **In-kernel**: CONFIG_OVERFLOW_KUNIT_TEST=y, filtered boot
   `kunit.filter_glob=overflow*`: 22/22 pass. Full boot: zero not-ok
   boot-wide, zero WARN/BUG/Oops/panic, INITRAMFS_ALIVE.
   Boot log: evidence/batch-0184-core-validation-boot.log (18-case stage);
   final 22/22 in /tmp/b0184/boot5.log and bootfull.log (session-captured).

## Allocator family infra

Six new rust_helpers shims: kmalloc_node, kzalloc_node, kvmalloc_node,
kvzalloc, kvzalloc_node (slab.c), __vmalloc (vmalloc.c). devm families use
__root_device_register/unregister composition in place of
kunit_device_register (documented substitution: identical device lifetime
semantics for the test scope; explicit devm_kfree per allocation plus
device teardown at test end).

Exact allocation semantics: tiny(1) must succeed; wrapped(a*b mod 2^64 =
16384) must succeed; saturated(array_size → SIZE_MAX) must return NULL.
Validated for all 11 families.

## Defects caught pre-closure

1. **u64×u64 i128 range** (fourth C-total-vs-Rust-checked-arithmetic
   instance): true products need 128 bits; i128 positive range is 127.
   KUnit internal error -4 (panic in checked arithmetic). Rewrote
   check_mul_overflow_core with u128 magnitude decomposition; sign applied
   only at truncation/comparison time. Python model re-verified 0/308.
2. **KUnit registration is syntactic**: macro-generated #[test] functions
   do not register — first boot showed only 4/16 tests (shift tests only).
   Arithmetic suites expanded as plain functions. Audit rule banked.

## Compile-time-machinery transcription honesty notes

- same_type_test: type identity is statically satisfied in Rust by
  construction; runtime-validatable content (type_max/type_min values,
  side-effect freedom) transcribed and validated.
- castable_to_type: constexpr rows → representability validation; non-const
  rows are all type-mismatched upstream → same-type false, exact.
- DEFINE_FLEX_test: sizes derived from real repr(C) Rust struct layouts
  (mem::size_of), validating layout arithmetic relationships rather than
  circular constants.

## Closure

- compile zero-warning; series patch byte-exact both directions against
  reconstruction-verbatim reference (recon-0183), five files: tests
  Makefile wiring, C deletion, rust artifact, slab.c/vmalloc.c helpers.
- full build RC=0; manifest 208 artifacts / 205 deleted / 154 patches /
  71 control files.

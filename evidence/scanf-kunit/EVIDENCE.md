# Batch 0187 — scanf_kunit migration evidence

## Scope

lib/tests/scanf_kunit.c (815 lines upstream) — the complete upstream scanf
validation suite, validating the batch-0182 migrated vsscanf/simple_strtoxx
implementation through its real variadic ABI. First half of the printf/scanf
validation pair; printf follows as the next batch per the split documented in
evidence/printf-scanf/CONTINUATION.md.

## Artifact

- Canonical: kernel-rust/lib/tests/scanf_kunit.c.rs — 1001 lines
- Integrated: lib/tests/scanf_kunit_rust.rs
- Control: lib/tests/Makefile (scanf_kunit.o → scanf_kunit_rust.o)
- Deleted: lib/tests/scanf_kunit.c
- Patch: 0187-scanf-kunit-rust.patch

## Validation matrix

- Filtered boot kunit.filter_glob=scanf*: **10/10 cases pass** —
  numbers_simple, numbers_list, numbers_list_field_width_typemax,
  numbers_list_field_width_val_width, numbers_slice, numbers_prefix_overflow,
  test_simple_strtoull, test_simple_strtoll, test_simple_strtoul,
  test_simple_strtol — zero failures, zero skips
- Full boot regression: see boot-full-validation.log

## Transcription decisions (module header documentation exact)

1. VARIADIC HARNESS EXACT: _test is C-variadic; va_copy clone for the
   vsscanf pass, original cursor forwarded to typed checkers — batch-0182
   VaList precedent. next_arg = va_arg exact.
2. PARAMETERIZED CASES FLATTENED: upstream KUNIT_CASE_PARAM runs
   numbers_list/field-width cases 5x (one per delimiter). The Rust harness
   lacks parameterized registration; transcription iterates the same 5
   delimiters inside each case — identical validation content.
3. C INTEGER PROMOTION EXACT: narrow types promote to c_int at variadic
   call sites per upstream promotion semantics (VarargPromote trait).
4. Syntactic registration constraint (batch-0184 lesson): test functions
   expanded literally — macro-generated #[test] never registers.
5. simple_strtoxx negation order: -(T)numbers[i] cast-then-negate exact.

## Memory-transcription traps caught during this batch

1. numbers_prefix_overflow initial table written from memory was ENTIRELY
   wrong — upstream is a two-slot direct-string scan matrix; corrected by
   extraction before compile.
2. append_fmt position-advance line initially dropped in extraction;
   verified against upstream source before building on it.
3. strspn-class lesson reinforced: no transcription from memory, ever.

## Defects caught by the harness/compile gates

1. E0617 variadic promotion enforcement — exact C promotion implemented.
2. Borrow-checker multi-&mut on array elements — raw-pointer passing per C.
3. Macro-generated test functions invisible to kunit_tests (recurrence of
   the batch-0184 trap — caught by object symbol inspection, not the
   compiler: zero test symbols in the object despite clean compile).

# Batch 0184 design scaffold — overflow_kunit + canonical overflow layer
## Batch shape (distinct from prior batches — TWO artifacts)
1. Canonical Rust overflow layer (the validation TARGET): transcription of
   include/linux/overflow.h arithmetic machinery — check_add/sub/mul/shl
   overflow + wrapping_add/sub/mul + wrapping_assign family. Header-inline
   machinery remains available to C consumers (established bitops pattern);
   the Rust layer is the canonical form for migrated consumers.
2. lib/tests/overflow_kunit.c (1262 lines) migration — the inventory item,
   validating the layer against mechanically-extracted upstream tables.

## Core semantics decoded (upstream ground truth)
- check_add_overflow(a,b,&d) etc lower to __builtin_add_overflow:
  infinite-precision computation over the INPUT types' usual-arithmetic-
  conversion common type, then truncation-store to the RESULT type of *d;
  returns true iff the value is unrepresentable in the result type.
  Rust transcription per type-triple: compute in i128/u128 (covers all
  kernel type pairs exactly), range-check against result type, truncate.
  CRITICAL C-semantics note: the common-type conversion follows C rules —
  narrow types (u8/s8/u16/s16) promote to int (signed!) before the op —
  sign-flipping interactions documented in overflow.h comments.
- wrapping_add/sub/mul: modular arithmetic in the common type then
  truncation — Rust wrapping_* on the common type + as-cast truncation.
- check_shl_overflow(a,s,&d): subtle — negative shifts, shift >= width,
  and the narrow-type promotion issue (overflow.h lines ~192-202 upstream
  comment); transcription must follow the exact upstream decomposition,
  NOT a naive wide-shift implementation.
- Type traits overflows_type/same_type/castable_to_type are compile-time
  in C — Rust needs const-composed equivalents (documented semantic
  composition, not macro-fidelity).

## Test structure map
- 8 same-type arithmetic families (u8..s64) via DEFINE_TEST_FUNC: rows
  {a,b,sum,diff,prod,s_of,d_of,p_of}; each row checks both operand orders
  for add/mul plus wrapping_* self-op side-effect tests (get_index/
  bump_counter single-evaluation verification).
- 4 mixed-type families (u32u32->u8, u32u32->int, u8u8->int, intint->u8).
- Shift tests: sane/overflow/truncate/nonsense via TEST_ONE_SHIFT rows.
- Allocation tests: 11 allocator families requiring devm/kunit_device —
  LARGEST dependency surface; transcribe with extern-composition pattern
  or descope-with-documentation if infra cost dominates (decision point).
- Size helpers (struct_size/flex), overflows_type, same_type,
  castable_to_type, DEFINE_FLEX tests — compile-time machinery validation.
- Tables mechanically extractable: rows are uniform brace-init data.

## Machinery inventory status
KUnit harness: established pattern (kunit_tests macro + #[test] fns,
KUNIT_CASE_PARAM as inner loops). pr_info/kunit_info: proven. Allocator
family surface: needs extraction (kmalloc/kcalloc/kmalloc_array/vmalloc/
devm families). devm/kunit_device: NOT yet in migration inventory —
extraction required at execution time.

## Execution order for continuation
1. Canonical overflow layer transcription + compile validation.
2. Table extraction (mechanical, awk/python generator).
3. Arithmetic + shift test bodies; compile + boot validate incrementally.
4. Allocation families (dependency extraction first).
5. Compile-time machinery tests.
6. Closure per discipline.

## Extraction milestone (compile-validated continuation state)
- All 12 arithmetic tables extracted: 154 rows — 8 same-type families
  (u8:18 u16:17 u32:17 u64:17 s8:19 s16:17 s32:17 s64:21) + 4 mixed-type
  (u32u32->u8:3, u32u32->int:2, u8u8->int:3, intint->u8:3), all cells
  constant-folded including C type conversion of negative literals in
  unsigned fields (critical representation subtlety: the operand VALUE is
  the type-converted form — u32 field holding -2 is 4294967294).
- Canonical overflow layer transcribed (evidence/batch-0184-overflow-
  layer-draft.rs): i128 mathematical core, representability check,
  modular truncation store, per-type CTypeSpec descriptors.
- MODEL VERIFIED HOST-SIDE: 0 mismatches across 770 op-checks (all rows x
  add/sub/mul x both operand orders where commutative) — the semantic
  model is proven against upstream ground truth before kernel compilation.
- Key decode banked: __builtin_add_overflow computes the true mathematical
  result on the operands' numeric values (infinite precision), stores
  truncated-modularly, reports representability in the RESULT type. NOT
  common-type-then-wrap: mixed-sign cases prove it (intint->u8 1-2 stores
  255 with overflow=true).
- Remaining: shift-test tables extraction (TEST_ONE_SHIFT rows — different
  format), allocation-family surface, compile-time machinery tests,
  test-body transcription, KUnit wiring.

## Shift-model milestone
- All 113 TEST_ONE_SHIFT rows extracted across sane(36)/overflow(25)/
  truncate(27)/nonsense(25) with per-row input-literal type analysis
  (ULL/u/int suffix typing + width-based promotion).
- EXACT upstream shl decomposition decoded and host-verified 0/113:
  shift in u64 space, truncate on store; overflow = invalid count
  (negative or >= result width bits) OR negative stored result OR
  negative input OR truncated roundtrip mismatch. The naive mathematical
  model is WRONG (sign-bit results count as overflow; truncated shifts
  are detected via roundtrip not representability).
- Layer corrected: evidence/batch-0184-overflow-layer-draft.rs.

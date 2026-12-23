# Batch 0164 — lib/tests/test_sort.c + test_list_sort.c migration evidence

## Scope
- Two upstream KUnit suites migrated: `lib/tests/test_sort.c` (61 lines) and `lib/tests/test_list_sort.c` (123 lines); canonical artifacts under `kernel-rust/lib/tests/`.
- Both configs already `=y` (boot-running); first migrations in the `lib/tests/` directory — `lib/tests/Makefile` newly controlled.
- Targets under test (sort, list_sort) were already migrated; these suites validate them through exact upstream oracles.

## Validation
- Object compiles: both RC=0, zero errors, zero warnings on first compile after desk-check corrections (stable raw ctx/head pointers instead of repeated reborrows).
- Full kernel build: RC=0; no new batch-attributable warnings.
- QEMU/KUnit boot validation:
  - `ok 1 test_sort` — both upstream passes exact: 1000-element pseudo-random fill (wrapping arithmetic reproducing upstream-in-practice signed-wraparound sequences exactly) sorted nondecreasing; 999-element second pass with stale final element, exactly as upstream.
  - `ok 1 list_sort_test` — 642-element (512+128+2 bit-pattern length) sort with the full upstream invariant matrix verified inside the cmp callback and verification loop: serial range, phantom-element identity, poison values (0xDEADBEEF/0xA324354C), linkage consistency, nondecreasing order, stability of equivalent elements (serial ordering), exact final count.
  - Zero `not ok` lines whole boot; zero panic/BUG/WARN; 724 pass lines; no regressions.

## Transcription adaptations (documented in artifact headers)
- kunit allocation helpers transcribed as __kmalloc_noprof + explicit kfree cleanup.
- kunit test object in `priv` transcribed as a small context struct; cmp callback FFI identical.
- Compile-time-constant get_random_u32_below fast path replaced by exported __get_random_u32_below (same uniform range; test invariants range-dependent only).
- LIST_HEAD/list_add_tail static inlines transcribed as direct pointer operations.
- C signed wraparound reproduced with wrapping arithmetic.

## Patch
- `0164-sort-tests-rust.patch` byte-exact forward/reverse including deletion/restoration of both C files.

# Batch 0158: upstream test-harness family — test_memcat_p + test_ida + test_hexdump

## Scope and rationale

First migration of upstream test harnesses whose target subsystems are already
migrated. These are self-validating transcriptions: the test passing IS the
correctness evidence, and simultaneously revalidates the migrated target
implementation (memcat_p, idr/ida, hexdump) in Rust form. Validation-config
flips: CONFIG_TEST_MEMCAT_P and CONFIG_TEST_HEXDUMP m→y so the tests execute
at boot (CONFIG_TEST_IDA was already =y).

## Validation evidence

1. **Per-object compile**: all three RC=0, zero errors, zero warnings
   (`o-ida2.log`, `o-hex.log`, `o-memcat.log` — forced-rebuild verified, not
   incremental no-ops).
2. **Boot module-init execution** (upstream-exact path):
   - `test_memcat_p: test passed`
   - `test_ida: IDA: 147403 of 147403 tests passed` — count identical to the
     documented upstream C-suite count 147403/147403. Identical test volume is
     control-flow-exactness evidence: every IDA_BUG_ON invocation site and
     iteration count transcribed exactly.
   - `test_hexdump: all 1184 tests passed` — identical to upstream count
     1184/1184, including the randomized-sweep structure with endianness-
     dependent table selection (x86-64 LE path).
3. **KUnit embedding** (all three also run as KUnit suites): `ok 38
   test_hexdump_rust`, `ok 40 test_ida_rust`, `ok 41 test_memcat_p_rust`.
4. **Zero regressions**: neighboring suites unaffected (test_bitmap still
   391544/391544); zero panic/BUG/Oops; boot completes.
5. **Build**: full kernel RC=0. Objtool state unchanged (same 7 documented
   residual altinstr warnings, no new classes).

## Transcription notes

- Upstream module semantics preserved: test executes at module init with
  pass/fail return propagation, including test_ida's deliberately inverted
  init return `(tests_run != tests_passed) ? 0 : -EINVAL` — upstream's design
  makes a passing module-init unload itself; transcribed faithfully and
  documented rather than "corrected". KUnit embedding evaluates pass counters
  directly, so validation is unaffected by the inversion.
- Static-init deviations documented: test_ida's `DEFINE_IDA` static becomes a
  runtime zeroed `struct ida` with xa_flags=IDA_INIT_FLAGS — the same pattern
  the migrated idr.c's own validated embedded tests use; bit-pattern identical
  in this configuration.
- `static mut` counters became relaxed atomics — behaviorally identical in the
  single-threaded init/test context; required by Rust aliasing rules.
- test_ida's inline wrappers (ida_alloc/ida_alloc_min/ida_is_empty/ida_exists/
  ida_find_first) transcribed as Rust fn wrappers over the exported
  ida_alloc_range/ida_find_first_range — matching upstream header-inline
  structure exactly (ida_is_empty is xa_empty = xa_head NULL check).
- test_hexdump: hand-built expected-output construction transcribed with exact
  pointer arithmetic; C string tables became byte-string slices (strlen ==
  slice length); get_random_u32_inclusive/below transcribed as wrappers over
  __get_random_u32_below; rounddown/min_t computed directly.
- Deferred initialization used for test_ida's `id` variable, matching
  upstream's uninitialized declaration exactly.

## Canonical closure

- Patch `0158-test-harness-rust.patch` byte-exact verified both directions.
- Manifest updated; hashes in RESTORATION-HASHES.txt; three C files deleted.

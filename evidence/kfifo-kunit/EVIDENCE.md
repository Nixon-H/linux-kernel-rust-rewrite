# Batch 0168 — kfifo_kunit migration evidence

## Scope

- `lib/tests/kfifo_kunit.c` (upstream KUnit suite, 10 test cases) →
  `kernel-rust/lib/tests/kfifo_kunit.c.rs` integrated as
  `lib/tests/kfifo_kunit_rust.rs`; Makefile wiring switched to
  `kfifo_kunit_rust.o`; CONFIG_KFIFO_KUNIT_TEST=y already set.

## Target under test

The suite validates the already-migrated `lib/kfifo_rust.rs` core
(`__kfifo_in`/`__kfifo_out`/`__kfifo_alloc_node`/`__kfifo_free`) through
the type-generic macro layer, whose in-place-fifo logic is transcribed in
the artifact itself (open-coded masked indexing, exactly as upstream —
the macros do not call into the exported core for the put/get/peek fast
paths).

## Validation evidence

- Object compile: RC=0, zero warnings.
- Full kernel build: RC=0; zero UACCESS objtool warnings.
- QEMU boot validation (`logs/boot-0168b.log`): all 10 upstream test
  cases PASS — `kfifo_kunit_rust: pass:10 fail:0 skip:0 total:10`;
  662 total pass lines; zero `not ok` lines boot-wide.

## Transcription defect caught by validation (fixed pre-closure)

First boot run failed exactly the two tests mixing core and macro paths
(tests 5, 6). Root cause: Rust move semantics vs the fifo's
self-referential `data` pointer — upstream `DEFINE_KFIFO` initializes
`data = buf` at the variable's final address, but a Rust constructor
returning the struct by value leaves `data` pointing at dead stack memory
after the move. Macro-path tests (direct `buf` indexing, no `data` use)
passed; only the core round-trip through the stale pointer failed.
Fixed by constructing zeroed and running `init_kfifo_inplace` at each
test's final binding site; defect and adaptation documented in the
artifact header. Validation harness operated as designed: caught a real
transcription bug class with no production-code impact.

## Transcription adaptations (documented in artifact header)

- Type-generic macro layer monomorphized for u8/recordless; correct
  `__is_kfifo_ptr` branch transcribed per fifo kind.
- `smp_wmb` transcribed as a release fence (exact on x86 where the
  barrier is compiler-only).
- `__kfifo_alloc` static inline transcribed as `__kfifo_alloc_node(...,
  NUMA_NO_NODE)` per upstream expansion.
- KUNIT expectations as per-test failure counters; check coverage
  identical.

## Closure

- Series patch `0168-kfifo-kunit-rust.patch` byte-exact verified both
  directions (forward: Makefile/artifact byte-identical, C deleted;
  reverse: pristine C restored byte-exact).
- Manifest updated: patch_series +1 (138), artifacts 190, deletions 187,
  control file `lib/tests/Makefile` bytes+sha256 both refreshed.

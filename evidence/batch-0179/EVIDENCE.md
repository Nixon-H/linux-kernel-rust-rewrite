# Batch 0179 — lib/tests/kunit_iov_iter.c → kunit_iov_iter_rust.rs

## Scope

Upstream `lib/tests/kunit_iov_iter.c` (1250 lines) — the KUnit validation suite
for the migrated `lib/iov_iter.c` iterator machinery — transcribed to
`kernel-rust/lib/tests/kunit_iov_iter.c.rs` (1781 lines), integrated as
`lib/tests/kunit_iov_iter_rust.rs`. Highest-validation-value remaining test:
exercises the migrated iterator implementation end-to-end rather than compiler
intrinsics.

17 upstream cases, all passing:
- copy to/from: kvec, bvec, folioq, xarray (8 cases, bufsize 0x100000)
- extract pages: kvec, bvec, folioq, xarray (4 cases)
- iter-to-sg: kvec, bvec, folioq, xarray, ubuf (5 cases, bufsize 0x200000)

## Validation record

- Compile: zero errors, zero warnings (object-level, pinned LLVM toolchain)
- Full kernel build: RC=0
- Boot validation: targeted `kunit.filter_glob=kunit_iov_iter_rust` boot
  (harness: boot-filtered-harness.sh, inherited from batch-0178)
- **17/17 cases ok, suite-level `ok 1 kunit_iov_iter_rust`, zero `not ok`
  boot-wide** — see boot-validation.log

## Defects caught by the harness pre-closure (validation working as designed)

1. **Iterator-constructor shadowing (root-cause class)**: the transcription
   initially declared `rust_helper_iov_iter_ubuf` as an extern with a
   constructor signature `(iter, dir, buf, count)` — but the real exported
   symbol is the ubuf field *accessor* `(iter) -> *mut c_void`. The link
   succeeded (C linkage ignores signatures) and the call silently invoked the
   accessor with garbage arguments, leaving the iterator zero-initialized
   (count=0). Extraction then short-circuited to zero bytes. Caught because
   ubuf sg extraction produced nents=0, diagnosed by staged probes showing
   `count=0` at extraction entry. Fixed by transcribing the upstream
   `iov_iter_ubuf` header-inline constructor exactly (zero-init, ITER_UBUF,
   data_source=direction!=0, count, nr_segs=1) following the migration's own
   established pattern. **Lesson recorded: extern declarations against
   helper-layer symbols must be signature-checked against the helper source,
   not invented — wrong-signature externs link silently and corrupt at
   runtime.**
2. **Dropped for-update advances**: four `'outer` expected-image loops
   transcribed upstream `for (pr = ranges; pr->from >= 0; pr++)` as while
   loops but dropped the `pr++` update — infinite-loop class caught at
   compile time by Rust's unused-mut analysis (the loop variable was never
   reassigned). Zero-warning discipline directly exposed the defect.
3. **Link-level inline machinery**: `folio_test_large`/`folio_large_order`
   are upstream header inlines (not exported symbols) — transcribed as exact
   compositions (PG_head bit-6 test on memdesc flags; `_flags_1 & 0xff`
   through the folio union layout). `alloc_pages_bulk` is a macro composition
   over exported `alloc_pages_bulk_noprof(gfp, numa_mem_id()=0, NULL, nr,
   arr)` with CONFIG_NUMA unset.

## Documented adaptations (fidelity notes)

- `put_user` population of the ubuf test buffer transcribed as single-byte
  `copy_to_user` per the scaffold's documented adaptation (put_user is
  arch inline-asm machinery; single-byte copy_to_user is the exact
  fallthrough semantics for a 1-byte access).
- `folio_order` composition: runtime-unreachable for order-0 test pages but
  transcribed faithfully through the folio inner-union layout.
- `alloc_hooks` memory-profiling instrumentation bypassed via `_noprof`
  (profiling is allocation-tracking-only, behavior-neutral).
- KUNIT_ASSERT/EXPECT assert-abort semantics transcribed as failure-counting
  per established batch practice (upstream aborts mid-test; counting
  continues — downstream arithmetic uses wrapping ops where continuation
  could otherwise panic).

## Closure artifacts

- Series patch: `kernel-integration/linux-7.3.7/0179-kunit-iov-iter-rust.patch`
  (3 sections: Makefile wiring, 1250-line C deletion, 1781-line artifact addition)
- Byte-exact forward and reverse application verified against pre-state
- Repo artifact: `kernel-rust/lib/tests/kunit_iov_iter.c.rs`

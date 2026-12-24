# Batch 0176: lib/test_bitmap.c → test_bitmap_rust.rs

## Content
Complete transcription of the 1606-line upstream bitmap API validation
suite (kselftest-module harness) as a built-in Rust module + KUnit wrapper.
1747 lines of Rust (mechanical table extraction for all data tables).

## Validation evidence
- Compile: zero warnings.
- Full build: RC=0, bzImage #33.
- QEMU boot (qemu-boot-0176e.log): `ok 42 test_bitmap_rust`,
  `ok 1 upstream_bitmap_checks_pass`, zero correctness failures,
  zero `not ok` lines boot-wide.

## Harness-caught transcription bugs (validation working as designed)
1. **Kernel stack overflow** (first boot: double fault in expect_eq_pbl):
   page-sized scratch buffers cannot live on the 16KB kernel stack.
   Upstream uses static buffers for exactly this reason — transcribed
   to statics (PBL_BUFFER/PRINT_BUF/PRINTLIST_BMAP).
2. **bitmap_fill semantics**: upstream fills BITS_TO_LONGS whole words
   (bits behind nbits to the word boundary are filled too), not
   tail-masked partial words. Initial transcription masked the tail;
   fill_set section isolated the deviation (3 failures) and the fix
   validated to zero.

## Semantic adaptations (documented in artifact header)
- kselftest harness → failure-counting module init + KUnit wrapper
  (established interval_tree precedent); EAGAIN init return transcribed.
- expect_eq_pbl: vsprintf %*pbl formatting path is still-C machinery —
  transcribed via in-test list formatter implementing the documented
  bitmap list format; upstream expected strings are the exact spec.
  The migrated bitmap_print_*_to_buf machinery is validated directly
  in test_bitmap_print_buf (incl. >4KB partial-offset case).
- Inline dispatch: small_const_nbits paths are contractually
  behaviour-identical to the exports; uniform export dispatch. The
  `(nbits) > 0` term in small_const_nbits (verified in
  asm-generic/bitsperlong.h) makes zero-size ops hit export paths —
  exactly what test_zero_nbits validates.
- arr64 conversion on 64-bit: typecast copy_clear_tail transcriptions.
- const_eval: BUILD_BUG_ON compile-time-constant enforcement is
  untranslatable C-compiler machinery; runtime arithmetic transcribed.
- ktime timing instrumentation is informational-only upstream.

## Closure
- Patch: 0176-test-bitmap-rust.patch, byte-exact verified both directions.
- Manifest: artifact 200, deletions 197, series 146.
- Tables mechanically extracted: parselist 69/69 rows, parse 21/21,
  cut 16/16, all u64 tables bit-exact.

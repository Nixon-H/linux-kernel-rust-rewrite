# Batch 0176 design — lib/test_bitmap.c (1606 lines)

## Harness difference
kselftest-module hybrid (KSTM_MODULE_GLOBALS), NOT KUnit. Uses its own
test counting + pr_err reporting; runs at boot via module-init.
Transcription: failure-counting pattern per test function, boot-run
through module init. `__init`/`__initconst` annotations are C init-section
machinery — no Rust analogue needed (documented adaptation).

## Operation inventory (53 distinct ops)
Inline-layer transcriptions needed (no upstream symbols — transcribe
atop migrated `__bitmap_*` exports exactly as cpumask batch 0169 did):
bitmap_zero/fill/copy/empty/full/weight/set/clear/equal/subset/
copy_clear_tail/complement/and/or/xor/andnot/intersects/replace/
shift_left/shift_right/weight_and/weight_andnot/or_equal/
find_next_bit family/find_nth_bit — small_const_nbits compile-time
dispatch transcribed per-callsite (NR_CPUS-independent here: sizes are
explicit per-call).

Exported-symbol consumers (in bindings, migrated bitmap.c.rs):
bitmap_cut, bitmap_replace*, bitmap_scatter, bitmap_gather,
bitmap_find_free_region, bitmap_release_region, bitmap_parselist,
bitmap_parse, bitmap_print_bitmask_to_buf, bitmap_print_list_to_buf,
bitmap_from_arr32, bitmap_to_arr32, bitmap_copy_arr64, arr64 family.
(*replace is inline-composite upstream.)

## Structure (test functions in order)
test_zero_clear, test_find_nth_bit, test_fill_set, test_copy,
test_bitmap_region, test_replace, test_bitmap_sg, test_parselist,
test_parse_user(!), test_printbuf, test_arr32, test_arr64,
test_clump8, test_bitmap_read_write, plus memcmp/const-eval checks.

## Special surfaces
- exp1/exp2 tables use BITMAP_FROM_U64 — 32/64-bit-agnostic macro;
  x86_64: single unsigned long per entry.
- test_parse_user uses copy_from_user path — uaccess! May need
  descoping or memdup_user-style adaptation review.
- test_printbuf exercises %*pbl/%*pb printk formats through sprint —
  deep but migrated-vsprintf-adjacent; check migration state of the
  format handlers before committing (bitmap_print_*_to_buf are the
  direct exported API and ARE migrated).
- sg tests use bitmap_scatter/gather with the Fibonacci mask tables.
- KSTM harness macros: transcribe counting as established pattern.

## Validation value
This is THE definitive validation of the migrated bitmap subsystem —
the machinery cpumask/list/bitops infrastructure depends on
kernel-wide. Highest-priority large batch.

## Confirmed migration completeness (audit finding)
- lib/bitmap.c -> bitmap.c.rs (1044 lines): core ops complete incl.
  remap/cut/arr32/arr64/find_next_zero_area_off/alloc family. NOT a gap:
  scatter/gather/region ops are header-inline upstream (linux/bitmap.h
  lines 599-631), not missing migration.
- lib/bitmap-str.c -> bitmap-str.c.rs (1277 lines): parselist/parse/
  parse_user/print_bitmask_to_buf/print_list_to_buf all exported.
  Upstream split bitmap string ops into bitmap-str.c in 7.x — the
  migration tracked the split correctly.
- FALSE-GAP lesson: verify upstream inline-vs-export split before
  flagging missing functionality; bindgen absence of header-inline
  functions is expected, not a migration gap.

## expect_eq_pbl coupling (load-bearing transcription decision)
Most tests validate by formatting through the %*pbl printk path and
string-comparing — every test thereby cross-validates
bitmap_print_bitmask_to_buf. Options: (a) transcribe via the exported
bitmap_print_bitmask_to_buf directly (same machinery, no vsprintf
dependency) — RECOMMENDED since vsprintf itself is still C;
(b) full printk path. Document choice in artifact header.

## __set_bit/__clear_bit dependency
test bodies use the non-atomic single-bit ops pervasively. Precedent:
check how cpumask_kunit batch 0169 transcribed bitmap bit manipulation;
if unresolved, transcribe __set_bit/__clear_bit as simple masking
word ops per upstream non-atomic semantics (no bus locking — plain
RMW on the containing word).

## Work-in-progress state (handoff)
- Foundation inline-layer draft at `/tmp/b0176/PART1.rs` (195 lines):
  bit ops, region ops, find ops dispatching uniformly to migrated
  exports (equivalence contract documented), last-word-mask helper.
  NOT yet compile-verified. Next steps: transcribe test bodies in file
  order (test_zero_clear ... weight/for_each loops), the expect_eq_pbl
  formatting helper via bitmap_print_bitmask_to_buf, then compile/
  iterate/close per standard batch discipline.
- Bindings confirmed: _find_first_bit/_find_next_bit/__find_nth_bit
  (c_ulong args), __bitmap_weight (c_uint), __bitmap_set/clear
  (start c_uint, len c_int), __bitmap_equal bool.

## Final semantic details captured (implementation-ready)
- `__bitmap_replace(dst, old, new, mask, nbits)` — parameter order
  OLD then NEW (verified upstream bitmap.c line 284). The test's
  positional call pattern must map exactly: exp2[0]=old-side (~mask),
  exp2[1]=new-side (mask). Verify the bitmap_replace inline macro
  argument passthrough before finalizing that section.
- bitmap_allocate_region: -EBUSY(-16) if region not free, else set+0.
  find_free_region scans pos += BIT(order), returns -ENOMEM(-12).
  release_region = bitmap_clear(pos, BIT(order)).
- scatter/gather: zero dst, iterate for_each_set_bit over mask,
  assign/test bit mapping — exact loops in /tmp/b0176/PART2.rs.
- `alloc` crate is NOT available in test artifacts (kernel crate Vec
  needs explicit allocator params) — string formatting must use fixed
  stack buffers with manual u32-to-decimal conversion. Do NOT use
  alloc::format!/String.
- print coupling decision FINAL: expect_eq_pbl transcribed via in-test
  list-formatter (range compression, single bits bare) — upstream's
  own expected strings in the test tables are the format spec
  ("0-22","9-1023","64-78,98-1023",...). bitmap_print_list_to_buf
  machinery validated separately in test_bitmap_printlist section
  through the migrated export (off=0,count=8192, trailing-newline
  semantics per bitmap-str.c print_to_buf must be matched exactly —
  read bitmap_print_to_buf implementation before transcribing that
  section).
- Foundation drafts: /tmp/b0176/PART1.rs (inline dispatch layer),
  /tmp/b0176/PART2.rs (helpers + scatter/gather/region machinery).
  Not yet compile-verified; PART2 has known alloc-crate issue in
  format_list to fix per above.

## Remaining-section implementation notes (final, complete)
- parselist table (~60 vectors incl "all"/"N" syntax): mechanical
  extraction into Rust table of (errno, &CStr, expected ptr idx,
  nbits, flags); exp1 entries are single u64 per element on x86_64
  (step=1). errno: EINVAL=22, ERANGE=34, EOVERFLOW=75.
- parse table (~20 vectors): hex-parse machinery, NO_LEN uses
  UINT_MAX length. parse_test/parse_test2 tables small.
- print_buf: bitmap_print_bitmask/list_to_buf OUTPUT INCLUDES
  trailing newline; return n == strlen(expected)+1 (incl newline).
  Test expected strings are exact spec incl >4KB large_list — extract
  mechanically as byte arrays. Non-zero-offset partial case validated.
- printlist section: kmalloc PAGE_SIZE bitmap filled -1, format is
  "0-32767" — adapt per print decision (bitmap_print_list_to_buf
  off=0 count=PAGE_SIZE).
- arr32/arr64: round-trip loops over nbits 1..960 with tail-clear
  validation — transcribe exactly; arr64 has extra tail-mask check.
- mem_optimisations: exhaustive start×nbits cross-validation of
  bitmap_set/clear inline vs __bitmap_set/clear exports over 1024
  bits (~16K combos) — strong validation, transcribe fully.
- clump8: for_each_set_clump8 iteration — transcribe clump machinery
  from find.h (8-bit windows with alignment); clump_exp table given.
- for_each_set/clear_bit(range)(_from) iterators: transcribe loops
  with find_next_bit/find_next_zero_bit/find_bitrange semantics.
- const_eval section: BUILD_BUG_ON compile-time-constant enforcement
  is C-compiler machinery — untranslatable class (same as bits.h);
  transcribe the runtime arithmetic equivalently, document.
- cut table: 14 rows mechanical; in/out partial-overlap arrangement
  load-bearing (in = &b[1], out = &b[0]).
- read/write: bitmap_write/bitmap_read are bitmap.h inline machinery
  (merge across word boundaries) — transcribe exact semantics from
  bitmap.h lines ~640-750. NULL-bitmap zero-length calls must not
  crash — transcribe the early-return guards exactly.
- read_perf: timing-only, informational — may transcribe as functional
  correctness loop without timing assertion (documented).
- weight_from: region weight inline — semantics at bitmap.h:502-509.
- Harness: single init fn running all sections in upstream order with
  total/failed counting printed pr_info style; KUnit harness optional
  — module-init execution at boot is the validation path (this is a
  kselftest module — precedent: test_div64 "real test module
  identity").

## Build-hygiene incident during validation (documented for closure)
- Two concurrent full builds in one output directory corrupted
  incremental state (rust/core.o missing at archive time). Root causes
  compounded: (1) a build fired without env.sh sourcing hit the known
  c_variadic/1.95.0 trap, (2) relative `O=build` with `-C tree` resolved
  into a stray tree/build directory scattering 7104 files across two
  output trees. Recovery: deleted stray tree/build, olddefconfig with
  absolute paths, single canonical build. RULE (reinforced): all build
  invocations must source env.sh AND use absolute -C/-O paths; never
  fire overlapping full builds; pgrep self-matching on the make command
  string can misreport liveness — check pgrep -af "make -C" instead.

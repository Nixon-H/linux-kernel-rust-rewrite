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

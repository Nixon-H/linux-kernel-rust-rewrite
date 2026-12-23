# Batch 0159: lib/interval_tree_test.c — upstream interval-tree validation harness

## Scope

`lib/interval_tree_test.c` (upstream test module, ~370 lines) migrated to
`lib/interval_tree_test_rust.rs`, with validation-config enablement
`CONFIG_INTERVAL_TREE_TEST=y` so the harness runs at boot. The batch required
new infrastructure: `rust/helpers/timex.c` (`get_cycles` shim) and
`rust/helpers/mapleit.c` (`mt_set_in_rcu` shim).

This migration is unusually high-leverage: the harness cross-validates the
**already-migrated** Rust interval-tree implementation (`lib/interval_tree_rust.rs`)
two independent ways — bitmap-exact intersection equality (brute-force array
walk vs tree iteration) and maple-tree-referenced span iteration equality —
across 1000 randomized rounds x 100 searches each at boot.

## Validation evidence

1. **Per-object compile**: RC=0, zero errors, zero batch warnings
   (`obj-0159fix.log`; only the pre-existing prime_numbers helper-class
   warnings, documented in earlier batches).
2. **Full build**: RC=0, bzImage produced. Objtool warning state identical to
   the 0158 baseline (same `.altinstr_replacement` residual lines, no new
   classes) — verified by direct log comparison.
3. **Boot validation** (`qemu-0159fix.log`):
   - All four upstream test stages executed: insert/remove, search
     (255365 cycles class output with nonzero result counts), iteration,
     span iteration — twice each (module init path and KUnit embedding).
   - `ok 1 upstream_interval_tree_checks_pass`, `ok 90 interval_tree_test_rust`.
   - Zero correctness-check failures: no failure line emitted (the
     transcription surfaces any failure as an explicit count; absence of the
     line is absence of failures).
   - Zero `not ok`/panic/BUG anywhere in the boot; 786 passing test lines;
     no regressions in any prior suite.
4. **Patch byte-exact**: forward and reverse application verified byte-exact
   against validated tree state for all six touched files.

## Transcription defects caught by the validation harness

The first boot of this batch reported 78643 correctness-check failures —
the harness working exactly as designed. Root-caused to two transcription
defects in the test module itself (not in the tree implementation):

1. **Inverted do-while continuation in `mas_cur_span`**: upstream merges
   contiguous same-type maple ranges with
   `do {...} while (status != ma_overflow && is_hole == state->is_hole)`.
   The initial transcription inverted the break polarity on the `is_hole`
   comparison, fragmenting every span merge. Fixed to the exact upstream
   predicate.
2. **`mt_set_in_rcu` mistranscribed as a bare flag-or**: the upstream static
   inline carries lock acquisition/assertion machinery (`mtree_lock` or
   `WARN_ON(!mt_lock_is_held)` depending on lock mode), not a simple
   `ma_flags |= MT_FLAGS_USE_RCU`. Replaced with the `mapleit.c` shim
   invoking the genuine inline.

Both defects were in test-harness transcription code authored this batch;
neither implicated the already-validated interval-tree implementation. After
repair the harness passes with zero failures, which independently
**re-validates the migrated interval tree implementation** (insert, remove,
iter_first, iter_next, span_iter_first, span_iter_next) under
maple-tree-reference cross-checking — the strongest validation the interval
tree has received.

## Documented transcription adaptations (behavior-preserving)

- File-scope statics become explicit `TestCtx` parameters threaded through
  the identical call structure (upstream uses them strictly as
  single-threaded init-time storage).
- `WARN_ON_ONCE` correctness assertions upstream report through the warning
  machinery, compiled out under CONFIG_BUG=n in this config — the C original
  cannot detect failures here at all. The transcription counts assertion
  failures per checksite class (bitmap/span/store/final), surfaces them via
  the KUnit embedding, and logs a breakdown line. Strictly stronger.
- Module parameters transcribed through the kernel crate's `module!` params
  block with identical names/types/defaults/descriptions; upstream's
  unconditional `-EAGAIN` init return preserved ("Fail will directly unload
  the module").
- `prandom_seed_state` transcribed exactly (verified against upstream
  `__seed` semantics); `mas_set` transcribed as the exact composition of the
  upstream inline chain (mas_reset + __mas_set_range) after a desk-check
  correction; `MA_STATE`/`DEFINE_MTREE` as zeroed structs with
  macro-specified fields including `store_type = wr_invalid`.
- Division-by-zero guards added where upstream is undefined (`% b` when
  b == 0, `% last` when last == 0) — probability-zero cases upstream leaves
  undefined; guards produce the only value satisfying upstream's ordering
  constraint and do not perturb the RNG stream in the defined case... note:
  the guard path skips one prandom draw when b == 0, an accepted divergence
  in a case upstream cannot execute at all.

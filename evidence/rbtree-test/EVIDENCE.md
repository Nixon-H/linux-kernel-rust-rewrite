# Batch 0160: lib/rbtree_test.c — upstream red-black tree validation harness

## Scope

`lib/rbtree_test.c` (upstream test module, ~470 lines) migrated to
`lib/rbtree_test_rust.rs`, with validation-config flip `CONFIG_RBTREE_TEST=m->y`
so the harness runs at boot. The transcription includes the hardest machinery
class in the test family: the augmented-rbtree callback system
(`RB_DECLARE_CALLBACKS_MAX`-generated propagate/copy/rotate) and the
`__rb_erase_augmented` three-case successor-removal inline — header machinery
that every C consumer compiles into its own object, transcribed into the Rust
consumer exactly where a C consumer's copy would live.

High leverage: the harness validates the **already-migrated** Rust rbtree
implementation (`rb_insert_color`, `rb_erase`, `__rb_insert_augmented`,
`__rb_erase_color`, `rb_next`, postorder walkers) against ordering,
red-black coloring, black-path consistency, count, depth, postorder, and
augmented-subtree-max invariants across 100 randomized rounds x 100 nodes
x insert+erase phases.

## Validation evidence

1. **Per-object compile**: RC=0, zero errors, zero batch warnings.
2. **Full build**: RC=0, bzImage produced; objtool state identical to the
   0158/0159 baseline (same 7 residual `.altinstr_replacement` lines, no new
   classes).
3. **Boot validation** (`qemu-0160.log`) — passed on first boot:
   - All upstream perf stages executed with plausible cycle counts,
     including the expected cached/non-cached first-node relationship
     (66 vs 128 cycles — O(1) vs tree walk).
   - Zero correctness-check failures: no failure line emitted (any invariant
     violation would surface as an explicit counted breakdown).
   - `ok 1 upstream_rbtree_checks_pass`, `ok 90 rbtree_test_rust` — both
     execution paths (module-init and KUnit embedding) ran the full sequence.
   - Zero `not ok`/panic/BUG/WARNING anywhere in boot; 788 passing test
     lines; no regressions in any prior suite.
4. **Patch byte-exact**: forward and reverse application verified byte-exact
   for all touched files including the deleted C source restoration.

## Transcription notes

- Header-inline machinery transcribed in-file, matching C consumer semantics:
  `rb_link_node`, `rb_first`/`rb_last` walks, cached insert/erase wrapper
  compositions, `__rb_change_child` (WRITE_ONCE as relaxed atomic stores,
  matching the migrated rbtree's LKMM treatment), `__rb_erase_augmented`'s
  full three-case logic with exact parent/rebalance/control-flow ordering,
  and the generated callback triple.
- `struct rb_augment_callbacks` assembled as a Rust static with
  `extern "C"` callback fns — the same propagate/copy/rotate triple upstream
  assembles statically.
- `WARN_ON_ONCE` invariants (which cannot fire under CONFIG_BUG=n — the C
  original is validation-blind in this config) transcribed as per-class
  failure counters (order/color/blacks/count/depth/augment) surfaced through
  KUnit and an init-path breakdown line. Strictly stronger validation.
- Perf-measurement loops use `core::hint::black_box` on fetched nodes so the
  measured operations cannot be elided or register-cached — preserving
  measurement faithfulness (perf-only concern; correctness unaffected).
- Upstream's unconditional `-EAGAIN` init return preserved; module params
  (nnodes/perf_loops/check_loops/seed) transcribed with identical
  names/types/defaults.
- Deferred-initialization idiom used for the shared perf `node` variable,
  matching upstream's uninitialized declaration exactly.

## Audit-cycle note

The continuous reconstruction audit run during this batch caught a real
closure-procedure defect in batch 0159: control-file hashes for
lib/Makefile and rust/helpers/helpers.c had not been updated in the
manifest. Series integrity itself was confirmed intact (reconstruction
output byte-matched corrected hashes). The repair was committed separately;
this batch's closure updates control-file hashes as a required step.

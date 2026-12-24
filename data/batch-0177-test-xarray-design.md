# Batch 0177 design: lib/test_xarray.c migration analysis

## Target
lib/test_xarray.c — 2278 lines validating the migrated xarray core
(lib/xarray.c → xarray.c.rs + xarray_api.rs + xarray_encoding.rs +
xarray_xas.rs). XArray is core kernel infrastructure (page cache
indexing); validation value is the highest of the remaining lib tests.

## Harness structure
- XA_BUG_ON macro: count-based validation (tests_run/tests_passed
  globals), printk+dump_stack on failure — transcribe to the
  established failure-counting pattern (dump_stack is diagnostic-only).
- xa_dump empty stub when !XA_DEBUG — check config state.
- Module test (not KUnit) — use interval_tree/test_bitmap precedent:
  module init + KUnit wrapper.
- CONFIG_TEST_XARRAY check needed in validation config.

## Binding surface audit (as of batch-0176 tree)
BOUND (migrated exports): xa_store, xa_load, xa_erase, xa_find,
xa_find_after, xa_get_mark, xa_set_mark, xa_clear_mark, xa_store_range,
xa_destroy, xas_find, xas_store, xas_pause.
MISSING (header-inline layer — transcribe in test per bitmap precedent):
xa_insert (xa_cmpxchg wrapper), xa_alloc/xa_calloc, xa_cmpxchg,
xa_init (struct init), xa_mk_value/xa_to_value/xa_is_value (pure
encoding arithmetic — see xarray_encoding.rs), xa_reserve/xa_release,
xa_get_order, xas_next, xas_state compositions.
ACTION ITEM: verify which are genuinely inline vs missing exports
before authoring — the false-gap lesson from batch 0176 applies.

## Machinery inventory needed
- xa_mk_index/xa_store_index/xa_insert_index test helpers (in-file).
- XA_LIMIT/xa_limit_32b compositions.
- Multi-order entry semantics (CONFIG_XARRAY_MULTI gate — check).
- xas iteration protocol (xas_set/xas_find/xas_next/xas_pause loop
  idioms) — the xas struct layout must match bindings exactly.
- GFP_KERNEL allocation flags — kmalloc machinery already established.
- tests_run/tests_passed counting.

## Scale estimate
Comparable to batch 0176 (1747 lines artifact). Multi-session batch:
transcribe in file order with mechanical extraction of any tables.
Watch for: xa_lock/spinlock coupling in some tests (check locking
dependency depth), workqueue/cond_resched usage in stress sections.

## Pre-checks before authoring
1. CONFIG_TEST_XARRAY in validation config.
2. XA_DEBUG state — affects xa_dump and XA_BUG_ON expansion.
3. CONFIG_XARRAY_MULTI state — gates multi-order sections.
4. xarray struct layout in bindings vs xarray_xas.rs migration.

## Pre-check results (completed)
- CONFIG_TEST_XARRAY=m in validation config — must flip to =y for boot
  validation (documented adaptation precedent: prior test batches =y).
- XARRAY_MULTI: promptless bool, NOT set in validation config (no
  in-tree consumer selects it). 23 references in the test — multi-order
  sections are a large fraction of validation value (check_multi_store,
  check_multi_find, advanced store tests, splits). ACTION: verify how
  the xarray migration handles multi-order (config-gated compile-time
  vs unconditional runtime) — if the migration transcribed multi-order
  unconditionally (Rust has no CONFIG pruning of transcribed logic),
  then the test can exercise it regardless; if gated, apply the
  min_heap-style select adaptation. DECIDE BEFORE AUTHORING.
- XA_DEBUG unset — xa_dump is the empty stub path; XA_BUG_ON uses the
  tests_run/tests_passed counting expansion.
- Encoding helpers already migrated in xarray_encoding.rs (xa_mk_value/
  xa_to_value/xa_is_value) — reuse or re-transcribe consistently.
- 75 check functions total; locking minimal (xa_lock at 2 sites).

## XARRAY_MULTI decision analysis (resolution path)
- Migration gates multi-order behind `#[cfg(CONFIG_XARRAY_MULTI)]` —
  faithful compile-time matching of upstream. With the symbol unset,
  those paths are not compiled and cannot be validated.
- Upstream XARRAY_MULTI is selected by TRANSPARENT_HUGEPAGE (off in
  validation config). It is production-proven upstream configuration
  (every THP-enabled distro kernel runs it).
- DECISION: test Kconfig entry `select XARRAY_MULTI` + flip
  TEST_XARRAY to =y, documented adaptation. Rationale: validation
  coverage of the multi-order machinery is the majority of the test's
  value (multi_store/multi_find/advanced/split sections); the config
  change enables upstream-proven behavior rather than any semantic
  deviation. Alternative (non-multi-only transcription) was rejected
  as losing most validation value; TRANSPARENT_HUGEPAGE enablement
  rejected as too invasive to mm behavior.
- RISK NOTE: xarray is core mm/page-cache infrastructure — enabling
  MULTI changes its behavior kernel-wide. Boot validation must verify
  zero regressions across all existing suites, not just the new test.

## Machinery extraction state (banked)
- data/batch-0177-inline-reference.c: 314+ lines of exact upstream inline
  definitions — encoding predicates, xas_reload/retry/reset/next_entry,
  xa_insert/xa_alloc/xa_cmpxchg compositions, lock/iteration macros,
  xa_state layout notes. THE reference for transcription.
- Migration reference implementations exist in xarray_xas.rs (xas_retry/
  xas_reload/xas_next_entry semantics) — desk-check transcription against
  those AND the upstream reference.
- Test artifact links through kernel::bindings like test_bitmap — only
  BOUND symbols available; all header-inline machinery transcribed in-test.
- BOUND: xa_store/load/erase/find/find_after/get_mark/set_mark/clear_mark/
  store_range/destroy/xas_find/xas_store/xas_pause/xas_set_mark/xas_next.
  TRANSCRIBE-IN-TEST: xas_reload/retry/reset/next_entry/set/lock/unlock/
  error/set_err/create, xa_err/empty/cmpxchg/insert/alloc/reserve/release/
  get_order compositions, xas_next_marked.
- XA_STATE_ORDER init: index aligned down, shift = order - (order %
  XA_CHUNK_SHIFT), sibs = (1 << (order % XA_CHUNK_SHIFT)) - 1.

## Foundation draft state (data/batch-0177-foundation-draft.rs, 439 lines)
BANKED AND SIGNATURE-VERIFIED against bindings:
- encoding layer complete (mk/is internal,err,zero,retry,sibling,node,
  value; xa_mk_index; constants XA_CHUNK_SHIFT=6, XAS_BOUNDS/RESTART,
  XA_ZERO/RETRY_ENTRY).
- xa_state init exact __XA_STATE/XA_STATE_ORDER semantics.
- locking/RCU via helper-glue (xaspin_lock/unlock, rcu_read_lock/unlock —
  all verified in bindings_helpers_generated.rs).
- xa_head/xa_entry via xa_head_check/xa_slot_check helpers (same as
  migration internal implementation).
- xas machinery: reset/error/set_err/retry/reload/set/not_node/
  next_entry — xas_next_entry is the exact upstream fast-path walk
  (an initial simplified do-while draft was WRONG; corrected to the
  precise node-walk with xas_find fallbacks — desk-check lesson).
- compositions: xa_init_flags/xa_init/xa_empty/xa_insert/xa_cmpxchg/
  xa_alloc/xa_reserve/xa_release/xa_limit_32b/31b — thin lock-wrapped
  underscore calls, all underscore cores verified BOUND.
- test helpers: xa_store_index, xa_store_order (XA_STATE_ORDER +
  xas_nomem do/while loop).
- c_char cast trap applied preemptively to __spin_lock_init name arg.

REMAINING for authoring (next session):
- XA_FLAGS_ALLOC value computation (XA_FLAGS_TRACK_FREE|XA_FLAGS_MARK(0);
  __GFP_BITS_SHIFT=___GFP_LAST_BIT — compute exact value or check how
  migration represents it).
- static xarray definitions: test uses DEFINE_XARRAY(array) at line 2229
  plus DEFINE_XARRAY_ALLOC(xa0)/ALLOC1(xa1) at 1100-1101 — statics with
  spinlock init; check static-spinlock-init precedent or init at runtime
  in module init (upstream uses static initializer — adaptation needed
  since Rust can't statically initialize spinlocks the same way; the
  migration likely has a solved pattern — check xarray_api.rs tests).
- 75 check functions transcription in file order: check_xa_err,
  check_xas_retry, check_xa_load, check_xa_mark_1/2/3, check_xa_shrink,
  check_insert, check_cmpxchg(+order), check_reserve, check_xas_erase,
  check_multi_store_1/2/3(+advanced family), check_xa_alloc_1/2/3,
  check_store_iter, check_multi_find_1/2/3, check_find_*,
  check_split/align, test_update_node, plus xarray_tests entry.
- xas_for_each / xas_for_each_marked macro idioms — expand manually.
- xas_find_marked/xas_next_marked transcription (marked iteration).
- harness: tests_run/tests_passed counting + KUnit wrapper.

## Transcription progress update (598 lines draft)
DONE: xa_init_flags discovered BOUND in helpers — the hand-transcribed
xa_init_flags in the draft can delegate to bindings::xa_init_flags instead
(desk-check item at assembly time; migration tests use the binding).
Transcribed in file order: xa_insert_index/xa_alloc_index/xa_erase_index
helpers, check_xa_err, check_xas_retry (including manual xas_for_each
expansion). Static array definitions (ARRAY/XA0/XA1) via static mut +
runtime xa_init_flags — flags: alloc()=TRACK_FREE|(1<<___GFP_LAST_BIT)<<0,
alloc1()=TRACK_FREE|ZERO_BUSY; ___GFP_LAST_BIT read from bindings (=24
here), never hardcoded (migration rule).
XA_BUG_ON harness: atomic tests_run/tests_failed counters.
TRAP LOG: inverted-condition class struck once already (xa_erase_index
NULL check) — every XA_BUG_ON transcription must be double-checked for
polarity; upstream macro fires on TRUE condition being the BUG.
NEXT: check_xa_load (1024x1024 double loop), check_xa_mark_1/2/3,
check_xa_shrink — continuing in file order from upstream line ~175.
Compile-smoke not yet run; foundation signatures verified against
bindings by hand. c_ulong::MAX usage: verify Rust type inference
accepts c_ulong::MAX as usize-domain constant — may need cast.

## COMPILE-VALIDATION MILESTONE (foundation compile-clean, zero warnings)
Smoke-compile of foundation + first sections against real bindings PASSED
with zero batch warnings after fixes. Corrections applied during smoke:
1. xas_next is INLINE not exported — design doc binding list was wrong
   (xas_next was listed BOUND; actual: missing). Transcribed as xas_next1
   fast-path over BOUND __xas_next. NOTE: upstream xas_next takes ONE
   argument (xas only, no max) — iteration expansions must use xas_next1.
2. unnecessary-unsafe warnings in ptr helpers fixed.
3. c_uint import removed.
Smoke wiring fully reverted — tree Makefile matches series state again;
scratch object removed. Kconfig select-XARRAY_MULTI edit RETAINED as the
intended batch-0177 adaptation. Foundation compile-validated sections:
encoding, state init, locking, node accessors, xas machinery (incl.
xas_find_chunk/xas_next_marked), compositions, helpers, harness counters,
check_xa_err/check_xas_retry/check_xa_load/check_xa_mark_1.
NEXT SECTIONS: check_xa_mark_2 (upstream line ~254), check_xa_mark_3,
check_xa_shrink — file order continuation.

## TRANSCRIPTION COMPLETE — full artifact compile-clean (3141 lines)
All 28 upstream check sections + helpers + entry sequence transcribed in
file order. Zero errors, zero warnings after removing two genuinely-unused
encoding helpers (xa_limit_31b, xa_is_node — upstream test never exercises
them). Harness: module+KUnit pattern per test_bitmap precedent — module
init runs full sequence then EAGAIN-unloads; KUnit wrapper re-runs and
asserts zero failures. NOTE: upstream suite runs twice per boot in this
pattern; multi_store_advanced is upstream-documented as ~117M tests —
watch boot time in validation.
Desk-check corrections applied during transcription: xa_alloc_cyclic
positive-clamp, XA_PRESENT=8 in xa_for_each (not 0), inverted xa_erase_index
polarity, xas_next single-arg inline, xas_next_entry exact fast-path walk.
Boot-validation watch items: xas_find_chunk marks union access, container_of
shadow-node arithmetic, RETRY/RESTART/BOUNDS protocol states, order-20
multi-index spans (1M entries each).

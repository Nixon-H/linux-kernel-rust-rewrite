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

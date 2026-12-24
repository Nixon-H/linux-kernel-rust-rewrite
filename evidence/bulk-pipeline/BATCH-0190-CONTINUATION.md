# Batch 0190 continuation surface — folio-compat.c (scoped, not started)

## Strategic context

The bulk-pipeline era began with batch 0189 (timecounter, closed audit-clean).
Batch selection now comes from `data/validation-eligible-inventory.json` —
the object-linked validation surface (861 linked C objects, 734 unmigrated,
215 small candidates). Multi-file batching economics: closure ceremony
(build/boot/verify/audit) amortizes across files; group files of SIMILAR risk
so one hard file cannot block easy wins.

## Batch 0190 scope decision: mm/folio-compat.c (88 lines)

Thin delegation wrappers over the folio API — heavily exercised kernel-wide
during boot (mm paths are boot-critical), so boot regression has REAL teeth
unlike timecounter. All 12 wrapper functions transcribed below-ready:
unlock_page, end_page_writeback, wait_on_page_writeback (GPL),
mark_page_accessed, set_page_writeback, set_page_dirty, set_page_dirty_lock,
clear_page_dirty_for_io, redirty_page_for_writepage, add_to_page_cache_lru,
pagecache_get_page (noinline, IS_ERR branching). Export matrix exact:
EXPORT_SYMBOL ×9, EXPORT_SYMBOL_GPL ×1 (wait_on_page_writeback), plus
pagecache_get_page.

## Surface analysis already completed (do not redo)

- All 9 delegation-target externs present in vmlinux as T symbols
- bindgen-present: folio_unlock, folio_end_writeback, folio_mark_accessed,
  filemap_add_folio, __filemap_get_folio (check remaining five individually)
- bindgen-absent (header inlines needing exact composition):
  * `page_folio(p)` — NOT a plain cast: resolves through `_compound_head`.
    Config-verified: CONFIG_HUGETLB_PAGE_OPTIMIZE_VMEMMAP unset →
    compound_info_has_mask() false → simple path: READ_ONCE(compound_info);
    if (info & 1) return info - 1; else return page. EXTRACTED EXACTLY —
    see page-flags.h lines 224-240.
  * `folio_file_page(folio, index)` = folio_page(folio, index & (folio_nr_pages(folio)-1))
    — folio_page/folio_nr_pages inline chains NOT yet extracted; extract raw
    from include/linux/pagemap.h before transcription.

## Open investigation items (the real remaining work)

1. **`compound_info` field absent from bindgen's flat struct page view** —
   it lives inside the page union. Find the exact bindgen union access path
   (inspect bindings_generated.rs struct page fully) before writing the
   READ_ONCE composition. The struct page layout access is THE critical
   binding question of this batch.
2. folio_nr_pages encoding: large-folio order extraction machinery —
   extract exact inline chain.
3. `pgoff_t`/`fgf_t`/`gfp_t` types — bindgen type aliases exist; verify widths.
4. `IS_ERR` composition — established precedent exists in migrated code
   (errptr machinery in printf batch).
5. Validation design: no upstream dedicated test. Boot regression has teeth
   here (mm paths). Consider whether supplementary KUnit is warranted given
   the wrappers are thin delegations — the delegation targets are C and
   boot-validated, so the validation question is narrower than timecounter's:
   did each wrapper delegate correctly? A cheap exact validation: supplementary
   test comparing wrapper behavior against direct folio calls for boot-critical
   subset. Alternatively document boot-consumer coverage as the gate.

## mmzone.c deferred separately

mm/mmzone.c looked small but couples deeply: NODE_DATA/next_online_node
node-state machinery, zonelist inline chains, lruvec_init's
spin_lock/zswap/lru_gen composition. NOT the same risk class as
folio-compat — batch separately after investigation.

## Process reminders (hard-won, apply to every transcription)

- NEVER trust comment-filtered extraction for transcription — the frac
  writeback in timecounter was the fourth recurrence of a dropped critical
  line. Read raw files.
- kunit_tests needs `use kernel::prelude::kunit_tests` import.
- export_c_symbol_gpl! for EXPORT_SYMBOL_GPL, takes bare ident.
- both #[no_mangle]/export visibility AND the ksymtab macro are required.

## Inline-chain extraction completed this session (folio_file_page only needed for pagecache_get_page)

- `folio_page(folio, n)` = `&(folio)->page + n` — pure pointer arithmetic (page-flags.h:313)
- `folio_nr_pages` = folio_test_large ? folio_large_nr_pages : 1
- `folio_test_large` = folio_test_head = test_bit(PG_head, const_folio_flags(folio, FOLIO_PF_ANY))
- `folio_large_nr_pages` — CONFIG VARIANT: `#ifdef NR_PAGES_IN_LARGE_FOLIO` reads folio->_nr_pages
  else `1L << folio_large_order(folio)` — resolve which variant the validation config compiles
  BEFORE transcription; folio_large_order itself needs extraction if the else variant applies
- struct folio is a FOUR-union bindgen hierarchy; page sits in __bindgen_anon_1.page
- struct page union access RESOLVED: compound_info at
  `page.__bindgen_anon_1.__bindgen_anon_3.compound_info` (c_ulong)
- memdesc flags: folio flag access goes through nested union type memdesc_flags_t
  (the `folio->flags.f` pattern in mmzone's cpupid code) — test_bit composition
  against this layout is the remaining binding design question

## Session-end assessment

Batch 0190 transcription NOT started — clean handoff. The mm inline-chain
depth confirms mm files are a distinct migration class: multi-level union
hierarchies, config-variant resolution, memdesc flag machinery. Recommend
fresh-session careful extraction with the model-verification discipline;
do not rush this surface.

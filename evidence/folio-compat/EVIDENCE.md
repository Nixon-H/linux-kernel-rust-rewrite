# Batch 0191 — mm/folio-compat.c migration evidence

First mm-subsystem migration batch — the legacy page-API compatibility
wrappers delegating to the folio machinery. 11 upstream functions, export
matrix exact (9 plain + pagecache_get_page plain + wait_on_page_writeback GPL).

## Why this batch is mm-class (the documented migration-class distinction)

The wrappers are thin delegations, but the conversion entries are NOT plain
casts — they resolve upstream header-inline chains through multi-level
bindgen union hierarchies:

- `page_folio` resolves the compound-head encoding: READ_ONCE(compound_info)
  at `page.__bindgen_anon_1.__bindgen_anon_3.compound_info`; config-verified
  simple path (CONFIG_HUGETLB_PAGE_OPTIMIZE_VMEMMAP unset →
  compound_info_has_mask() false → bit0 tail encoding, info-1 head pointer)
- `folio_file_page` chain: folio_page (pointer arithmetic) ← folio_nr_pages ←
  folio_test_large (= test_bit(PG_head=6) on embedded page memdesc flags) ←
  folio_large_order (`_flags_1 & 0xff` at
  `folio.__bindgen_anon_2.__bindgen_anon_1._flags_1`); config-verified
  order-shift variant (CONFIG_MEMCG/CONFIG_SLAB_OBJ_EXT both unset →
  NR_PAGES_IN_LARGE_FOLIO undefined)
- `folio_start_writeback` is a macro over `__folio_start_writeback(f, false)`
- `__filemap_get_folio` is a header inline over `__filemap_get_folio_mpol`
  with NULL mempolicy — link error caught this (undefined symbol), fixed
  through the exact composition

## Validation design

No upstream dedicated test exists. Unlike timecounter, these wrappers ARE
boot-critical: unlock_page/end_page_writeback/mark_page_accessed/
add_to_page_cache_lru fire constantly through mm/page-cache/writeback paths
during boot — the full-boot regression IS a strong differential validation:
any head-resolution or delegation error corrupts mm state catastrophically
and immediately.

**Documented validation gap**: folio_file_page's large-folio arithmetic
(nr_pages > 1) is exercised only if large folios are created during the
tiny-config boot. Small-folio paths (nr_pages=1, index&0=0) are fully
covered. The gap is inherent to the validation config, not the
implementation — recorded honestly per the verification standard.

## Validation matrix

(pending boot)
| Gate | Result |
|---|---|
| Compile | zero errors zero warnings — after the improper_ctypes precedent allow and the mpol-inline composition fix |
| Full boot regression | **1224 pass / 0 fail, boot complete, zero adverse lines** — pure-Rust wrappers carried all boot mm/page-cache/writeback traffic |
| Patch verify | byte-exact both directions |

Batch-closure defects caught by the harness/toolchain: (1) `__filemap_get_folio`
undefined at link — it is a header inline over the mpol variant, composition
fixed exactly; (2) empty-file compile-gate pass during disk exhaustion led to
the compile-gate hardening now in the driver.

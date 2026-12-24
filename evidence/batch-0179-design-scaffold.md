# Batch 0179 design scaffold — kunit_iov_iter

## Selection rationale (recorded at analysis time)

overflow_kunit was first considered and then REJECTED on honest reassessment:
its validation target is compile-time macro machinery over compiler builtins
(`__builtin_add_overflow` etc.). There is no migrated runtime artifact under
test — a Rust transcription would validate LLVM's checked arithmetic against
itself, i.e. circular validation with zero migration-validation value. The
allocation-size helpers it also covers (size_add/array_size/struct_size) are
header-inline compositions, again not migrated artifacts. Documented here so
the rejection rationale is not re-litigated.

kunit_iov_iter is the highest-value remaining test-harness candidate:
lib/iov_iter.c IS migrated (tree has lib/iov_iter_rust.rs, repo artifact
kernel-rust/lib/iov_iter.c.rs), and the test exercises the migrated
implementation end-to-end through real copy/extract/sg-convert paths.

## Target facts

- Upstream: lib/tests/kunit_iov_iter.c — 1250 lines, GPL, David Howells.
- Kernel-backed iterator types only (no user pages).
- Config: CONFIG_KUNIT_IOV_ITER — check current state; Makefile line
  exists in lib/tests/Makefile upstream as
  `obj-$(CONFIG_KUNIT_IOV_ITER) += kunit_iov_iter.o` (verify exact name).

## Structure inventory (24 test functions)

Buffer setup:
- iov_kunit_create_buffer — vmalloc'd buffer + struct page array, uses
  kzalloc_objs(struct page *, npages) — check binding/migration status of
  kzalloc_objs (newer helper, may need composition).
- pattern(x) — deterministic byte pattern: (u8)x + (u8)(x>>8) + (u8)(x>>16).

Per-type copy tests (kvec, bvec, folioq, xarray):
- iov_kunit_copy_to_X / copy_from_X for X in {kvec,bvec,folioq,xarray}
- iov_kunit_load_X helpers; xarray variant uses the migrated xarray core
  (folio extraction into xa stores — deep coupling).

Extract-pages tests:
- iov_kunit_extract_pages_{kvec,bvec,folioq,xarray}
- iov_iter_extract_pages / iov_iter_extract_will_pin — check whether these
  are exported or header-inline compositions in the migration.

Scatterlist conversion:
- iov_kunit_iter_to_sg_{kvec,bvec,folioq,xarray,ubuf}
- scatterlist machinery surface — sg_init_table/sg_mark_end depth TBD.

## Binding surface to resolve (start-of-batch checklist)

- iov_iter_kvec / iov_iter_bvec / iov_iter_xarray / iov_iter_folio_queue /
  iov_iter_ubuf — initializers, mostly header-inline compositions upstream;
  check what the migration exports vs what must be transcribed.
- copy_to_iter / copy_from_iter — migrated exports expected.
- iov_iter_advance / iov_iter_count — inline compositions.
- vmalloc/vfree — binding presence (vmalloc was NOT needed by earlier
  batches; verify).
- folio_queue machinery — struct folio_queue layout, folioq_init/
  folioq_append etc. — migration status TBD (may be unmigrated header-only
  machinery requiring transcription).
- struct page array + kmap/local machinery for pattern verification.
- kzalloc_objs — helper status.

## Structural notes

- Test functions are marked __init — unusual for KUnit; preserves exact
  upstream semantics. In Rust transcription the __init attribute has no
  direct analogue; established precedent: plain functions (document).
- kvec_test_ranges table is small and hand-transcribable; most logic is
  loop-driven pattern verification rather than dense tables — LESS
  mechanical extraction than bitmap/string_helpers, MORE subsystem surface.
- Estimated scope class: comparable to test_bitmap in hours; infrastructure
  risk concentrated in folio_queue + vmalloc + scatterlist surfaces.

## Validation method

Use the TARGETED filtered boot (evidence/batch-0178/boot-filtered-harness.sh)
with kunit.filter_glob=iov_iter* — full-boot windows no longer reach
late-link-order suites (documented coverage concern in IMPLEMENTATION_LOG
batch-0178 entry). Program-level follow-up candidate: periodic long-window
full-boot regression run.

## Binding inventory — RESOLVED (execution-ready)

All struct layouts present in bindgen: iov_iter, kvec, bio_vec, folio_queue,
page, scatterlist — exact transcription possible.

Bound directly (kernel::bindings):
- iov_iter_kvec/bvec/xarray/ubuf/folio_queue (migration exports initializers)
- iov_iter_advance, iov_iter_count, iov_iter_nr_segs
- iov_iter_extract_pages, iov_iter_extract_will_pin
- _copy_to_iter, _copy_from_iter (migrated cores)
- release_pages, kvfree, kunit_add_action_or_reset, memset, kvmalloc,
  kmap_local_page, sg_init_one, sg_init_table

Missing-from-bindings but upstream-exported — extern-declare (established
prcdedent: random32 prandom_warmup):
- alloc_pages_bulk, vmap, vunmap, folio_put

Header-inline/macro upstream — transcribe exactly:
- copy_to_iter / copy_from_iter = check_copy_size wrapper over _copy_*_iter
  cores. check_copy_size itself is an inline over copy_size validation —
  extract from include/linux/thread_info.h/string.h chain before transcribing.
- kzalloc_objs(type, n) = kmalloc_array composition (kcalloc variant — check
  upstream definition, it's kmalloc_array with GFP_ZERO).
- page_address — macro/inline per mm config.

Resource-management infrastructure (NOT validation target, harness-only):
buffer creation uses alloc_pages_bulk + vmap(VM_MAP|VM_MAP_PUT_PAGES,
PAGE_KERNEL) + deliberate physical-noncontiguity swap + kunit_add_action_
or_reset cleanup. Transcribe faithfully with extern declarations.

## Execution order recommendation

1. Extract check_copy_size inline chain + kzalloc_objs definition.
2. Foundation: pattern(), create_buffer, extern declarations, compile-check.
3. kvec pair (copy_to/copy_from) — simplest iterator type, compile+boot-filter
   smoke.
4. bvec pair, then folioq pair (folio_queue machinery), then xarray pair
   (deepest coupling), then extract_pages family, then sg conversion family.
5. Config flip + full boot validation + closure per established procedure.

Zero structural unknowns remain; remaining risk is concentrated in exact
iov_iter struct field semantics (iter.count/nr_segs assertions) and the
xarray-backed iterator's folio extraction.

## Struct access details (partially resolved — finish with compiler feedback)

iov_iter bindgen layout (7.3.7 memdesc-era shape):
- iter.count access path: nested through __bindgen_anon_1/__bindgen_anon_2
  unions — resolve exact path at first compile. iter_type/nofault/
  data_source/iov_offset are direct fields.
- iov_iter_kvec signature confirmed: (i, direction: c_uint, kvec: *const,
  nr_segs: c_ulong, count: usize).
- kvec fields: iov_base (*mut c_void), iov_len (usize) — direct.
- READ/WRITE direction constants: upstream uio.h — READ=0 WRITE=1 (verify
  against uapi; they're enum values in iter types).

Foundation draft banked at evidence/batch-0179-foundation-draft.rs (99
lines: externs, constants, size_mul/kzalloc_objs/copy_to_iter/copy_from_iter
compositions, pattern(), KVEC_TEST_RANGES — byte-exact hand transcription).
NOT yet compile-checked; expect minor type adjustments (gfp_t/c_void paths).

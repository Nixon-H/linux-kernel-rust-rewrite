# Evidence: lib/scatterlist.c pure-Rust migration (batch 0146)

## Artifact identity (byte-exact, canonical == tested)
- Rust artifact `kernel-rust/lib/scatterlist.c.rs` (integrated as `lib/scatterlist_rust.rs`)
  sha256 `c1721fdd28251262c61cc1b614b79c4c4dd7e7d63e5c28148b7686e16dc6c2cd`, 88,036 bytes, 2464 lines
- Migration helpers `rust/helpers/scatterlist.c`
  sha256 `94a052de23f39fa65d202b7e61a9991f385e558a39b288ef9eb6cfdd27c2f7cb`, 11,073 bytes
  (includes the four upstream helper functions `sg_dma_address`/`sg_dma_len`/`sg_next`/
  `dma_unmap_sgtable` required by the pre-existing kernel crate abstraction
  `rust/kernel/scatterlist.rs`, restored after the migration draft initially
  overwrote them — root cause of the first bindings failure, fixed by merge)
- Upstream reference `lib/scatterlist.c` (7.3.7)
  sha256 `ed2e9030b2cc3728f93ec3870c1133f70e57fa3d66e0ab5d9823467e97d88cd2`, 37,866 bytes, 1439 lines

## Build validation
- Full kernel build #17 (`bzImage ready`): **zero errors, zero warnings**
- Artifact compiles as `lib/scatterlist_rust.o`; archive `lib/built-in.a` contains
  `scatterlist_rust.o` exactly once; no `scatterlist.o` member (a stale object file
  in the build directory is not an archive member and is not linked — verified).

## Runtime validation (QEMU, kunit.enable=1)
- Boot reached INITRAMFS_TESTS_COMPLETE.
- Embedded suite `scatterlist_rust`: **pass 8 / fail 0 / skip 0 / total 8** (`ok 13 scatterlist_rust`)
  1. init_table_chain_encoding — chain/last bit markers, sg_next walk order/termination
  2. set_page_fields_exact — length/offset/page_link exactness
  3. alloc_table_small_walk — kmalloc-path table nents/orig_nents, walk count, free
  4. alloc_table_chained_walk — 132-entry chained table (crosses chunk boundaries),
     sg_next transparently follows chain entries, exactly orig_nents entries, free
  5. copy_zero_roundtrip — copy_from/copy_to byte-identical roundtrip through real pages; zero verification
  6. copy_with_skip_offset — skip placement exact, pre/post regions untouched
  7. miter_walk_total_length — miter iteration exposes exactly the sum of entry lengths
  8. nents_for_len_boundaries — boundary semantics incl. -EINVAL on oversized len
- Aggregate KUnit scan: **253 suite lines, 1669 pass, 0 fail, 28 skip, 1697 total**
- No real BUG/WARNING/Oops/panic (the two "oops" grep hits are the substring of
  test names containing "noops"; the two panic hits are the `panic=-1` command line).

## Export matrix (binary-verified in Module.symvers)
- 32/32 exports present with exact upstream types:
  31 plain EXPORT_SYMBOL + `extract_iter_to_sg` EXPORT_SYMBOL_GPL; zero wrongly-GPL.
- Source-level matrix matches upstream exactly (no missing, no extra).

## Independent review
- Three final post-correction chunk reviews (revA/revB/revC, iceman-contributor-free):
  all **NO FINDINGS** with evidence-backed verification notes. See audit-adjudication.md
  for chunk-audit findings disposition.

## Validation scope notes
- `CONFIG_ARCH_NO_SG_CHAIN` is not set in the validation kernel; the cfg-gated
  append path compiles but the no-chain configuration is not runtime-exercised.
- iov_iter extraction paths are compile/link/export validated; no in-tree consumer
  exercises them in the validation config's KUnit scope beyond the embedded tests
  (which cover chain/alloc/copy/miter invariants directly).

## Rolling reconstruction proof — PASS
- `reconstruct_baseline.py` against the committed 117-patch series: **status PASS**
  (`reconstruction-0146-summary.json`): 164/164 artifact rows verified, 161/161
  deleted C sources, 68/68 control files, zero errors; observed patch-application
  failures exactly match the 8 documented historical evidence-bearing anomalies
  (0107/0109/0110/0111/0114/0123/0124/0132) — patch 0146 applies cleanly.
- Patch-generation defect caught by this proof and fixed before acceptance
  (commit 8f9bdd4): the first generated patch represented the migration helper
  file as a new-file addition, but upstream 7.3.7 already ships
  `rust/helpers/scatterlist.c` (602 bytes, kernel-crate helpers) and already
  includes it from `helpers.c`. Corrected patch carries a modification diff
  (pristine sha256 0a6edb79... → migration sha256 94a052de...) and no
  helpers.c hunk; corrected patch sha256
  `ce33575976009b35f4eb90f5cb91e7d45290e0de87b1926850674d248819f85e`, 142,008 bytes.

# Batch 0214 continuation surface — SYS-EXPORT-GPL refinement sweep

## Objective
Per-site correction of export license strings across the corpus: upstream
EXPORT_SYMBOL_GPL must emit export_c_symbol_gpl!, EXPORT_SYMBOL must emit
export_c_symbol!, EXPORT_SYMBOL_NS/EXPORT_SYMBOL_NS_GPL map to the _ns
variants (check macro coverage in rust/kernel/export.rs — ns exists,
ns-gpl may need adding). Origin: batch-0212 systematic find
(REMAINING_ISSUES SYS-EXPORT-GPL).

## Scope facts (grep-scoped)
- 572 export emission sites across the artifact corpus
- ~98 files use plain export_c_symbol!, ~64 already use the GPL variant
  (partial correctness — per-site truth unknown until analyzed)
- Sample ground truth: irq_work.c upstream 3×GPL/0×plain (artifact: plain —
  DIVERGENT, the original find); klist.c upstream 13×GPL/0×plain;
  task_work/mmzone upstream export-free.

## Bulk execution design (scriptable — do not hand-edit 572 sites)
1. For each upstream C source in the manifest: parse `EXPORT_SYMBOL_GPL(name)`,
   `EXPORT_SYMBOL(name)`, NS variants → expected license per symbol.
2. For each artifact .rs: parse kernel::export_c_symbol!/…_gpl!/…_ns!
   emissions → actual license per symbol.
3. Diff the maps. Expected mismatch classes: (a) plain where GPL required
   — the known class; (b) missing exports; (c) spurious exports.
4. Auto-patch mechanically: sed-level replacement per site
   (export_c_symbol!(X) → export_c_symbol_gpl!(X)) — safe because the
   macros are line-local and the symbol identity anchors correctness.
5. Compile-affected-objects → build → boot → closure → audit per the
   batch-0213 refinement discipline (delta patch, manifest hash refresh —
   use the dedup-aware method: manifest --artifacts then dedupe keeping
   refreshed hashes, or in-place hash edit; the append-then-dedupe path
   is proven).
6. Object verification sample: .export_symbol hex dumps for 2-3 corrected
   files vs pristine objects (the batch-0212 async technique).

## Prerequisites / notes
- recon-0213 regenerated and in place as patchgen reference.
- VERIFY upstream export analysis edge cases: some symbols export from
  headers or asm; exports in already-migrated files only are in scope.
- The disk-exhaustion lesson: clean recon/boot scratch proactively —
  keep only the current recon-NNNN tree + summaries; everything
  regenerable from series-in-git.
- Harness note banked in batch-0213 log: manifest --artifacts appends
  duplicates for refinement batches — dedupe step required.

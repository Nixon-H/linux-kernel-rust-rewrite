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

## Batch 0214 execution — adjudication matrix (complete)

Bulk analysis: 856 upstream export sites across 151 migrated files parsed
(regex on EXPORT_SYMBOL/GPL/NS literals), artifact emissions compared.
Raw output: 798 match, 3 plain-should-be-gpl, 55 missing, 19 spurious.

### TRUE divergences corrected
1. irq_work.c.rs ×3 (irq_work_queue/run/sync): plain → GPL. The original
   batch-0212 find; object-verified GPL strings now present.
2. blake2s.c.rs ×3 spurious removed (blake2s_init/init_key/blake2s —
   upstream header-inline only, no such exported symbols).
3. gcd.c.rs ×1 spurious removed (efficient_ffs_key — upstream exports
   only gcd).
4. regset.c.rs ×2 missing added (regset_get/regset_get_alloc — plain,
   upstream EXPORT_SYMBOL).
5. iov_iter.c.rs: iov_iter_restore license corrected — FOR_MODULES is
   __EXPORT_SYMBOL(sym, "GPL", "module:"mods) — custom global_asm
   emission with GPL license + module-scoped namespace; object-verified
   record layout (GPL\0 + module:vmw_vsock_virtio_transport_common +
   aligned quad relocation).

### FALSE POSITIVES adjudicated (no change — already exact)
- kstrtox 'f' and from_user family: macro-generated exports
  (kstrto_from_user instantiations expand EXPORT_SYMBOL(f)) — regex
  artifact; artifact emissions correct.
- string.c memset/memcpy/memmove family: arch-provided on x86;
  lib/string.c versions compile out under __HAVE_ARCH_* — correct.
- resend irq_inject_interrupt: CONFIG_GENERIC_IRQ_INJECTION absent —
  compiles out upstream.
- extable dereference_function_descriptor: CONFIG_HAVE_FUNCTION_DESCRIPTORS
  unset on x86 — compiles out upstream.
- vsprintf vbin_printf/bstr_printf: CONFIG_BINARY_PRINTF unset — both
  functions AND their exports compile out upstream; artifact's
  cross-config-completeness transcriptions correctly export nothing.
- random32 prandom_warmup / mldsa mldsa_use_hint: EXPORT_SYMBOL_IF_KUNIT
  = EXPORT_SYMBOL_NS(sym, "EXPORTED_FOR_KUNIT_TESTING") with KUNIT=y —
  artifacts already emit exactly this. Correct.

### STRUCTURAL findings documented (REMAINING_ISSUES)
- SYS-OBJPOOL-INLINE: objpool pop/push are upstream header-inlines but
  migration transcribed as real cross-object symbols; test_objpool.ko
  module resolution requires the (upstream-spurious) exports — removal
  fails modpost (verified). Exact fix: per-consumer inline composition
  transcription. Exports restored with documentation.
- xarray xas_* "missing" exports: same header-inline transcription
  class — upstream exports real functions; migration transcribed
  per-consumer compositions; the real symbols don't exist to export.
  Documented as one structural class: HEADER-INLINE TRANSCRIPTION
  STRATEGY.
- int_sqrt64: upstream int_sqrt.c has a real exported int_sqrt64
  implementation; artifact implements only int_sqrt — missing
  FUNCTIONALITY (not just export). Queued as follow-up.

## int_sqrt64 adjudication CORRECTED (batch 0215)

The sweep's "missing functionality" verdict was wrong: int_sqrt64 is
upstream-gated `#if BITS_PER_LONG < 64` and compiles out entirely on
x86_64 — a config-compile-out false positive of the regex scanner, not
missing functionality. Exact cross-config transcription added to
int_sqrt.c.rs under cfg(target_pointer_width = "32"), mirroring the
upstream gate precisely; x86_64 object-level validation confirms zero
emission change.

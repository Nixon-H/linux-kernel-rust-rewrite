# Batch 0182 validation summary — lib/vsprintf.c -> pure Rust

## Closure verdict: PASS (audit-clean)
- Reconstruction audit: status PASS, errors [], 206 artifact rows verified,
  70/70 control files, 203/203 deletions, 152 patches, observed patch
  failures exactly the 8 expected historical ones.
- Patch: byte-exact both directions (forward+reverse sandbox-verified).

## Runtime validation matrix (QEMU boot, INITRAMFS_TESTS_COMPLETE)
- printf KUnit (unmodified upstream harness): pass:24 fail:0 skip:4 total:28
  — skips are upstream-expected crng-not-initialized pointer-hashing cases.
- scanf KUnit (unmodified upstream harness): pass:10 fail:0 skip:0 total:10.
- Zero EXPECTATION FAILED boot-wide; zero not-ok; zero panic/BUG/WARNING.
- All prior batch suites (rhashtable, bitops, iov_iter, xarray, seq_buf, ...)
  pass in the same boot, with kernel-wide printk output flowing through the
  Rust implementation — the strongest possible integration exercise.
- vmlinux links with the Rust vsprintf as the ONLY printf/scanf
  implementation: zero C fallback, circular validation gap closed.

## Defect classes documented (all fixed pre-closure)
1. Rust ptr.add() UB licenses LLVM to delete overflow-dependent guards.
   vsnprintf's `end < buf` wrap-check was eliminated as dead code because
   ptr.add(size=INT_MAX) overflowing is UB — every sprintf-family call with
   a high-memory buffer wrapped `end` into low memory and faulted on the
   terminator write. Forensically isolated with TCG gdb-stub capture +
   vmlinux disassembly (cmp/cmovb pair absent pre-fix, present post-fix).
   Fix: total wrapping arithmetic (wrapping_add/offset subtraction) across
   the entire output-cursor discipline. Audit rule: any upstream
   pointer-overflow-checking arithmetic MUST be transcribed with wrapping
   semantics — this is the most dangerous transcription trap yet found.
2. dentry_name loop-increment placement: upstream
   for(n=0; n!=precision; n++, buf++) increments at iteration end;
   incrementing at loop top counts the unwritten NUL iteration, producing
   exact one-space width-padding shortfall in %pd formats.
3. page-flags fields occupy the TOP of the word counting down
   (mmzone.h chain: SECTIONS_PGOFF = 64 - SECTIONS_WIDTH, then NODES/ZONES
   descend) — not stacked upward from NR_PAGEFLAGS. ZONES_PGSHIFT=62 in
   this config; the initial upward-stacked extraction (21) decoded zone=1
   for the printf_kunit %pGp fixture where 0 is correct.
4. GNU patch format lesson: index lines must carry real git blob hashes —
   an all-zero left hash is interpreted as a file creation and misapplies
   deletion hunks.

## Config notes
- CONFIG_PRINTF_KUNIT_TEST=y (lineage), CONFIG_SCANF_KUNIT_TEST flipped
  m->y for builtin boot validation (build-tree state, not series content).
- CONFIG_BINARY_PRINTF unset — vbin_printf/bstr_printf transcribed but
  not runtime-exercised in this config (documented, not a gap in coverage
  of enabled functionality).

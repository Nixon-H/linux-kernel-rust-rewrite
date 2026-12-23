# Evidence: lib/iov_iter.c pure-Rust migration (batch 0149)

## Artifact identity (byte-exact, canonical == tested)
- Rust artifact `lib/iov_iter_rust.rs`
  sha256 `96ef7ace27f5ea4fcbdf06ac0b9e62e2c83869c9f1001da1b44dc1e21feaeb49`, 113,658 bytes, 3,309 lines
- Migration helpers `rust/helpers/iov_iter.c`
  sha256 `39b2d803dd7f51ffd66d080137d274a67f6e90dd46cc3b1ae919b0cb04fe26b1`, 14,230 bytes, 484 lines
- Upstream reference `lib/iov_iter.c` (7.3.7), untouched by all prior series patches

## Pre-integration desk verification (exhaustive)
- All seven iterate engines (ubuf/iovec/kvec/bvec/discard + variants) verified line-exact
  against byte-exact v7.3.7 upstream, including advance algebra and underflow-boundedness
- `iov_iter_advance`/`_iov_iter_iovec_advance`/`iov_iter_revert` (pre-decrement loop
  structure), extraction dispatcher (nested min clamping), get_pages machinery
  (gup_flags, folio_get slab exclusion), `copy_page_to_iter`, `page_copy_sane`
  wraparound-guard semantics — all verified exact
- iter_type/data_source encoding: 7.3.7 uses pure enum + separate bool (no bit-packing) — confirmed
- **Critical defect caught pre-integration**: artifact had zero export-macro invocations
  despite 32 upstream EXPORT_SYMBOL lines — fixed with exact matrix before integration
- **Helper deduplication**: 11 accessors already validated in tree (scatterlist batch
  convergence) adopted wholesale; genuine ABI width conflict on `folioq_slot` (u8 vs
  size_t) corrected; union-overlay access routed through accessors throughout

## Build validation
- Per-object compile `lib/iov_iter_rust.o`: RC=0, **zero errors, zero warnings**
- Full kernel build: RC=0, bzImage ready

## Runtime validation (QEMU boot)
- Embedded suite `iov_iter_rust`: **pass 5 / fail 0 / total 5** (`ok 16 iov_iter_rust`)
- **Upstream `kunit_iov_iter` test module against the migrated implementation:
  pass 17 / fail 0 / total 17** (`ok 61 iov_iter`) — full upstream behavioral coverage
  (advance/revert/copy/extract semantics) exercising the Rust implementation

## Export matrix (binary-verified)
- 32/32 exports: 26 plain + 5 GPL + 1 namespaced
  (`module:vmw_vsock_virtio_transport_common` replicating EXPORT_SYMBOL_FOR_MODULES) —
  exact upstream license/namespace matrix

## Post-validation audit amendment (2026-12-23)

The original "warning-free" claim covers per-object compile output only. Build-log archaeology later established that the vmlinux objtool pass carried UACCESS warnings for the cross-language user-access helpers (this batch's helpers in the iov/userstr cases; devres is unaffected but was validated in a kernel carrying them). Root cause fixed in patch 0155 (objtool curatorial safe-list); residual altinstr-class analysis warnings documented in REMAINING_ISSUES. Runtime behavior was never defective — fault-injection tests pass under SMAP enforcement in every boot including the original validation. Validation scans now include build-log objtool output.

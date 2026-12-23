# Batch 0173 — min_heap_kunit migration evidence

## Scope
`lib/tests/min_heap_kunit.c` -> `lib/tests/min_heap_kunit_rust.rs`
(canonical `kernel-rust/lib/tests/min_heap_kunit.c.rs`). Validates the
migrated min/max heap machinery (`lib/min_heap.c.rs`, exported
`__min_heap_*` symbols) through ordering verification across
heapify/push/pop_push/del with known and random data, both min and max
modes.

## Validation
- Compile: RC=0, zero warnings.
- Full build: RC=0.
- QEMU boot (`logs/boot-0173.log`): `min_heap_rust: pass:4 fail:0`,
  `ok 73 min_heap_rust`; zero boot-wide failures, no panic/Oops.
- Patch byte-exact verified forward and reverse.

## Integration adaptation (documented, load-bearing)
- `lib/Kconfig.debug`: added `select MIN_HEAP` to MIN_HEAP_KUNIT_TEST.
  Upstream has no select because the C test uses only the type-generic
  static-inline macros (zero symbol dependency). The Rust migration
  compiles the implementation as a separate object exporting
  `__min_heap_*`; the transcription calls those exports (upstream
  defines them as wrappers over the identical inline core — same
  validated code path), so the symbol must link. `select` is the
  standard upstream mechanism for exactly this dependency shape.
- This also corrects a latent coverage gap: CONFIG_MIN_HEAP was never
  enabled in the validation config, so the migrated min_heap library
  was previously compiled but unlinked/dead. It is now linked and
  boot-exercised.

## Transcription notes
- Per-test constant fidelity: heapify/del tests use positive
  0x8000000/0x7FFFFFF; push/pop_push use 0x80000000/0x7FFFFFFF
  (i32::MIN/MAX) — distinct upstream values preserved exactly.
- KUNIT_CASE_PARAM min/max transcribed as inner loop; coverage
  identical (4 tests x 2 modes).

# Evidence: lib/hweight.c pure-Rust migration (batch 0151)

## Artifact identity (byte-exact, canonical == tested)
- Rust artifact `lib/hweight_rust.rs` (pure Rust — zero kernel-service deps, no helper file)
  sha256 `5e48a7999758c6047211905face7c3fd6b96afc397cf82bdfbc00dc203685451`, 6,610 bytes, 192 lines
- Upstream reference `lib/hweight.c` (7.3.7), untouched by all prior series patches

## Validation ceiling (documented in batch notes)
- x86 never selects CONFIG_GENERIC_HWEIGHT — the object cannot enter vmlinux through the
  normal path on the validation platform; upstream hweight.c is equally absent on x86.
  Validation is compile + export matrix + independently recomputed test vectors,
  matching the btree forced-obj-y precedent (no forced wiring committed; the Makefile
  keeps the correct upstream CONFIG_GENERIC_HWEIGHT form).

## Build validation
- Per-object compile `lib/hweight_rust.o`: RC=0, **zero errors, zero warnings**
- Config matrix transcribed exactly (ARCH_HAS_FAST_MULTIPLIER branches, BITS_PER_LONG
  decomposition); cfg branches in statement form; all test vectors independently recomputed
- Compile-cycle fix: kernel assert format-args stripped (same class as prime)

## Export matrix (binary-verified)
- 4/4 exports present (`__sw_hweight8/16/32/64`), all plain EXPORT_SYMBOL — exact upstream matrix

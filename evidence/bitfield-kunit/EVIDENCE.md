# Batch 0175 — bitfield_kunit migration evidence

## Scope
`lib/tests/bitfield_kunit.c` -> `lib/tests/bitfield_kunit_rust.rs`
(canonical `kernel-rust/lib/tests/bitfield_kunit.c.rs`). Validates the
bitfield encode/decode semantics: constants matrix across u/le/be
widths (x86 le=identity, be=bswap) plus exhaustive variable identity
loops (encode(v)==v<<ffs for all v below 1<<popcount, 17 masks).

## Validation
- Compile: RC=0, zero warnings. Full build: RC=0.
- QEMU boot (`logs/boot-0175.log`): `bitfields_rust: pass:2 fail:0`;
  zero boot-wide failures, no panic/Oops.
- Patch byte-exact forward/reverse.
- Arithmetic model cross-verified in Python pre-compile, catching a
  desk-check defect: field_multiplier is the lowbit itself
  (field & -field), not field/lowbit — corrected before first compile.
- Upstream compute-width fidelity: products in u64 then truncation to
  type width, exactly as the C promotion chain.

## Notes
- TEST_BITFIELD_COMPILE negative compile-failure cases untranslatable
  (C compile-assert machinery), documented.

# crypto/crypto_null.c — batch 0230 evidence

## Scope
crypto/crypto_null.c (124 lines): null algorithms — digest_null (shash)
+ ecb(cipher_null) (skcipher) — boot-registered trivial algorithms.

## Object-verified composition resolutions
- Layouts kernel-probe-verified AND object-verified: shash_alg 504
  (12 fn ptrs + descsize + union common), skcipher_alg 480 (7 fn ptrs +
  walksize + union common). Initial transcription wrong (missing
  export/import/export_core/import_core) — caught by object size
  comparison (496 vs 504, 456 vs 480) and corrected to upstream-exact.
- **.data sections BYTE-IDENTICAL: 984 bytes, zero diffs** — static
  initializers exact including embedded names, priority 100, all scalars.
- Relocation offsets byte-identical: 9 relocs at 0x00-0x48/0x1f8-0x208.
- skcipher_request: cryptlen@0 src@0x10 dst@0x18 probe+disasm verified.
- memcpy_sglist consumption — Rust-to-Rust (scatterwalk batch 0225) —
  first cross-artifact crypto consumption: the migrated artifact consumes
  an already-migrated implementation rather than a C extern.
- Option-typed cipher_alg mirror adaptation for const-zero union init
  (layout-identical nullable-pointer optimization).
- modinfo: 7 entries (4 aliases + file/license/description) — aliases
  include parenthesized template-instance names.

## Object verification results
- undefineds IDENTICAL (5 externs, no shim)
- .data byte-identical; zero panic machinery

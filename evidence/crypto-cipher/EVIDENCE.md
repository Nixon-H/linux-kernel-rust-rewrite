# crypto/cipher.c — batch 0219 evidence

## Scope
crypto/cipher.c (91 lines): single-block cipher operations —
crypto_cipher_setkey + encrypt_one/decrypt_one with unaligned
bounce-buffer paths. 3 public functions, 1 upstream-static helper,
EXPORT_SYMBOL_NS_GPL ×3 (GPL + CRYPTO_INTERNAL namespace).

## Object-verified composition resolutions
- Crypto struct types not bindgen-exposed: exact-layout repr(C) mirrors
  (corpus precedent: ecdh_helper KppSecret). Offsets object-verified
  against pristine disassembly: crypto_tfm.__crt_alg @ 0x18,
  cra_blocksize @ 0x24, cra_alignmask @ 0x2c, cra_u.cipher @ 0x148,
  cia_min/max 0x148/0x14c, cia_setkey 0x150, cia_encrypt 0x158 —
  migrated object emits identical offset immediates.
- crypto_cipher base at offset 0: cipher ptr == tfm ptr.
- kmalloc dynamic-size path: direct __kmalloc_noprof extern (no
  constant-size folding chain — distinct from async.c's kmem_buckets
  path). GFP_ATOMIC 2080 bindgen-verified, matches pristine 0x820.
- ALIGN: object-verified add/not/and composition.
- cia fn-pointer fields typed non-optional in mirrors: unconditional
  indirect calls exactly as upstream (fast path is even a tail call in
  pristine — optimizer domain).
- memcpy/kfree_sensitive extern consumption.

## First-in-program: EXPORT_SYMBOL_NS_GPL with plain namespace
Custom global_asm emission matching upstream record layout exactly:
asciz license + ascii namespace + balign 8 + quad sym — 0x20 stride,
section total 0x60. Export hex dumps byte-identical pristine-vs-rust
(object-verified). Distinct from iov_iter's module:-prefixed namespace.

## Review catches during transcription
- panic_const_add_overflow emission from absize/ALIGN addition —
  wrapping arithmetic corrections (C arithmetic is wrapping).
- Edition-2024 inner-unsafe-block discipline throughout.

## Object verification results
- Undefined symbols: IDENTICAL (kfree_sensitive, __kmalloc_noprof, memcpy)
- Export hex dumps: BYTE-IDENTICAL
- Export relocations: 3, correct targets
- Key instruction offsets: identical (0x18/0x148/0x158 immediates)

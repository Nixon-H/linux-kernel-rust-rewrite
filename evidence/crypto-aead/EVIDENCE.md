# crypto/aead.c — batch 0224 evidence

## Scope
crypto/aead.c (313 lines): AEAD type registration + setkey/setauthsize/
encrypt/decrypt front-end machinery with NEED_KEY flags discipline.
Exports ×13.

## Object-verified composition resolutions
- crypto_aead: authsize@0, reqsize@4, base@8 — init_tfm instruction-
  identical convergence: orb $0x1 (NEED_KEY) @ crt_flags, cra_reqsize
  read at 0x30 stored tfm-4, maxauthsize stored tfm-8 — migrated object
  emits the identical instruction sequence as pristine.
- aead_alg layout cross-verified: base@0x40, exit at alg-0x18, init at
  alg-0x20, maxauthsize at alg-0xc — consistent across init_tfm disasm.
- NEED_KEY flags discipline: direct crt_fields |=/&=~/read compositions.
- setauthsize validation: maxauthsize inline-chain reads (pure field
  reads — CSE-eligible, unlike sig's indirect double-call class).
- alloc_sync_aead: ASYNC mask/type inversion + ERR_PTR composition.
- prepare_alg: max3 validation 0x200, chunksize default to cra_blocksize.
- crypto_aead_set_reqsize direct store (distinct from dma variant).

## Object verification results
- Undefined symbols: IDENTICAL (11 externs)
- crypto_aead_type rodata: BYTE-IDENTICAL
- init_tfm: instruction-identical composition sequence
- Exported function count: 13 both objects
- Zero panic machinery

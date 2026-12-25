# crypto/akcipher.c — batch 0223 evidence

## Scope
crypto/akcipher.c (252 lines): Public Key Encryption type registration
+ synchronous encrypt/decrypt request machinery. Exports ×7.

## First-in-program machinery classes banked
1. **Completion/swait composition**: init_completion inline = done=0
   store + __init_swait_queue_head extern with exact "&x->wait"
   stringification + zero-static key. reinit_completion = done=0 inline.
   crypto_wait_req switch on -EINPROGRESS(-115)/-EBUSY(-16).
2. **Scatterlist consumption**: sg_init_one extern — scatterlist/
   completion bindgen-exposed (no mirrors needed).
3. **crypto_async_request/akcipher_request layout**: object-verified
   0x30/0x48 sizes with field offsets confirmed against disassembly.
4. **kzalloc GFP composition**: 0xdc0 (GFP_KERNEL|__GFP_ZERO) —
   object-verified immediate.

## Object verification results
- Undefined symbols: IDENTICAL (13 externs)
- crypto_akcipher_type rodata: BYTE-IDENTICAL (maskset=AHASH_MASK=0xe —
  distinct family variance caught and verified)
- sync_prep instruction-level convergence: leal 0x48(%r15) identical,
  0xdc0 immediate identical, buf arithmetic exact
- swait string content exact
- Zero panic machinery
- Stack-local sync_data layout: optimizer domain (documented)

## Review catches during transcription
- modinfo lengths compiler-corrected (file 30, desc 52)
- Elvis-operator chains transcribed as structured early-returns —
  documented adaptation, semantically exact

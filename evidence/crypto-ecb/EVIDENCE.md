# crypto/ecb.c — batch 0227 evidence

## Scope
crypto/ecb.c (228 lines): ECB mode template — lskcipher instantiation
with simple2 local variants + shared-simple fallback. Template-registered
module (no exports — all LOCAL + initcall machinery).

## Object-verified composition resolutions
- **co.base container-of composition** — the key structural decode:
  crt_alg/spawn alg pointers reference lskcipher_alg's co.base (the
  crypto_instance alg overlay), NOT the lskcipher_alg start. container_of
  subtracts 0x40. Object proof: pristine init_tfm spawn arithmetic
  alg+0x1a0 resolves exactly (spawn@inst+0x1e8, co.base@inst+0x48) —
  after the fix mine emits movl $0x1a0 instruction-identical.
- Layout algebra closed via kernel-compiled offsetof probe:
  crypto_instance.__ctx@0x1a0, sizeof crypto_alg 0x188, sizeof instance
  0x1e8, spawn 0x30, s.base@inst+0x48, alignof crypto_alg 8.
- crypto_lskcipher ctx at tfm+0x20; spawn type=1 mask=0xf immediates.
- alloc 0x218 constant-size cache composition via crypto_ecb.c shim.
- crypto_ecb_tmpl 208 bytes object-verified. THIS_MODULE NULL built-in.
- initcall6 self-relative emission; no_mangle roots (rustc internalizes
  private functions otherwise — cascade eliminates the whole object).
- alloc_instance_simple2 inlined into create2 upstream — structure-exact.
- Fragmented modinfo: audited corpus emission pattern; all six entries
  content-correct (file/license/description/alias×2/import_ns).

## Object verification results
- 9 functions both objects; undefineds identical modulo shim
- init_tfm movl $0x1a0 instruction-identical
- create cra_ctxsize copy at inst+0x70, spawn_alg read at inst+0x1f8 —
  identical offsets
- Zero panic machinery

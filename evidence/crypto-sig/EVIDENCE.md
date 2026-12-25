# crypto/sig.c — batch 0221 evidence

## Scope
crypto/sig.c (182 lines): Public Key Signature type registration —
crypto_sig_type static, alloc/register/unregister/instance/grab plus
sig_prepare_alg default-installation logic. EXPORT_SYMBOL_GPL ×5.

## Object-verified composition resolutions
- Near-isomorphic to kpp (batch-0220 compositions reused) with
  sig-specific divergences all object-verified:
- crypto_sig.base @ 0: tfm ptr == sig ptr — init_tfm tail call passes rdi
  unchanged (object-verified, distinct from kpp's -8 arithmetic).
- sig_alg base @ 0x48 (9 fn ptrs), algsize 0x48, tfmsize 0, type=7 —
  rodata byte-identical pristine-vs-rust.
- sig_instance s.base @ 0x50 (head[0x48]) — free_instance ±0x50 verified.
- prepare_alg branch structure exact: conditional installs for sign/
  verify/set_priv/max_size/digest_size, EINVAL on missing set_pub/
  key_size — cmpq sequence order object-verified.
- cra_type/cra_flags at abs 0x188/0x68 — cross-verified consistent with
  crypto_alg offsets established in cipher/kpp.

## First-in-program: macro double-evaluation exactness
DIV_ROUND_UP_POW2(n, d) = n/d + !!(n & (d-1)) evaluates n TWICE.
sig_default_size therefore calls crypto_sig_keysize twice as an indirect
call — object-verified double callq *-0x28 in pristine (no CSE across
side-effecting indirect calls). Transcription mirrors the double
evaluation exactly; migrated object verified emitting exactly 2 calls.
A single-cached-let transcription would have been observably wrong
(algorithm key_size callbacks may be stateful) — a silent-divergence
class the object-first discipline catches.

## Object verification results
- Undefined symbols: IDENTICAL (6 externs)
- crypto_sig_type rodata: BYTE-IDENTICAL
- default_size: exactly 2 indirect key_size calls (exact)
- prepare_alg cmpq sequence: correct order and offsets
- Function sizes vary within optimizer domain (documented tolerance)

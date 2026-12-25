# crypto/rng.c — batch 0222 evidence

## Scope
crypto/rng.c (245 lines): RNG type registration + default-stdrng global
state machinery (mutex-protected singleton, refcounted). Exports ×8.

## Object-verified composition resolutions
- rng_alg layout: generate@0, seed@8, set_ent@0x10, seedsize@0x18,
  base@0x20 — all immediates object-verified (cmpl 0x200/0x18, leaq 0x20,
  cra_type abs 0x160, cra_flags abs 0x40).
- crypto_rng_type rodata byte-identical (type=0xc, algsize 0x20).
- DEFINE_MUTEX all-zero composition (extable precedent) — statics shapes
  identical pristine-vs-rust: lock 24B / rng-ptr 8B / refcnt 4B LOCAL bss.
- get_random_bytes_wait composition: wait_for_random_bytes extern then
  get_random_bytes extern, wait's status returned — object-verified.
- CONFIG_CRYPTO_RNG undefined (RNG2 is the built-in symbol): real
  crypto_del_default_rng compiles out — absent from BOTH objects exactly;
  rng_exit therefore empty (endbr64+ret) in .exit.text, 5 bytes exact.
- module_exit for built-in: annotated function only, no registration
  section — object-verified absence of exitcall machinery.

## Review catches during transcription
- panic-on-overflow in loop counters and refcount arithmetic — wrapping
  corrections (established check class).
- modinfo description length miscount — compiler-caught.

## Object verification results
- Undefined symbols: IDENTICAL (10 externs)
- crypto_rng_type rodata: BYTE-IDENTICAL
- Static shapes: identical (24/8/4 LOCAL)
- .exit.text: present, correct
- register_rng immediates: exact (0x200/0x160/0x40)

# crypto/kpp.c — batch 0220 evidence

## Scope
crypto/kpp.c (140 lines): KPP type registration — crypto_kpp_type
frontend static, alloc/grab/has/register/unregister, instance
registration. EXPORT_SYMBOL_GPL ×6, module metadata.

## Object-verified composition resolutions
- CONFIG_PROC_FS + CONFIG_CRYPTO_USER both unset: crypto_kpp_show/report
  compile out entirely — absent from pristine object. Compile-out
  documented rather than unverifiable cross-config transcription
  (precedent: ksysfs batch-0217); type static has NULL show/report
  exactly as upstream's omitted initializers.
- Struct offsets object-verified against pristine disassembly:
  crypto_tfm.__crt_alg @ 0x18, exit @ 0x10; kpp_alg.init/exit at
  alg-0x10/alg-0x8 (base @ 0x30); crypto_kpp.base @ 8; kpp_instance
  s.base @ 0x38 (free @ 0 + head[0x30]); crypto_alg.cra_flags @ 0x20,
  cra_type @ 0x140.
- crypto_kpp_type: 80-byte rodata — byte-identical hex pristine-vs-rust,
  relocation structure identical (extsize @8 extern, init_tfm @0x10,
  free @0x28 local), u32 tail values exact (type=8, maskclear=~0xf,
  maskset=0xf, tfmsize=8, algsize=0x30).
- init_tfm instruction-level convergence: movq 0x18 / cmpq -0x8 / je /
  testq sequence identical to pristine — the container_of+NULL-test
  composition reproduces exactly.
- WARN_ON zero-byte pure condition (!CONFIG_BUG — batch-0218 class).
- crypto_alloc_tfm inline → crypto_alloc_tfm_node with NUMA_NO_NODE=-1
  (object-verified 0xffffffff immediate, tail call).
- init/exit are real NULL-tests upstream; exit_tfm/free_instance are
  unconditional indirect calls — transmute composition (banked).

## First-in-program: const static struct with fn-pointer initializers
crypto_kpp_type emitted as a Rust static — lands in .rodata with
identical relocation structure. Non-Copy union members via ManuallyDrop
(transparent, layout-exact). Crypto mirror structs duplicated from
cipher.c.rs per standalone-compilation-unit structure.

## modinfo emission
file/license/description exact upstream strings. Fragmented per-static
.modinfo sections — matches audited corpus emission pattern
(spurious_rust.o: 3 fragments vs pristine 1); linker merges at vmlinux
link, content converges exactly.

## Review catches during transcription
- Option::unwrap emitted unwrap_failed panic machinery — corrected to
  transmute unconditional-call composition (undefineds then identical).
- fn-pointer-stored internals needed extern "C" ABI.

## Object verification results
- Undefined symbols: IDENTICAL (7 externs)
- crypto_kpp_type rodata: BYTE-IDENTICAL
- Relocation structure: identical
- modinfo content: exact strings, corpus-standard fragmentation
- Exports: 6 GPL records

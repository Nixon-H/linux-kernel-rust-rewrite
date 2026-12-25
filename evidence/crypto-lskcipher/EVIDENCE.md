# Batch 0231 — crypto/lskcipher.c — object-verification evidence

## Object composition verification (pristine vs Rust)

- undefined symbols: identical modulo the banked shim-transfer class
  (pristine inlines kmalloc_caches/__kmalloc_cache_noprof through the
  constant-size cache chain; the Rust artifact externs
  rust_helper_kzalloc_lskcipher_instance — the shim object carries the
  chain undefineds; audited precedent ecb/api/algboss).
- crypto_lskcipher_type rodata: BYTE-IDENTICAL — type=4@0x38,
  maskclear=0xfffffff0@0x3c, maskset=0xf@0x40, tfmsize=0@0x44,
  algsize=0x40@0x48; 7 leading null fn pointers.
- .export_symbol: 11/11 entries, exact exported names matching the 11
  EXPORT_SYMBOL_GPL lines. encrypt_sg/decrypt_sg/init_lskcipher_ops_sg
  global-but-unexported — object-verified.
- no .modinfo in pristine (composite crypto_skcipher fragment) — none
  emitted. scatterwalk-precedent documented.

## Instruction-level convergence

- crypto_lskcipher_setkey: EXACT size 180=180; negative-offset idiom
  instruction-identical — cmpl -0x18(%rcx)/-0x14(%rcx) min/max keysize
  reads through the unadjusted crt_alg pointer (co.base at alg+0x40,
  min@+0x28 max@+0x2c relative).
- lskcipher_register_instance: instruction-identical composition —
  cmpq null free check (WARN_ON compiles to plain branch, object-
  verified), leaq 0x8 alg overlay, prepare chain, addq $0x48 s.base
  overlay, tail-jmp crypto_register_instance, EINVAL 0xffffffea.
- lskcipher_alloc_instance_simple: leaq 0x1e8 spawn arithmetic
  instruction-identical; property-copy offsets byte-identical —
  0x6c cra_blocksize / 0x70 cra_ctxsize(=8) / 0x74 cra_alignmask /
  0x7c cra_priority writes through the inst+0x48 co.base overlay; co
  scalar copies at 0x30/0x34/0x38/0x40 with identical access counts
  (1/2/1/2); cra_name write at inst+0x84 both; extern inventory 6/6
  identical.

## Layout verifications (kernel-compiled probe + object cross-confirm)

- struct skcipher_walk: size 0x70, src@0 dst@0x18 nbytes@0x30 total@0x34
  iv@0x50 — probe-verified, then walk access offsets cross-confirmed in
  pristine crypt_sg disassembly (movl 0x30 nbytes, 0x10/0x28 virt addrs,
  0x44 total relative to rsp frame).
- skcipher_request: base@0x20 iv@0x8 sizeof 0x50 (ctx at +0x50 object-
  verified through the PTR_ALIGN leaq/addq composition); base.tfm at
  req+0x40, base.flags at req+0x48 — object-confirmed.
- crypto_async_request: tfm@0x20 flags@0x28 — probe-verified.
- lskcipher_instance overlay algebra: free@0, union@0x8, s.base@0x48,
  alg@0x8, ctx spawn at inst+0x1e8 — all object-confirmed.
- sizeof(lskcipher_alg) 0x1c8 batch-array stride; allocation constant
  0x218 object-verified (kzalloc sizeof(*inst)+sizeof(*spawn)).

## Config compile-outs (documented per precedent)

- CONFIG_PROC_FS show / CRYPTO_USER report absent from pristine — not
  transcribed.
- WARN_ON compiles to plain conditional in this config — object-verified.

## Extern signature corrections (crypto/internal.h authoritative)

- crypto_spawn_tfm2 1-arity; crypto_create_tfm_node 3-arg with
  NUMA_NO_NODE; crypto_alloc_tfm_node 5-arg; __crypto_inst_setname
  4-arg (macro variants expand driver=name for the 1-variant).

## Validation

- compile zero-warning; full build PASS; boot 1231/0 across 225 suite
  rows — lskcipher type registration, alloc_instance_simple spawn
  machinery, and the sg walking loop exercised by boot-time crypto
  self-tests (CONFIG_CRYPTO_SELFTESTS_FULL=y).
- closure byte-exact both directions: forward apply reproduces the
  migration tree byte-exactly; patch -R restores pre-state byte-exactly.

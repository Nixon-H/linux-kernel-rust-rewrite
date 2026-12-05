# Adversarial audit — `lib/crypto/chacha.c` → Rust

Scope: supplied C and supplied Rust only. No build, link, or runtime
validation performed. KUnit ignored per instruction. Generic core
(`chacha_block_generic`/`hchacha_block_generic` Rust implementation),
Makefile/Kconfig, and `bindings::chacha_state` generation were not
supplied — items depending on them are marked uncertain.

## Concrete defects

### MAJOR-1 — `CONFIG_CRYPTO_LIB_CHACHA_ARCH` branch dropped; unconditional generic dependency
- C: `#ifdef CONFIG_CRYPTO_LIB_CHACHA_ARCH` includes arch `chacha.h`
  defining `chacha_crypt_arch`/`hchacha_block_arch`; `#else` macros map
  them to `chacha_crypt_generic`/`hchacha_block_generic`. Arch init is
  `subsys_initcall(chacha_mod_init)` calling `chacha_mod_init_arch()`
  under `#ifdef chacha_mod_init_arch`.
- Rust: unconditionally declares/calls `chacha_block_generic` and
  `hchacha_block_generic`; `chacha_crypt`/`hchacha_block` always use
  generic. Comments admit arch acceleration/init are absent.

Impact: output-equivalent only if generic objects are linked.
Performance/feature-detection of arch implementations is lost.
Conditional BLOCKER: if upstream composite Makefile is retained,
`ARCH=y` excludes `chacha_generic.o` from `libchacha.o`, leaving the
Rust externs undefined at link. Makefile not supplied — link failure
mode uncertain, branch removal itself is concrete.

### MAJOR-2 — Loadable-module registration vs built-in composite library
- C: in generic case there is no `module_init`/`module_exit` at all;
  only `MODULE_DESCRIPTION("ChaCha stream cipher (RFC7539)")` /
  `MODULE_LICENSE("GPL")`, plus the conditional arch `subsys_initcall`
  above. This is a built-in library object (`libchacha.o` composite
  in upstream build), not an unconditional loadable module.
- Rust: unconditional `impl kernel::Module` + `module!{ name:
  "libchacha", description: "ChaCha stream cipher (RFC7539)",
  license: "GPL" }`, i.e. loadable-module init/exit registration.

Impact: initcall level and linkage type diverge (`module_init` vs
none/`subsys_initcall`; tristate `.ko` vs bool built-in composite).
If built as `.ko`, built-in `select=y` callers cannot rely on it;
if forced built-in, `module!` metadata/init registration is the
wrong mechanism and risks duplication with the generic core's own
module metadata. Exact failure depends on unsupplied Makefile/Kconfig
and Rust built-in support — divergence is concrete, failure mode
uncertain. Conditional BLOCKER for build integration.

### MINOR-1 — Stream alignment guarantee lost
- C: `u8 stream[CHACHA_BLOCK_SIZE] __aligned(sizeof(long));`
  /* aligned to potentially speed up crypto_xor() */
- Rust: `let mut stream = [0u8; CHACHA_BLOCK_SIZE];` — alignment 1,
  no alignment guarantee.

Proven impact is loss of the C performance guarantee; the Rust
byte-wise XOR does not require it. Residual risk: if the unsupplied
Rust `chacha_block_generic` casts `out` to `u32`/SIMD stores assuming
the C alignment contract, a misaligned stack buffer is UB/fault.
Generic core not supplied — UB impact unverified.

### MINOR-2 — Incomplete unsafe safety contracts (aliasing/alignment)
- Rust `chacha_crypt`/`hchacha_block`/`chacha_crypt_generic` safety
  docs list only validity/length for `state`/`dst`/`src`/`out`.
- Missing vs C implicit contract: `state` alignment, `out` (`u32*`)
  alignment, `dst==src` allowed but partial `dst`/`src` overlap
  forbidden, `state` must not alias `dst`/`src`/`out`.

Current C callers are unaffected; future Rust callers following only
the documented contract could create UB or partial-overlap results
differing from C word-wise `crypto_xor_cpy`. Implementation itself
correctly handles the valid cases: disjoint buffers and exact
`dst==src` (per-byte read-before-write).

## Residual risks / unverified

- Generic core: counter increment, constant-time behaviour, alignment
  assumptions, and `nrounds` handling of the external Rust
  `chacha_block_generic`/`hchacha_block_generic` not supplied, not audited.
- Build integration: Makefile/Kconfig, composite membership, symbol
  export status of generic symbols, `export_c_symbol_gpl!` availability,
  `Module::init` signature, and `bindings::chacha_state` layout for the
  target kernel version — all unverified.
- Performance: Rust byte-wise `crypto_xor_cpy` vs C word-wise version,
  plus `[0u8;64]` zero-init per block — compiler vectorisation/elimination
  unknown; no benchmark performed.
- Hardcoded `CHACHA_BLOCK_SIZE = 64` duplicates the C header macro;
  correct now, drift risk if header changes.

## Checked, no concrete defect found in supplied files

- ABI widths: `unsigned int`→`c_uint`, `int`→`c_int`, `const` state for
  HChaCha vs mutable for ChaCha, `u32*` out — all match.
- Export flavour: `EXPORT_SYMBOL_GPL` → `export_c_symbol_gpl!`, license
  `"GPL"` — match. Description string exact.
- Semantic branches: `while bytes >= 64`, tail `if bytes`, zero-length
  no block call/no counter increment, full-block loop — match C.
  Counter advance is via callee on the same `state` pointer — match.
- Constant-time/memneq: no secret comparison in either version; XOR loop
  branches only on public length/`i`, XOR is data-independent. No
  `memneq`/`memcmp` misuse introduced in this file.
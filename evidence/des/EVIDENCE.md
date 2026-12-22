# DES migration evidence

## Scope and artifact

Validated implementation row:

- upstream source: `lib/crypto/des.c`
- canonical Rust artifact: `kernel-rust/lib/crypto/des.c.rs`
- integrated path: `lib/crypto/des_rust.rs`
- final artifact size: 67,452 bytes, 1,672 lines
- final artifact sha256: `adc90644ae219b15313dc7e6c589f0bffdb800df55f5ad5939f70f93802a7d5a`

The validated scope is the generic software DES and triple-DES EDE library implementation in Linux 7.3.7 `lib/crypto/des.c`: exact PC1/RS/PC2/S-box tables, key expansion including weak/semi-weak key detection, DES encryption/decryption rounds, inlined `des3_ede_verify_key` semantics, repeated-key/FIPS behavior, triple-DES key expansion/encryption/decryption, exact error returns, exact context ABI, in-place operation, and the six exported symbols.

`crypto/des_generic.c` remains upstream C as the crypto-API wrapper/consumer. It is outside this file-level migration scope and is not a C fallback implementation of the migrated library logic. The upstream public/internal DES headers likewise remain unclaimed inventory rows.

`lib/crypto/aescfb.c` was considered during batch-scope research but was deliberately not included in batch 0140. It is a separate AES-CFB implementation using a different primitive and remains `NOT_STARTED`; the accepted batch is the cohesive DES/3DES implementation file only.

## Failure analysis and corrections

No post-build implementation defect required correction. The main integration risk found before validation was the FIPS binding boundary: the object-like `fips_enabled` macro/global cannot be called directly as a generated function binding without risking a name/semantic collision. The final integration adds `rust/helpers/fips.c` with the exact primitive `rust_helper_crypto_fips_enabled(void)`, which includes `<linux/fips.h>` and returns the real upstream `fips_enabled` value. Rust calls `bindings::crypto_fips_enabled()` after the project's normal `rust_helper_` prefix stripping. The helper is boundary infrastructure, not a C implementation of DES logic.

Other pre-validation properties were mechanically or independently verified rather than fixed after runtime failure:

- all key-schedule and S-box tables matched upstream exactly;
- errno constants are negative exactly once;
- the round-key cursor uses `wrapping_offset` only for the never-dereferenced final cursor advancement, avoiding Rust UB while preserving the C dataflow;
- table indices are bounded by construction, so checked indexing cannot panic in correct operation;
- all input bytes are read before output writes, preserving in-place operation;
- `des3_ede_verify_key`'s double-`goto` structure is represented by an equivalent `bad` flag with the same short-circuit behavior; `key_len` remains unused exactly as upstream;
- `unsigned long` key-expansion temporaries are narrowed to `u32` because all values already fit in 32 bits and upstream passes them through `rol32` truncation. Independent reviewers specifically examined this and found no behavioral mismatch.

## Stage 1: structural and independent review

Review evidence is in `audit/` and adjudicated in `audit-adjudication.md`.

Completed independent reviews:

- key-schedule audit: no blocker or major defect;
- cipher/ABI audit: no blocker or major defect;
- final integration audit: no findings across the exact Makefile replacement, deletion/no-C-fallback state, Rust artifact, bindings include, FIPS helper, helpers inclusion, and export surface;
- evidence-consistency audit: no findings across hashes, sizes, totals, export surface, reconstruction counts, provider statements, and the precise raw-cipher-versus-skcipher selftest scope.

A manual/mechanical table audit also passed: every entry of `PC1[256]`, `RS[256]`, `PC2[1024]`, and `S1..S8[64]` was reparsed from the final artifact and compared byte-for-byte with upstream.

Provider failures are recorded transparently in `audit/provider-attempts.txt` and are not counted as evidence: DeepSeek verification returned OpenCode Go HTTP 429 monthly-quota exhaustion with zero output, and OpenRouter `stealth/tinsel-alpha` previously returned HTTP 404 because the model is no longer served.

## Stage 2: clean-tree compilation and runtime validation

Final validation used a clean post-0139 reconstructed source tree plus only the DES integration delta. The complete experimental tree was first compared with the post-0139 reconstruction: exactly six intended differences existed and no unexpected mutation was present.

Clean-tree build:

- source tree: Devin-cloud `/home/ubuntu/des-next-tree`
- build directory: Devin-cloud `/home/ubuntu/des-clean-build-0140`
- result: `Kernel: arch/x86/boot/bzImage is ready (#1)`
- compiler warning diagnostics: 0
- compiler error diagnostics: 0
- Rust warnings: 0
- bindgen `WARN bindgen::codegen` lines: 0
- raw build log size/hash before compression: 59,712 bytes, sha256 `8a22a152880ad4cda696bfda5c25740f1b22d004efcc2cc53dcc6b036a00af97`
- scan details: `build-scan.txt`

Relevant effective validation config (`validation-config.txt`):

- `CONFIG_RUST=y` (present in the effective kernel config)
- `CONFIG_KUNIT=y`
- `CONFIG_KUNIT_AUTORUN_ENABLED=y`
- `CONFIG_KUNIT_DEFAULT_ENABLED=y`
- `CONFIG_KUNIT_DEFAULT_TIMEOUT=300`
- `CONFIG_CRYPTO_DES=y`
- `CONFIG_CRYPTO_LIB_DES=y`
- `CONFIG_CRYPTO_ECB=y`
- `CONFIG_CRYPTO_MANAGER=y`
- `CONFIG_CRYPTO_MANAGER2=y`
- `CONFIG_CRYPTO_SELFTESTS=y`
- `CONFIG_CRYPTO_SELFTESTS_FULL=y`
- `CONFIG_CRYPTO_FIPS` unset

Clean image/object hashes:

- bzImage size 2,049,024 bytes; sha256 `69e705a74e9da72323e99ed41c7ae53ddf65a2d2dcb5e56f5c7f67e04f9c6c9e`
- vmlinux size 14,693,608 bytes; sha256 `7e8d6798f3bdb9f68b8e4aa9235c495de7524d03fdc85a034abdf0d1c04dd394`
- `lib/crypto/des_rust.o` size 102,240 bytes; sha256 `1236eedbde54851d015877a5ddc75ebfe29f138142d072353ef4831c5d31167b`
- consumer wrapper `crypto/des_generic.o` size 5,216 bytes; sha256 `c046b90b400170463f4d55423aa1ceb9f7a854f2d3f6f464f56966df4c771175`

Clean QEMU/KUnit log: `qemu-des.log`

Required markers and totals:

- `INITRAMFS_ALIVE` reached
- `INITRAMFS_TESTS_COMPLETE` reached
- top-level KUnit suites: 114
- aggregate KUnit totals: pass 694, fail 0, skip 14, total 708
- zero `not ok` lines
- zero positive matches for kernel panic, `BUG:`, `Oops`, `WARNING:`, `Call Trace`, `RIP:`, or general-protection failure text
- QEMU audit accepted the expected timeout result after the kernel halted: qemu rc 124

DES-specific embedded KUnit results (`des_rust`, suite 58): pass 12, fail 0, skip 0, total 12.

The 12 tests cover fixed FIPS 46-3 and Applied Cryptography DES vectors, multi-vector encrypt/decrypt round trips, weak and semi-weak keys, parity-independent weak-key detection, valid non-weak keys, invalid key lengths and null keys, unaligned input/output, in-place encryption/decryption, triple-DES EDE vectors, repeated-key semantics, and triple-DES in-place operation.

## Crypto-API/selftest reasoning

This validation is stronger than link-only evidence but is still accurately described as synchronous selftest evidence rather than broad consumer stress:

1. `CONFIG_CRYPTO_DES=y` builds in the remaining `crypto/des_generic.o` wrapper, which registers `des-generic` and `des3_ede-generic` as cipher algorithms using the six Rust library exports.
2. `CONFIG_CRYPTO_SELFTESTS=y` and `CONFIG_CRYPTO_SELFTESTS_FULL=y` are both set in the effective config. The boot log contains the positive global line `alg: full crypto tests enabled.  This is intended for developer use only.`
3. `crypto_algapi_init` is a `late_initcall`; it starts cryptographic algorithm tests after built-in algorithms have registered. Because DES/3DES register as legacy `CRYPTO_ALG_TYPE_CIPHER` algorithms, upstream `alg_test` selects the `ecb(des)`/`ecb(des3_ede)` test-vector suites but invokes `alg_test_cipher` on the raw cipher interface rather than instantiating/testing an skcipher.
4. `alg_test_cipher` runs the deterministic upstream DES/3DES template vectors in both encryption and decryption through `crypto_cipher_setkey`, `crypto_cipher_encrypt_one`, and `crypto_cipher_decrypt_one`, including weak-key `setkey` error expectations and multi-block vectors. The skcipher slow randomized/fuzz path is not applicable to these raw cipher registrations; the global full-selftest line does not add fuzz iterations for this particular legacy-cipher path.
5. Non-FIPS successful selftests are intentionally silent. Failure produces `alg:` error/warning text and WARN diagnostics. The complete QEMU log contains no DES/3DES failure line, no crypto selftest failure line, no warning, and no bad kernel pattern.
6. Consequently the run is evidence that the enabled deterministic crypto-API selftest path completed without the mandatory failure diagnostics. It is not claimed as positive AF_ALG userspace evidence, `/proc/crypto` evidence, skcipher fuzz evidence, or broad downstream consumer stress.

Unrelated `alg: No test for mldsa*` lines are upstream test coverage notices for ML-DSA, not DES failures.

## Export/object matrix

`exports.txt` records the clean-tree result:

- upstream `lib/crypto/des.o` absent;
- `lib/crypto/des_rust.o` present;
- consumer `crypto/des_generic.o` present and linked against the library symbols;
- exactly these six DES symbols in `Module.symvers`, all `EXPORT_SYMBOL_GPL` and defined in `vmlinux`:
  - `des_expand_key`
  - `des_encrypt`
  - `des_decrypt`
  - `des3_ede_expand_key`
  - `des3_ede_encrypt`
  - `des3_ede_decrypt`
- boundary helper `rust_helper_crypto_fips_enabled` also GPL-exported by the normal Rust helper mechanism;
- no unexpected DES export.

This exactly matches the upstream `lib/crypto/des.c` export surface.

## Patch and reconstruction evidence

Integration patch: `kernel-integration/linux-7.3.7/0140-des-rust.patch`

Final patch metadata:

- patch sha256: `6e2fc783a736a0d020f262b22f4ce81f57aeeef8b1e8d48b86c2636e41b8660a`
- patch size: 104,929 bytes, 2,622 lines
- patch dry-run/application against the exact post-0139 tree: `PATCH_RC=0`

The patch makes exactly the intended integration changes:

- replaces `libdes-y := des.o` with `libdes-y := des_rust.o` in `lib/crypto/Makefile`;
- deletes upstream `lib/crypto/des.c`;
- adds integrated `lib/crypto/des_rust.rs`, byte-identical to canonical `kernel-rust/lib/crypto/des.c.rs`;
- adds `<crypto/des.h>` to `rust/bindings/bindings_helper.h`;
- adds exact primitive boundary helper `rust/helpers/fips.c`;
- includes that helper from `rust/helpers/helpers.c`.

Rolling reconstruction evidence:

- summary: `rolling-reconstruction-summary.json`
- patch-series log: `reconstruction-patch.log`
- zero-byte tree diff: `rolling-reconstruction.diff`

Rolling reconstruction passed with:

- status `PASS`, zero errors;
- 111 patches;
- 155/155 artifact rows verified;
- 154 unique canonical artifacts copied;
- 61/61 control files verified;
- 152/152 deleted C sources verified;
- 2/2 explicit decompressor-boundary files verified;
- exactly the eight historical expected patch failures, none introduced by patch 0140;
- patch 0140 itself applying cleanly with no reject;
- a zero-byte recursive diff between `/home/ubuntu/reconstruct-0140` and the validated `/home/ubuntu/des-next-tree`.

## Residual scope explicitly not claimed

- runtime execution of the FIPS-enabled repeated-key branches (`CONFIG_CRYPTO_FIPS` is unset; the branches are implemented and source-reviewed but only non-FIPS behavior executes);
- migration of `crypto/des_generic.c`, DES public/internal headers, or any other crypto API/core file;
- migration of `lib/crypto/aescfb.c` or any non-DES cipher;
- loadable-module behavior and module metadata parity;
- non-x86 or big-endian runtime validation;
- positive AF_ALG userspace or `/proc/crypto` evidence;
- broad downstream consumer/runtime stress beyond the built-in crypto-manager selftests and embedded KUnit tests;
- fault injection, sanitizer coverage, randomized external differential testing, measured constant-time behavior, and performance parity.

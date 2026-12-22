# ML-DSA migration evidence

## Scope and artifact

Validated implementation row:

- upstream source: `lib/crypto/mldsa.c`
- canonical Rust artifact: `kernel-rust/lib/crypto/mldsa.c.rs`
- integrated path: `lib/crypto/mldsa_rust.rs`
- final artifact size: 35,732 bytes, 1,017 lines
- final artifact sha256: `f6c43e637c5b1de35ca5a73021c9b46a1748e3e8534af25e1d3d335600b4753c`

The validated scope is the generic software ML-DSA verification implementation in `lib/crypto/mldsa.c`, including verification-only key/signature decoding, NTT arithmetic, challenge/matrix expansion, hint use, `w1` encoding, exact error returns, workspace allocation/lifetime, and exported symbol surface. The implementation uses the already migrated in-tree Rust SHA-3/SHAKE implementation through generated bindings. Only the small upstream header-inline SHAKE init/update wrappers are transcribed locally.

The upstream C KUnit file `lib/crypto/tests/mldsa_kunit.c` was used as a validation harness. It is not counted as migrated implementation coverage. The separate `include/crypto/mldsa.h`, `lib/crypto/fips-mldsa.h`, `crypto/mldsa.c`, test-vector, and test-source inventory rows also remain unclaimed.

## Failure analysis and corrections

The first independent read-only adversarial review rejected the draft because the errno constants were already negative but every return site negated them again. That would have returned positive values for malformed input, allocation failure, invalid algorithm, and signature rejection, causing normal `err < 0` callers to treat failures as success. The six return sites were corrected before any acceptance evidence was collected.

Other corrections made before final validation:

- removed a dead `_r1_unused` declaration;
- removed the single unnecessary nested `unsafe` block reported by rustc;
- initialized the fixed workspace before forming a Rust mutable reference. `kmalloc` does not zero memory, and upstream uses raw C allocation memory directly. Rust requires the object behind `&mut` to be initialized. The fixed object is zeroed once; every logical field still follows the upstream overwrite-before-use dataflow, and the variable-length `z`/`h` regions are still first written by their decoders;
- corrected the integration patch's `bindings_helper.h` hunk representation after rolling reconstruction exposed an anchor collision with the historical overlapping include patches. The final zero-context insertion produces exactly the same final tree bytes but applies both to the ordinary post-0138 tree and to the rolling reconstruction ordering. This was a patch-packaging correction, not an implementation change.

## Stage 1: structural and independent review

Review evidence is in `audit/` and adjudicated in `audit-adjudication.md`.

The final broad read-only review returned `ACCEPT WITH MINOR ISSUES` for the corrected artifact, with no blocker or major defect in Montgomery arithmetic, NTT indexing, zeta constants, decoding, malformed-input handling, workspace layout, union lifetimes, SHAKE sequencing, control flow, error precedence, overflow behavior, or export surface. A separate focused review of the final fixed-workspace initialization delta returned `ACCEPT`.

Requested external provider attempts are recorded transparently in `audit/provider-attempts.txt` and are not counted as evidence: OpenRouter `stealth/tinsel-alpha` returned HTTP 404 because the model is no longer served, and OpenCode `deepseek-v4.1-flash` returned HTTP 429 because the OpenCode Go monthly quota is exhausted.

The accepted independent evidence is therefore the read-only adversarial reviews plus the clean compile, exact export matrix, upstream in-kernel KUnit suite, embedded Rust KUnit suite, QEMU boot evidence, and byte-exact reconstruction.

## Stage 2: clean-tree compilation and runtime validation

Final validation used a clean rolling post-0138 reconstruction plus only patch `0139-mldsa-rust.patch`; it did not use the incrementally dirty experimental object tree as final evidence.

Clean-tree build:

- source tree: Devin-cloud `/home/ubuntu/mldsa-clean-tree-0139`
- build directory: Devin-cloud `/home/ubuntu/mldsa-clean-build-0139`
- result: `Kernel: arch/x86/boot/bzImage is ready (#1)`
- errors: 0
- warnings: 0
- Rust warnings: 0
- bindgen warnings: 0
- raw build log sha256 before compression: `ec7a47c8b0acfabdf15fb24c8cfd9181fce32059c7f186ec55e35a6a776536bc`

Relevant validation config:

- `CONFIG_RUST=y`
- `CONFIG_KUNIT=y`
- `CONFIG_CRYPTO_MLDSA=y`
- `CONFIG_CRYPTO_LIB_MLDSA=y`
- `CONFIG_CRYPTO_LIB_MLDSA_KUNIT_TEST=y`
- `CONFIG_CRYPTO_LIB_SHA3=y`
- `CONFIG_CRYPTO_LIB_SHA3_KUNIT_TEST=y`
- `CONFIG_CRYPTO_LIB_BENCHMARK_VISIBLE=y`
- `CONFIG_CRYPTO_LIB_BENCHMARK` unset, so the three upstream benchmark cases skip before executing benchmark iterations

Clean image/object hashes:

- bzImage size 1,864,704 bytes; sha256 `95e78ea5f8d3641e76ee7a73695dee35c14841027622c6acfaabb5ce88d8befa`
- vmlinux sha256 `c370016d31b8726583044ffe37ebeb92ac49d50f5f5d4174957ffc3d5cbca4d9`
- `lib/crypto/mldsa_rust.o` size 18,760 bytes; sha256 `80946436c2d354f7de5f1b501ba7db74975ed44670e5bea756aebdb3916c906f`
- upstream-validation object `lib/crypto/tests/mldsa_kunit.o` sha256 `54423ac086b028e6f6e5f6127af0ce1781c8f16a5dde0f03d780ebff75557cc8`

Clean QEMU/KUnit log: `qemu-mldsa.log`

Required markers and totals:

- `INITRAMFS_ALIVE` reached exactly once
- `INITRAMFS_TESTS_COMPLETE` reached exactly once
- top-level KUnit suites: 113
- aggregate KUnit totals: pass 682, fail 0, skip 14, total 696
- zero `not ok` lines
- zero positive matches for kernel panic, `BUG:`, `Oops`, `WARNING:`, `Call Trace`, `RIP:`, or general-protection failure text
- QEMU audit accepted the expected timeout result after the kernel halted: script rc 0, qemu rc 124

ML-DSA-specific results:

- upstream `mldsa`: pass 5, fail 0, skip 3, total 8
  - `test_mldsa44` passed
  - `test_mldsa65` passed
  - `test_mldsa87` passed
  - `test_mldsa_use_hint` passed
  - `test_mldsa_invalid_alg` passed
  - `benchmark_mldsa44`, `benchmark_mldsa65`, and `benchmark_mldsa87` skipped because benchmarking was not enabled
- embedded `mldsa_rust`: pass 4, fail 0, skip 0, total 4

The upstream suite is substantial runtime evidence: it includes fixed valid vectors, malformed signature/public-key lengths, z-vector boundary rejection, malformed hint-vector rejection, randomized bit mutation of signature/message/public key with restoration, exhaustive `use_hint` comparison over both gamma2 values and all `r in [0,Q)`, and invalid-algorithm checks.

## Export/object matrix

`exports.txt` records the clean-tree result:

- `lib/crypto/mldsa_rust.o` present
- upstream `lib/crypto/mldsa.o` absent
- `mldsa_verify` present exactly once in `Module.symvers` as `EXPORT_SYMBOL_GPL`
- `mldsa_use_hint` present exactly once in `Module.symvers` as plain `EXPORT_SYMBOL` in namespace `EXPORTED_FOR_KUNIT_TESTING`
- both functions defined in `vmlinux`
- no unexpected ML-DSA export

This exactly matches the upstream surface: `mldsa_verify` is GPL-exported, while `mldsa_use_hint` exists only for the KUnit configuration through `EXPORT_SYMBOL_IF_KUNIT`.

## Patch and reconstruction evidence

Integration patch: `kernel-integration/linux-7.3.7/0139-mldsa-rust.patch`

Final patch metadata:

- patch sha256: `610abe19b7e6051124b15d86491f94ae4886f29cdca0bb96bd56b9e9be1f96e5`
- patch size: 61,459 bytes, 1,742 lines
- artifact bytes extracted from the patch hash exactly to the canonical artifact sha256 `f6c43e637c5b1de35ca5a73021c9b46a1748e3e8534af25e1d3d335600b4753c`

Patch/application evidence:

- ordinary post-0138 patch application: `PATCH_RC=0`
- post-application diff against the validated tree: zero bytes
- application log: `reconstruction-patch.log` (zero length because successful patch application was silent)
- rolling reconstruction diff: `rolling-reconstruction.diff` (zero bytes)
- rolling reconstruction summary: `rolling-reconstruction-summary.json`

Rolling reconstruction passed with:

- 110 patches
- 154/154 artifact rows verified
- 153 unique canonical artifacts copied
- 60/60 control files verified
- 151/151 deleted C sources verified
- 2/2 explicit decompressor-boundary files verified
- exactly the eight historical expected patch failures
- zero errors

The patch changes `libmldsa-y := mldsa.o` to `libmldsa-y := mldsa_rust.o`, deletes upstream `lib/crypto/mldsa.c`, adds the canonical Rust implementation, adds `<crypto/sha3.h>` to the generated-binding surface, and extends `rust/helpers/slab.c` with exact primitive `rust_helper_kmalloc(size, flags)`. That helper directly invokes upstream `kmalloc(size, flags)` so allocation-index/config behavior is not reimplemented or substituted. It is allocation-boundary infrastructure, not a C implementation of migrated ML-DSA logic.

## Residual scope explicitly not claimed

- `CONFIG_CRYPTO_FIPS` boot-time ML-DSA self-test and module-init behavior;
- migration of `crypto/mldsa.c` and crypto-API algorithm registration;
- migration of `include/crypto/mldsa.h`, `lib/crypto/fips-mldsa.h`, upstream ML-DSA test sources, or test-vector headers as inventory rows;
- architecture-specific acceleration;
- loadable-module behavior and module metadata parity;
- non-x86 or big-endian runtime validation;
- broad consumer/runtime stress beyond the upstream KUnit suite;
- allocation-failure injection, sanitizer coverage, randomized differential fuzzing, measured constant-time behavior, and performance parity.

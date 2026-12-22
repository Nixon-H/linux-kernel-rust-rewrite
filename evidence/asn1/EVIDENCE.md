# ASN.1 decoder/encoder migration evidence

## Scope and artifacts

Validated implementation rows:

- upstream sources: `lib/asn1_decoder.c` and `lib/asn1_encoder.c`
- canonical Rust artifacts: `kernel-rust/lib/asn1_decoder.c.rs` and `kernel-rust/lib/asn1_encoder.c.rs`
- integrated paths: `lib/asn1_decoder_rust.rs` and `lib/asn1_encoder_rust.rs`

Final artifact metadata:

- decoder: 33,217 bytes, 904 lines, sha256 `c4566b58f94c9fd1993ca28bfe79817936240053a7cfaf0906e2fb93dc068116`
- encoder: 25,789 bytes, 842 lines, sha256 `a3dd28c40b7a08ae70215a4192fe7953fb31ce7d008e11b7b7fe9cc9aec37d6e`

The validated decoder scope is the upstream Linux 7.3.7 BER decoder bytecode-machine interpreter in `lib/asn1_decoder.c`: opcode dispatch and exact opcode lengths, match/skip/action/jump/return/end opcodes, definite and indefinite lengths, construction stack behavior, EOC handling and cursor positions, optional-match semantics, action-callback ABI and error propagation, data-overrun/length/opcode error returns, and the GPL `asn1_ber_decoder` export.

The validated encoder scope is the upstream primitive encoder in `lib/asn1_encoder.c`: positive integer encoding, OID base-128 encoding including zero-digit behavior, BER length encoding, normal and in-place tag/sequence recode behavior, octet strings, booleans, exact error-pointer passthrough and negative errno ABI, warning side effects for contract violations, and the six GPL exports.

The generated `.asn1` compiler output and consumer machines are not migrated in this batch. They remain generated C data/bytecode consumers and are not fallback implementations of the decoder or encoder logic. ASN.1 public/bytecode headers also remain unclaimed inventory rows.

## Failure analysis and corrections

The first full probe build failed before validation with `No rule to make target 'lib/crypto/hash_info.o'`. Root-cause analysis showed that this was not experimental-tree drift: the canonical post-0140 reconstruction really did contain `obj-$(CONFIG_CRYPTO_HASH_INFO) += hash_info.o` even though patch 0112 had already deleted `lib/crypto/hash_info.c` and added `hash_info_rust.rs`. The minimal baseline configuration had not selected `CONFIG_CRYPTO_HASH_INFO`, so the reconstruction byte audit could pass while the broader ASN.1 consumer configuration exposed the missing rule. Patch 0141 corrects that control file to `hash_info_rust.o`. This is a control-file repair only; `hash_info` was already counted in its own batch and is not counted again here.

No post-runtime implementation defect required correction. Before runtime acceptance, independent audits did find and require correction of real draft defects:

- encoder errno inversion/double negation;
- encoder `u32` octet-string length truncation before bounds checking;
- encoder pointer arithmetic before `IS_ERR` passthrough checks;
- encoder checked-arithmetic panic risk where upstream relies on wrapping/truncation;
- incorrect encoder recode-test expectations;
- decoder reserved-opcode table-index panic before the upstream error path;
- decoder compile/import defects;
- missing decoder GPL export;
- decoder EOC error-cursor increment mismatches;
- fragile decoder action-pointer typing.

All of those were corrected in the final artifacts. Details and adjudication are in `audit-adjudication.md`.

The final integration deliberately adds `rust_helper_warn_message(bool cond, const char *message)` to existing `rust/helpers/bug.c`. It evaluates the real kernel `WARN(cond, "%s", message)` operation. This is primitive warning-boundary infrastructure, not ASN.1 logic. It preserves trigger/result behavior and message text; warning location metadata refers to the helper rather than the original upstream encoder line. That diagnostic-only limitation is documented in `audit-adjudication.md`.

## Stage 1: structural and independent review

Review evidence is in `audit/` and adjudicated in `audit-adjudication.md`.

Completed independent reviews:

- initial adversarial encoder audit: multiple blocker/major/minor findings, all corrected;
- initial adversarial decoder audit: multiple blocker/major/minor findings, all corrected;
- final encoder audit: **No findings**;
- final decoder audit: corrections verified; its single remaining claimed MAJOR was adjudicated as a false positive because upstream main-loop lines 270-272 really do use `int n = len - 0x80; if (unlikely(n > 2)) goto length_too_long;` — the looser `sizeof(len)-1` bound belongs only to `asn1_find_indefinite_length()`;
- final integration audit: **No findings** across exact artifact correspondence, ordinary object replacement, deletion/no-C-fallback state, bindings includes, warning helper, GPL exports, KUnit correctness, and documented safety boundaries.

The final integration audit questioned whether undefined ASN.1 symbols in relocatable `trusted_tpm2.o` meant a link failure. That was adjudicated as a category error: `U` references are normal in relocatable consumer objects; the completed vmlinux link plus `T` definitions for all seven implementation symbols is the final link evidence.

DeepSeek v4.1 Flash verification was attempted but OpenCode returned HTTP 429 monthly Go quota exhaustion with zero output. The failed call is recorded in `audit/provider-attempts.txt` and is not counted as evidence.

Deliberate safety boundaries are explicit and not hidden semantic changes: negative-length non-NULL recode input returns `-EINVAL` rather than reproducing upstream's huge-copy memory corruption; out-of-range machine opcodes return `-EBADMSG` rather than out-of-bounds C table access; NULL action entries return `-EBADMSG` rather than performing a NULL indirect call. These affect only inputs whose upstream behavior would be undefined or memory-corrupting.

## Stage 2: clean-tree compilation and runtime validation

Final validation used a clean post-0140 reconstructed source tree plus only patch `0141-asn1-rust.patch`.

Clean-tree build:

- source tree: Devin-cloud `/home/ubuntu/asn1-final-tree`
- build directory: Devin-cloud `/home/ubuntu/asn1-clean-build`
- result: `Kernel: arch/x86/boot/bzImage is ready (#1)`
- compiler warning diagnostics: 0
- compiler error diagnostics: 0
- Rust warnings: 0
- bindgen `WARN bindgen::codegen` lines: 0
- make errors: 0
- raw build log size/hash before compression: 28,398,206 bytes, sha256 `b1204dbc7d6732643b5123cc5787dee3c4120fdaa111145f9d4b9b49ffc4085e`
- scan details: `build-scan.txt`

Relevant effective validation config (`validation-config.txt`):

- `CONFIG_RUST=y`
- `CONFIG_RUST_OVERFLOW_CHECKS=y`
- `CONFIG_KUNIT=y` with autorun/default-enabled KUnit
- `CONFIG_ASN1=y`
- `CONFIG_ASN1_ENCODER=y`
- `CONFIG_KEYS=y`
- `CONFIG_TRUSTED_KEYS=y`
- `CONFIG_TRUSTED_KEYS_TPM=y`
- `CONFIG_TCG_TPM=y`
- `CONFIG_CRYPTO_RSA=y`
- `CONFIG_CRYPTO_MANAGER=y`
- `CONFIG_CRYPTO_MANAGER2=y`
- `CONFIG_CRYPTO_SELFTESTS=y`
- `CONFIG_CRYPTO_SELFTESTS_FULL=y`
- `CONFIG_CRYPTO_HASH_INFO=y`
- `CONFIG_ASYMMETRIC_KEY_TYPE` unset

Clean image/object hashes are in `file-hashes.txt`. Important values:

- bzImage size 2,130,944 bytes; sha256 `4c90255f27d7ec31ed1cbfed4d425d052f4147467c3c0d690045cfa2cccdd976`
- vmlinux size 17,172,176 bytes; sha256 `e9baad206137c2f47f88c07c1dc56117b8917e1b71dde99c7a5a8ae3623e0f99`
- `lib/asn1_decoder_rust.o` size 42,088 bytes; sha256 `0671707981a6cbb991dcba2f435c82feae7a1c359c3ee1442e44d1d689235a14`
- `lib/asn1_encoder_rust.o` size 93,352 bytes; sha256 `df40f28609e140c2998fcf00bd19099282efd8609a9c0ca38f3110f9f6b28ce3`

Clean QEMU/KUnit log: `qemu-asn1.log`

Required markers and totals:

- `INITRAMFS_ALIVE` reached
- `INITRAMFS_TESTS_COMPLETE` reached
- top-level KUnit suites: 139
- aggregate KUnit totals: pass 796, fail 0, skip 14, total 810
- zero `not ok` lines
- zero positive matches for kernel panic, `BUG:`, `Oops`, `WARNING:`, `Call Trace`, `RIP:`, or general-protection failure text
- QEMU audit accepted the expected timeout result after the kernel halted: qemu rc 124

ASN.1-specific embedded KUnit results:

- `asn1_decoder_rust`: pass 5, fail 0, skip 0, total 5
- `asn1_encoder_rust`: pass 7, fail 0, skip 0, total 7

Decoder tests cover primitive match/action arguments, callback error propagation, definite sequence end-action semantics, indefinite sequence EOC handling, optional skip for absent/mismatched elements, and truncated-data `-EBADMSG` behavior using hand-built bytecode machines.

Encoder tests cover positive integer encodings including maximum-size and short-buffer behavior, OID encodings including a zero base-128 digit, octet-string length boundaries at 128/256, normal and in-place tag recode, sequence composition/recode with nested boolean/octet content, boolean encodings, and error-pointer passthrough.

## Consumer and crypto-selftest reasoning

Decoder runtime evidence is stronger than isolated synthetic KUnit alone, but the precise scope must not be overstated:

1. `CONFIG_CRYPTO_RSA=y` builds `crypto/rsa.o`, `crypto/rsa_helper.o`, and the generated `crypto/rsapubkey.asn1.o`/`crypto/rsaprivkey.asn1.o` decoder machines.
2. `rsa_helper.o` has the expected pre-link undefined reference to `asn1_ber_decoder`; final vmlinux defines the Rust implementation and the built-in link completes.
3. Upstream RSA `setkey` paths parse BER-encoded public/private keys through these generated machines. The upstream testmgr table has an `rsa` entry using `alg_test_akcipher` and `rsa_tv_template`.
4. The boot log positively contains `alg: full crypto tests enabled.  This is intended for developer use only.` Non-FIPS successful selftests are silent; failures produce mandatory crypto/testmgr diagnostics and warning patterns. The complete QEMU log has no RSA/crypto selftest failure line and no warning/bad-pattern match.
5. This is evidence that the enabled deterministic RSA crypto-API selftest path, including BER key decoding through real generated machines, completed without failure diagnostics. It is not claimed as broad malformed-input fuzzing, X.509/PKCS consumer validation, or stress coverage.

Encoder consumer-link evidence is narrower: `trusted_tpm2.o` has pre-link undefined references to all six encoder functions and to the decoder, and final vmlinux links/defines them. No trusted-key/TPM runtime operation is claimed because the QEMU configuration does not perform a real TPM trusted-key workload. Runtime encoder behavior is therefore primarily proven by the direct embedded KUnit vectors and recode tests.

`CONFIG_ASYMMETRIC_KEY_TYPE` is unset, so X.509/PKCS7/PKCS8/MSCode/ECDSA/ECRSA consumer objects are not built in this validation configuration and are not claimed.

## Export/object matrix

`exports.txt` records the clean-tree result:

- upstream `lib/asn1_decoder.o` absent;
- upstream `lib/asn1_encoder.o` absent;
- upstream `lib/crypto/hash_info.o` absent;
- `lib/asn1_decoder_rust.o` present;
- `lib/asn1_encoder_rust.o` present;
- `lib/crypto/hash_info_rust.o` present;
- consumer/generated objects `crypto/rsa.o`, `crypto/rsa_helper.o`, `crypto/rsapubkey.asn1.o`, `crypto/rsaprivkey.asn1.o`, and `security/keys/trusted-keys/trusted_tpm2.o` present.

Exactly these seven ASN.1 implementation symbols appear once each in `Module.symvers`, all `EXPORT_SYMBOL_GPL` and defined in `vmlinux`:

- `asn1_ber_decoder`
- `asn1_encode_integer`
- `asn1_encode_oid`
- `asn1_encode_tag`
- `asn1_encode_octet_string`
- `asn1_encode_sequence`
- `asn1_encode_boolean`

This exactly matches the upstream implementation export surface. `rust_helper_warn_message` is also GPL-exported once by the normal Rust helper mechanism; it is boundary infrastructure rather than ASN.1 logic. `Module.symvers` also contains one generated Rust bindings type-support entry for `asn1_decoder::Default::default`, part of the pre-existing bindings type-support noise (1713 such `Default::default` entries in this build), not an additional ASN.1 implementation API.

## Patch and reconstruction evidence

Integration patch: `kernel-integration/linux-7.3.7/0141-asn1-rust.patch`

Final patch metadata:

- patch sha256: `665880eb17897cdff251627ac55a3a20bedb759b53e195dc5bf13f5bf1972646`
- patch size: 87,332 bytes
- patch dry-run/application against the exact post-0140 tree: clean, `PATCH_RC=0`

The patch makes exactly the intended integration changes:

- replaces `asn1_decoder.o` with `asn1_decoder_rust.o` and `asn1_encoder.o` with `asn1_encoder_rust.o` in `lib/Makefile`;
- repairs `CONFIG_CRYPTO_HASH_INFO` linkage from nonexistent `hash_info.o` to `hash_info_rust.o` in `lib/crypto/Makefile`;
- deletes upstream `lib/asn1_decoder.c` and `lib/asn1_encoder.c`;
- adds integrated `lib/asn1_decoder_rust.rs` and `lib/asn1_encoder_rust.rs`, byte-identical to their canonical artifacts;
- adds the three ASN.1 decoder/encoder/bytecode includes to `rust/bindings/bindings_helper.h`;
- appends only the exact primitive `rust_helper_warn_message` boundary helper to existing `rust/helpers/bug.c`; no `rust/helpers/helpers.c` change is needed because upstream already includes `bug.c`.

Rolling reconstruction evidence:

- summary: `rolling-reconstruction-summary.json`
- patch-series log: `reconstruction-patch.log`
- zero-byte tree diff: `rolling-reconstruction.diff`

Rolling reconstruction passed with:

- status `PASS`, zero errors;
- 112 patches;
- 157/157 artifact rows verified;
- 156 unique canonical artifacts copied;
- 62/62 control files verified;
- 154/154 deleted C sources verified;
- 2/2 explicit decompressor-boundary files verified;
- exactly the eight historical expected patch failures, none introduced by patch 0141;
- patch 0141 itself applying cleanly with `PATCH_RC=0` and no reject;
- a zero-byte recursive diff between `/home/ubuntu/reconstruct-0141` and the validated `/home/ubuntu/asn1-final-tree`.

## Residual scope explicitly not claimed

- trusted-key/TPM runtime encoder execution;
- X.509/PKCS7/PKCS8/MSCode/asymmetric-key consumer validation (`CONFIG_ASYMMETRIC_KEY_TYPE` is unset);
- migration of generated `.asn1` bytecode consumers, ASN.1 headers, or consumers such as RSA/X.509/trusted keys;
- loadable-module behavior and module metadata parity;
- non-x86, 32-bit, or big-endian validation;
- broad malformed-input fuzzing, external differential testing, fault injection, sanitizer coverage, or adversarial bytecode/machine mutation testing;
- exact warning file/line diagnostic metadata for the narrow warning helper;
- broad downstream consumer stress and performance parity.

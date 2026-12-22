# DES independent-review adjudication

Audited artifact: `kernel-rust/lib/crypto/des.c.rs`

SHA-256: `adc90644ae219b15313dc7e6c589f0bffdb800df55f5ad5939f70f93802a7d5a`

## Review inputs

- Manual/mechanical table audit: PASS. All entries of `PC1[256]`, `RS[256]`, `PC2[1024]`, and `S1..S8[64]` were reparsed from the final artifact and compared byte-for-byte against Linux 7.3.7 `lib/crypto/des.c`.
- Independent key-schedule audit (`audit/iceman-keyschedule-audit.md`): no blocker or major implementation defect.
- Independent cipher/ABI audit (`audit/iceman-cipher-abi-audit.md`): no blocker or major implementation defect.
- Independent final integration audit (`audit/iceman-final-integration-audit.md`): no findings. It verified the exact Makefile composite replacement, deletion/no-C-fallback state, bindings placement, FIPS helper naming/semantics, helpers inclusion, and exact six GPL exports.
- Independent evidence-consistency audit (`audit/iceman-evidence-consistency-audit.md`): no findings. It checked the quantitative evidence package and confirmed that the crypto selftest wording does not overclaim skcipher fuzz, AF_ALG, procfs, or a positive success line.
- DeepSeek whole-file verification was attempted but produced no review evidence because OpenCode Go returned HTTP 429 monthly-quota exhaustion. A failed provider call is recorded here and is not treated as approval.
- OpenRouter `stealth/tinsel-alpha` was previously attempted and returned HTTP 404 because that model is no longer served; it is likewise not evidence.

## Findings and disposition

1. **Unsigned-long-to-u32 narrowing in key expansion** — disposition: valid intentional Rust representation narrowing, not a behavioral defect. All intermediate key-schedule values fit in 32 bits and upstream passes them through `rol32`, whose result is 32-bit. Both independent audits specifically reviewed this and found no behavioral mismatch. The validated x86-64 configuration uses the same behavior.
2. **Round-key cursor final out-of-range advancement** — disposition: correctly transcribed with `wrapping_offset`. The cursor is advanced in the same positions as C but the never-dereferenced final out-of-range cursor is not allowed to become Rust UB. This preserves behavior while avoiding Rust undefined behavior.
3. **Bounds-checked table indexing** — disposition: correct. Input indices are even and bounded by construction (`<= 0xfe` for key-expansion tables and 6-bit S-box indices), so checked indexing cannot panic in correct operation. No semantic mismatch was found.
4. **`TDES_CT2` vector pairing** — disposition: implementation correct. `TDES_CT2 = AB8FD3CD90DF5F66` is paired in the test with plaintext `"Now is t"` (`4e6f772069732074`), not `"The quick"`. The audits noted only test-comment clarity risk; no functional defect exists and the exact plaintext/ciphertext pairing is explicit at the call site. No source change was made for this minor documentation observation because it is not misleading in the final call-site context and any byte change would invalidate validated artifact identity without changing behavior.
5. **FIPS helper binding** — initial integration risk identified during implementation review: returning the object-like macro/global `fips_enabled` directly could conflict with bindgen/helper naming. Root cause fixed before validation by adding `rust/helpers/fips.c`, exposing `rust_helper_crypto_fips_enabled`, and calling `bindings::crypto_fips_enabled()` in Rust. The final integration audit found this wiring correct.
6. **Errno sign handling** — verified correct. `EINVAL` and `ENOKEY` are negated exactly once in the Rust constants; no double-negative return path exists.
7. **`des3_ede_verify_key` goto structure** — verified equivalent. The `bad` flag preserves the upstream short-circuit behavior: once the first repeated-key comparison fails, the second comparison is skipped. `key_len` remains unused exactly as upstream.
8. **3DES middle-round ordering and key direction** — verified against upstream. Encryption walks forward through the schedule; decryption starts at the end and retreats. The 3DES EDE construction uses `des_ekey(k1)`, `dkey(k2)`, and `des_ekey(k3)` and preserves the upstream middle-section round-pair ordering.
9. **In-place operation** — verified. All input bytes are read before output writes, preserving upstream overlapping-input/output behavior.
10. **ABI/layout** — verified. `des_ctx` and `des3_ede_ctx` use exact C names, `#[repr(C)]`, exact expansion-key layout, and compile-time size assertions (32/96 words). The six exported symbols are exactly the upstream GPL exports.
11. **Subagent implementation-report test-count discrepancy** — disposition: documentation artifact only. An implementation progress report said 11 tests, while the final artifact/object/boot log contain and execute 12 tests. The object and QEMU evidence are authoritative.

## Residual scope limitations

- `crypto/des_generic.c` remains upstream C as the crypto-API wrapper/consumer; it is outside this file-level migration scope and is not a fallback implementation of `lib/crypto/des.c`.
- `CONFIG_CRYPTO_FIPS` is unset in the validation configuration. FIPS-dependent repeated-key branches are implemented exactly and source-reviewed, but only the non-FIPS runtime branch is exercised.
- `CONFIG_CRYPTO_SELFTESTS_FULL=y` was enabled in the effective validation config. Because DES/3DES register as legacy `CRYPTO_ALG_TYPE_CIPHER` algorithms, upstream `alg_test` selects the ECB-named vector suites but invokes `alg_test_cipher` on the raw cipher interface. The DES-specific crypto-API evidence is therefore the deterministic template vectors in both directions; the skcipher slow randomized/fuzz path is not applicable to these raw cipher registrations.
- Successful non-FIPS crypto selftests are silent. Their pass is inferred from the synchronous late-init test path plus the absence of the mandatory `alg:` warning/WARN failure output, not from a positive success line. The boot log does contain the positive global line `alg: full crypto tests enabled`, proving the full-test configuration was active.

No unresolved blocker or major audit finding remains for the validated artifact.

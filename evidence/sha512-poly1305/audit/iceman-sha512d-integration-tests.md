## Scope
Integration metadata / FIPS+arch init scope / export surface / embedded tests (Scope D). Review based only on the supplied C excerpt (lines 409-440), the stated export grep evidence, and the supplied Rust file-scope comments/tests.

## Evidence-backed findings

### [MAJOR] FIPS self-test and arch-init/module registration omitted (integration/compliance behavior gap; not an output-correctness defect)
- **Upstream evidence:** `sha512_mod_init()` is compiled when `sha512_mod_init_arch` is defined or `CONFIG_CRYPTO_FIPS` is set (C 409-410). It calls `sha512_mod_init_arch()` when available (C 413-415), and when `fips_enabled` it computes HMAC-SHA512 over `fips_test_{key,data}` and `panic("sha512: FIPS self-test failed\n")` on mismatch (C 416-431). It registers `subsys_initcall(sha512_mod_init)` and `module_exit(sha512_mod_exit)` (C 434-439).
- **Rust evidence:** File comment states "Generic software implementation only. Architecture-accelerated `sha512_blocks` is not claimed or wired here. Module init/exit FIPS self-test hook from the C file is omitted..." (Rust header comment). No `subsys_initcall`/module init/exit/FIPS self-test code is present in the supplied region.
- **Impact:** Relative to upstream configurations where the C init runs, Rust omits the arch init hook and the mandatory FIPS known-answer self-test/panic behavior. This does **not** evidence incorrect SHA-512/384/HMAC digest outputs, but it is a concrete integration/compliance behavioral divergence.
- **Uncertainty:** The excerpt does not prove the target "integrated-object configuration" never builds with `CONFIG_CRYPTO_FIPS` or an arch init hook; therefore equivalence for those configurations cannot be verified.

### [MAJOR] Export-surface equivalence not verifiable from supplied excerpt
- **Upstream evidence:** "all 18 SHA/HMAC symbols use EXPORT_SYMBOL_GPL" (provided grep evidence).
- **Rust evidence:** Comment says `/* ... exports are implemented earlier ... */`, but no export annotations/definitions are shown.
- **Impact:** Cannot verify that all 18 upstream symbols are exported, that names/linkage match the C ABI expectations, or that exports are GPL-only (`EXPORT_SYMBOL_GPL`-equivalent). Missing/incorrect export scope would be an integration defect, but no concrete mismatch is evidenced by the shown text.
- **Uncertainty:** Unverifiable from excerpt; source not provided.

### [MINOR] Module metadata macros not evidenced
- **Upstream evidence:** `MODULE_DESCRIPTION(...)` and `MODULE_LICENSE("GPL")` (C 441-442).
- **Rust evidence:** SPDX is `GPL-2.0-or-later` and a description comment exists; no `module!`/`MODULE_LICENSE`/`MODULE_DESCRIPTION` equivalent is shown.
- **Impact:** Likely benign for an integrated-object build, but unlike the init/exit omission this divergence is not explicitly documented. License/surface metadata equivalence for module builds is not verifiable.
- **Uncertainty:** Target build form not proven.

### [MINOR] One HMAC incremental test uses a self-derived oracle (weak oracle)
- **Rust evidence:** `hmac_sha512_prepared_key_incremental` computes `expected` by calling `hmac_sha512_usingrawkey(...)` from the same implementation, then compares prepared-key/init/update/final output to it (test body shown).
- **Impact:** This is a consistency check, not an independent oracle for correctness. It still exercises prepare/init/update/final/memzero_explicit paths; corruption shared by both paths could go undetected. Other HMAC tests do use fixed RFC/known vectors (`hmac_sha512_rfc4231_case1`, `hmac_sha384_rfc4231_case1`, long-key fixed-constant tests), reducing but not eliminating this concern.

### [MINOR] Test coverage gaps for SHA-384/HMAC-SHA384 incremental API paths
- **Rust evidence:** Tests include SHA-512 empty/abc, SHA-384 abc one-shot, SHA-512 long-vector incremental, SHA-512 multi-block incremental, HMAC-SHA512/384 RFC case 1, HMAC-SHA512 prepared-key incremental, and HMAC-SHA512/384 long-key+multi-block fixed vectors.
- **Impact/Gap:** No direct `sha384_init/update/final` incremental test and no `hmac_sha384_preparekey/init/update/final` incremental test are shown. Multi-block and long-key cases are otherwise covered. This is a coverage limitation, not evidence of wrong output.

## Documented scope (not output-correctness defects)
- **Generic-only / no arch dispatch:** Rust explicitly documents no architecture-accelerated `sha512_blocks` wiring. This is performance/architecture-scope, not a digest-output correctness defect for the generic software implementation. The upstream excerpt shown only contains arch init-hook invocation, not dispatch logic; full arch-dispatch parity cannot be assessed from this excerpt.
- **Omitted module init/exit hook:** Documented by Rust comment; treated above as an integration/compliance gap when FIPS/arch init is required, not as a hash/HMAC computation bug.

## Not verifiable from supplied excerpt
- Actual Rust export annotations for all 18 symbols (GPL-only status, symbol names, completeness).
- Presence/absence of module metadata macros in the full Rust translation.
- Target kernel configuration guaranteeing no FIPS/arch-init requirement.
- Correctness of hidden dependencies outside this region (e.g., `sha512_*`/`hmac_*` function bodies, context layouts, `memzero_explicit` semantics).

## Verdict
**REJECT (scoped)** — No concrete output-correctness defect is evidenced in the supplied test/oracle data, and the generic-only omission is documented. However, for this integration scope the audit cannot confirm GPL export-surface parity (exports not shown) and the Rust omits upstream FIPS self-test/arch-init/module registration behavior that is required under the upstream conditional configuration.
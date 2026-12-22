# GF128MUL audit adjudication

## Review artifacts

- `audit/initial-iceman-audit.md`: first independent source review of the raw draft.
- `audit/corrected-iceman-audit.md`: independent Iceman review of the corrected implementation before the final two test-constant corrections.
- `audit/final-readonly-review.md`: separate final read-only adversarial review of the exact post-correction artifact.

## Findings accepted and corrected before validation

The initial review did not find an arithmetic, endianness, control-flow, ABI, allocation-cleanup, or export-surface mismatch. It did identify review-required corrections/confirmations around null-handling documentation, exact export/binding/KUnit forms, and provenance-sensitive pointer style. Those issues were addressed or positively resolved against the target tree before object compilation.

The corrected Iceman review returned **ACCEPT WITH MINOR ISSUES**. Its residual concerns were:

1. hardcoded oracle constants had not been independently recomputed by that reviewer;
2. the inherited non-contractual `r == b` aliasing caveat for `gf128mul_lle` was not explicit;
3. binding semantics were assumed rather than executed;
4. manual pointer alignment was provenance-sensitive, although within the backing stack array and matching the C `PTR_ALIGN` intent.

The binding concern was subsequently resolved positively by successful compilation/linkage against the real generated binding surface, including `rust_helper_kzalloc`, `kfree_sensitive`, and `GFP_KERNEL`. The aliasing caveat is inherited upstream non-contractual behavior and is not a migration regression. The alignment pattern is retained because it is the direct Rust expression of the upstream C stack-table alignment strategy.

## Real QEMU failure and root cause

The first integrated QEMU run failed one embedded KUnit case:

- `reduction_tables_match_const_generators`
- failing assertion: `xda_be(0xff) == 0x7fff`

This was a real validation failure, not noise. The implementation logic itself was not changed. Root-cause analysis recomputed the constants directly:

- correct `xda_be(0xff)` is `0x7d7d`, not `0x7fff`;
- correct `xda_le(0xff)` is `0xbebe`, not `0xfffe`.

The two incorrect hand-written test expectations were corrected. The first failure log is retained as `qemu-first-failure.log`; no first-boot pass is claimed. The final artifact hash is therefore `ba25bdf3753cc632378f6b990a38fc0ebfa9f8d6dd8e2950b5b5d27ecdf27d42`, not the earlier corrected-draft hash.

This episode is also an audit-quality finding: the corrected Iceman review explicitly warned that it had not recomputed hardcoded constants, and it missed the two incorrect reduction-fold expectations. That limitation was not treated as fatal because runtime KUnit caught the error and the final review independently recomputed the constants.

## Oracle provenance

The hardcoded known-answer vectors are no longer untraceable constants. `host-oracle-harness.c` is the small harness compiled against the upstream C implementation in the Devin cloud environment; `host-oracle.txt` is its recorded output. The final review compared the embedded vectors against that output. The independent in-test schoolbook `bbe` reference provides additional implementation-independent algebraic coverage, including the high-bit case.

## Provider availability and independence limitations

DeepSeek v4.1 Flash was attempted only for verification, as directed, but OpenCode Go returned HTTP 429 monthly-quota exhaustion. OpenRouter `stealth/tinsel-alpha` was attempted only as an OpenRouter verification route, but OpenRouter returned HTTP 404 because the model is no longer served. A later Iceman final-audit request also could not complete because it used the same quota-exhausted OpenCode route. Those failed calls are not counted as review evidence.

Valid independent review evidence consists of the completed initial/corrected Iceman source audits plus the final separate read-only adversarial review. The final review is a separate process and recomputed constants/vector provenance, but it is not claimed to be an independent model provider. This is an assurance limitation. It is mitigated, not eliminated, by:

- warning/error-free clean-tree compilation;
- exact export/object inspection;
- QEMU/KUnit execution of the exact clean bzImage;
- host-oracle provenance;
- independent schoolbook reference coverage in KUnit;
- exact patch/reconstruction validation.

## Final adjudication

No unresolved BLOCKER or MAJOR implementation defect is known. Accepted residual scope limitations are documented in `EVIDENCE.md`: generic software implementation only; x86-64 Linux 7.3.7 built-in validation; no non-x86 or big-endian runtime claim; no measured constant-time/timing evidence; no sanitizer/fault-injection campaign; no randomized differential campaign; no broad consumer stress; no loadable-module validation; no performance parity claim.

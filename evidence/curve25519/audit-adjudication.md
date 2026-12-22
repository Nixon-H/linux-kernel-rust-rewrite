# Curve25519 audit adjudication

## Review inputs

- Initial independent wrapper review: `audit/initial-wrapper-review.md`
- Initial independent backend review: `audit/initial-backend-review.md`
- Final independent wrapper review of the corrected artifact: `audit/final-wrapper-review.md`
- Final independent backend review of the corrected artifact: `audit/final-backend-review.md`

The review jobs were independent of the implementation job. DeepSeek verification could not run because the OpenCode Go monthly quota returned HTTP 429, and the prior OpenRouter `stealth/tinsel-alpha` route returned HTTP 404/model unavailable. Those unavailable providers are not counted as evidence. Final independent verification therefore used separate adversarial Iceman swarm jobs; this substitution is a documented assurance limitation.

## Findings accepted as real and corrected before validation

1. The first wrapper draft used a bare `export_symbol!` macro that is not the kernel export facility used by this tree. This was a real compile/export defect. The final artifact uses `kernel::export_c_symbol!` for the two plain upstream exports.
2. The first wrapper draft reimplemented `crypto_memneq` as a local byte loop rather than preserving the upstream helper relationship. This was corrected by binding the existing exported `__crypto_memneq` implementation and reproducing the small static-inline nonzero-to-boolean wrapper exactly.
3. The first drafts were not valid under the tree's Rust 2024 `unsafe_op_in_unsafe_fn` lint. The final artifacts use explicit unsafe blocks. The backend transformation was mechanically reviewed: it inserted unsafe scopes, added crate documentation, removed an unused import/constant, and made two temporaries immutable without changing arithmetic or control flow.
4. Missing crate/public documentation warnings were corrected before the final warning-free build.

## Findings adjudicated as non-blocking or invalid

1. The initial wrapper review's uncertainty about `#[kunit_tests]`/`#[test]` wiring was not a defect: these are the established kernel-Rust KUnit macros used throughout the validated tree, and the final object and full kernel compiled warning-free.
2. `__must_check` and `unlikely()` are compile-time annotation/optimization hints with no ABI or output semantics. Their absence is a minor fidelity limitation, not a correctness blocker in this narrow batch.
3. The local volatile zeroization helper is the established pattern used by prior accepted crypto migrations in this repository. It is not byte-for-byte the kernel C helper implementation, but it performs volatile zero writes and a compiler fence at the same upstream zeroization points. This is documented rather than misrepresented as canonical `memzero_explicit` reuse.
4. Intermediate internal buffers that are not zeroized match upstream C behavior and are therefore not migration regressions.
5. The final wrapper's null-secret test does not prove that the output buffer remains untouched. Source inspection confirms the early return occurs before public-key generation, so this is a test coverage weakness rather than an implementation defect.
6. The basepoint consistency test is not an independent known-answer test. This is compensated in the validated scope by the upstream `curve25519` KUnit suite, which includes fixed RFC/Wycheproof vectors and basepoint consistency checks.

## Explicit scope adjudication

The upstream x86 wrapper normally includes the large BMI2/ADX Ever64 inline-assembly dispatch when `CONFIG_CRYPTO_LIB_CURVE25519_ARCH=y`. This batch deliberately migrates and validates only the generic software implementation. The following are explicit exclusions, not hidden completeness claims:

- x86 BMI2/ADX Ever64 inline-assembly fast path and static-branch dispatch;
- ARM/PPC or other architecture dispatch;
- module init/exit metadata behavior and architecture initialization;
- non-x86 builds and runtime validation;
- performance parity or acceleration parity;
- broad consumer stress, sanitizers/fault injection, and randomized differential testing.

The migration is counted only as a narrow generic software x86-64 built-in validation. It must not be represented as a complete port of architecture acceleration or full upstream performance behavior.

## Final verdicts

- Final wrapper review: ACCEPT WITH MINOR ISSUES within the documented scope.
- Final backend review: ACCEPT WITH MINOR ISSUES within the documented scope.

No remaining blocking arithmetic, endian, carry, ABI, export, aliasing, zeroization, or control-flow defect was identified in the final artifacts. Acceptance depends on the clean-tree build, upstream plus embedded QEMU/KUnit results, exact export matrix, byte-identical artifact/integrated copies, and zero-diff patch/reconstruction evidence recorded in `EVIDENCE.md`.

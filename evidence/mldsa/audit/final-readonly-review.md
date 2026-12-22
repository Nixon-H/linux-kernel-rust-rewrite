# Final independent read-only ML-DSA review

Artifact reviewed: the corrected `kernel-rust/lib/crypto/mldsa.c.rs` before the final fixed-workspace initialization delta.

Reviewed pre-delta artifact SHA256: `4062c18064f1a0cdef1b529679e0916cddd4df7cd37a860470c0b5e9ce559b7c`

The exact final artifact after that small delta is separately reviewed in `final-initialization-delta-review.md` and has SHA256 `f6c43e637c5b1de35ca5a73021c9b46a1748e3e8534af25e1d3d335600b4753c`.

## Verdict

ACCEPT WITH MINOR ISSUES

## Correction verification

The reviewer verified that all six erroneous error-return sites were corrected to return the already-negative constants directly. The resulting ABI-visible values are exactly `-EINVAL`, `-EBADMSG`, `-ENOMEM`, and `-EKEYREJECTED` as required by the upstream contract.

The dead `_r1_unused` declaration and the unnecessary nested `unsafe` block were removed. The final object compile produced zero Rust warnings.

## Allocation adjudication

The reviewer accepted the exact `rust_helper_kmalloc` helper as preferable to substituting `kmalloc_track_caller`. The helper compiles through the literal upstream `kmalloc(size, flags)` static-inline/macro path, preserving allocation-index/config behavior and avoiding invented caller attribution. It is allocation-boundary infrastructure, not a C implementation of migrated ML-DSA logic.

## Line-level surfaces re-verified

The final review re-verified:

- signed Montgomery multiplication and reduction;
- exact zeta table and NTT/inverse-NTT index discipline;
- inverse-NTT scaling and final coefficient fix-up;
- `decode_t1_elem`, `decode_z`, and `decode_hint_vector` bit layout, endianness, bounds, and malformed-input behavior;
- `sample_in_ball` and `rej_ntt_poly` SHAKE sequencing and rejection logic;
- `use_hint` special cases and exhaustive-input semantics;
- `encode_w1` packing and lengths;
- fixed workspace layout, variable-length `z`/`h` placement, union field ordering, and allocation size;
- sensitive-free cleanup on every early return;
- verification control flow and error precedence;
- GPL export of `mldsa_verify` and conditional plain namespaced export of `mldsa_use_hint` in `EXPORTED_FOR_KUNIT_TESTING`;
- arithmetic bounds under Rust overflow checking;
- embedded KUnit arithmetic expectations.

No blocker or major defect remained.

## Minor/residual items

- `size_of::<[u8; 64]>()` is correct but verbose.
- `__must_check` has no extern-C Rust analogue.
- Optional `CONFIG_CRYPTO_FIPS` self-test/module-init behavior, `crypto/mldsa.c` crypto-API wrapper migration, module metadata behavior, architecture acceleration, non-x86 validation, fault injection, broad consumer stress, constant-time measurement, and performance parity remain outside the validated scope.

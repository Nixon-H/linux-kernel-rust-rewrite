# Audit adjudication: sha512 / poly1305 batch

## Review provenance and substitution

Final independent review was performed by separate adversarial Iceman Contributor
swarm jobs with all upstream and Rust source inline. The jobs were independent
review processes: they did not implement the artifacts, did not use tools, and
reported source-backed findings by severity.

DeepSeek v4.1 Flash was retained for verification attempts per the project
model policy, but the available free/OpenCode route repeatedly returned
quota/empty-response failures earlier in this batch; a final minimal probe returned
OpenCode GoUsageLimitError status 429 with an empty body. Those attempts are not
counted as evidence. OpenRouter Tinsel was not used because the user restricted
OpenRouter use to Tinsel and the Tinsel stealth route was no longer available
in this environment. This substitution is a review-provenance limitation, not
hidden evidence.

## sha512 findings and disposition

The scoped reviews are in `audit/iceman-sha512-a-abi-compression.md`,
`audit/iceman-sha512b-update-final.md`, `audit/iceman-sha512c-hmac.md`, and
`audit/iceman-sha512d-integration-tests.md`.

Accepted/corrected before the final gate:

- The first draft hard-coded compression-context alignment and did not model
  the upstream `compress_ctx` union layout exactly. The final artifact uses a
  `#[repr(C)]` union, natural alignment, and compile-time size/offset/alignment
  assertions.
- The first draft omitted part of the 18-symbol export surface and did not
  cover SHA-384 as a first-class migration target. The final artifact implements
  and exports the complete upstream GPL matrix.
- Unaligned digest/length writes were corrected to byte-oriented unaligned
  stores rather than potentially misaligned typed writes.
- HMAC derived-key storage, long/short-key selection, ipad/opad compression,
  outer-final length encoding, and full-context zeroization were rechecked and
  corrected where needed.

Independent review outcome:

- ABI/constants/compression/message schedule: ACCEPT; no output-correctness
  defect found.
- init/update/final/one-shot logic: ACCEPT; one MINOR note that one-shot
  contexts are zero-initialized before init even though C leaves them
  uninitialized. This is harmless extra work, not a semantic output defect.
- HMAC logic: ACCEPT conditional on the type/helper definitions; those exact
  definitions were within the ABI/compression chunk and were separately
  accepted. No concrete HMAC output defect found.
- Integration/tests: REJECT as a strict unscoped drop-in because exports were
  not visible in that excerpt and because arch dispatch/init, FIPS self-test,
  and module metadata are omitted.

Adjudication of the integration rejection:

- The export-surface concern was an excerpt artifact, not a final-tree defect.
  `exports.txt` records exactly 18/18 upstream SHA/HMAC symbols, each exactly
  once and each GPL-only.
- Architecture acceleration is deliberately not claimed. The Rust object always
  uses the exact generic software implementation. This is an output-equivalent
  performance/architecture limitation, not a digest-correctness defect.
- `CONFIG_CRYPTO_FIPS` is unset in the validated built-in configuration, and
  both library composites are `=y`, not loadable modules. FIPS self-test/init
  and module metadata therefore remain explicitly outside the claimed narrow
  scope rather than falsely represented as migrated.
- The self-derived incremental HMAC oracle is not the sole oracle: fixed
  RFC/known vectors cover SHA-384/SHA-512/HMAC and the unchanged upstream
  `sha512` and `sha384` KUnit suites both pass against the Rust exports.

## poly1305 wrapper findings and disposition

The corrected-wrapper re-review is in
`audit/iceman-rereview-poly1305-wrapper.md`.

Accepted/corrected before the final gate:

- Hard-coded RSIZE/alignment assumptions were replaced with
  `CONFIG_CRYPTO_LIB_POLY1305_RSIZE`-dependent size calculations and natural C
  union alignment. Unsupported RSIZE values fail closed at compile time.
- The final-block exact-multiple case and whole-descriptor zeroization tests
  were added.
- Mutable overlapping union access was rechecked and the full descriptor is
  zeroized with volatile byte writes plus a compiler fence.

The re-review found no concrete generic output-correctness defect. It never-theless
returned REJECT as a strict unscoped drop-in because architecture dispatch/init
and module metadata remain omitted. That finding is adjudicated as a documented
scope limitation rather than an output-correctness defect:

- The validated configuration is built-in (`CONFIG_CRYPTO_LIB_POLY1305=y`),
  uses `CONFIG_CRYPTO_LIB_POLY1305_RSIZE=11`, and has `CONFIG_CRYPTO_FIPS`
  unset.
- The Rust wrapper intentionally calls the generic core implementation.
  Architecture dispatch/acceleration and init/metadata behavior are not claimed.
- The fail-closed RSIZE set `{1,2,9,11}` covers the scrutinized upstream core
  variants. A future novel RSIZE must be deliberately modeled rather than
  silently guessed.

## poly1305-donna64 backend findings and disposition

The backend review is in `audit/iceman-poly1305-donna64-backend.md` and returned
ACCEPT. It found no blocker/major defect in key clamping, limb extraction,
64x64-to-128 multiplication, carry propagation/lazy reduction, final reduction,
nonce handling, output packing, zero-block behavior, wrapping arithmetic, or the
three plain exports.

Residual MINOR notes are accepted as limitations:

- Embedded backend oracle coverage is narrow (RFC7539, fixed no-nonce oracle,
  zero-block no-op), but it is supplemented by the unchanged upstream
  `poly1305` KUnit suite and the `chacha20poly1305_rust` consumer suite, both
  passing against the linked Rust backend.
- Header inline helpers are not part of the migrated `.c` symbol surface and
  remain outside this file-level batch.
- Rust `u128` addition uses normal operators rather than wrapping operators.
  The algorithmic bound is far below 128 bits for valid inputs, so overflow is
  unreachable; this does not affect output correctness.

## Final adjudication

The batch is accepted only in the recorded narrow scope:

- exact generic software algorithm paths;
- x86-64 built-in validation configuration;
- exact export matrices and no upstream C implementation objects;
- upstream and embedded KUnit/runtime evidence recorded in `EVIDENCE.md`.

Not claimed: architecture-accelerated implementations or dispatch, FIPS/module
init behavior, module metadata equivalence, other RSIZE configurations, 32-bit
or non-x86 validation, broad consumer stress, sanitizer/fault-injection coverage,
or performance parity.

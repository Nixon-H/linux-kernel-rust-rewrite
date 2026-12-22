# Initial independent read-only ML-DSA review

Final artifact family reviewed: `kernel-rust/lib/crypto/mldsa.c.rs` before correction of the signed error returns.

## Verdict

REJECT

## Confirmed blocker

The errno constants were already negative:

- `EINVAL = -bindings::EINVAL`
- `EBADMSG = -bindings::EBADMSG`
- `ENOMEM = -bindings::ENOMEM`
- `EKEYREJECTED = -bindings::EKEYREJECTED`

but the return sites used `return -EINVAL`, `return -EBADMSG`, `return -ENOMEM`, and `return -EKEYREJECTED`. That double negation returned positive values for malformed input, allocation failure, invalid algorithm, and signature rejection. Callers using the normal kernel `err < 0` convention would have treated those failures as success. This was a genuine verification-bypass-class defect in the draft, not a style issue.

## Allocation concern raised

The reviewer initially reported that `bindings::kmalloc` was not expected to exist because upstream `kmalloc` is a static-inline/macro allocation primitive. That observation was correct for an unextended binding surface, but it did not apply to the actual integration design: the patch adds `rust_helper_kmalloc(size, flags)`, whose body directly invokes the real upstream `kmalloc(size, flags)` primitive. Kernel helper binding generation strips the `rust_helper_` prefix, so `bindings::kmalloc` is the exact primitive binding rather than a substituted allocation implementation.

## Surfaces independently checked with no divergence reported

The initial review independently checked the Montgomery multiplication, NTT and inverse-NTT indexing, zeta table structure, public-key and signature decoding, hint-vector validation, challenge sampling, rejection sampling, `use_hint`, `w1` encoding, workspace layout and union lifetimes, control flow, allocation cleanup, export names, and KUnit-test arithmetic. It found the cryptographic transcription otherwise careful and nearly line-exact.

## Minor findings

- dead `_r1_unused` declaration;
- one unnecessary nested `unsafe` block warning;
- optional FIPS self-test, crypto-API wrapper, module metadata, non-x86 validation, and performance parity were outside the claimed scope and had to remain explicitly unclaimed.

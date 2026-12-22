No findings.

Verified corrections present in this artifact:
- Errno polarity: `EINVAL` is negated once (`-(bindings::EINVAL as c_int)`) and passed through unchanged to `ERR_PTR`/returns; no double negation.
- Exports: all six C ABI entry points are exported via `kernel::export_c_symbol_gpl!`.
- Warning path: `warn_message()` routes the original formatted-warning condition/message through the C `WARN` helper, preserving the warning side effect.
- Recode/cursor behavior: tag/sequence recode move-back conditions match C (`tag: len > 0`, `sequence: len >= 0`), initial negative-length path uses dummy length encoding, and KUnit recode tests assert pointer/length/byte contents.
- Unsafe/pointer handling: raw dereferences/arithmetic are inside `unsafe` blocks; error-pointer passthrough is checked before `data.add(2)` in integer/OID paths.

Deliberate documented safety boundary (not a defect): `asn1_encode_tag`/`asn1_encode_sequence` reject `!string/!seq && len < 0` as `-EINVAL` instead of reproducing upstream C’s outside-contract negative-length `memcpy`/huge-copy memory corruption.

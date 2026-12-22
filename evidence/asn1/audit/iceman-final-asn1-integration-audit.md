## Deliberate safety boundaries (documented, not defects)

- `lib/asn1_encoder_rust.rs:417-428`, `:605-614`: recode-mode entry with a non-NULL payload and negative `len` is rejected with `-EINVAL` instead of reproducing upstream C's out-of-contract negative-to-`size_t` `memcpy` memory corruption. The code comments this as outside the documented upstream contract.
- `lib/asn1_decoder_rust.rs:304-316`: a machine opcode byte `>= ASN1_OP__NR` is rejected as a reserved opcode (`-EBADMSG`) instead of indexing the C length table out of bounds. The code comments this as avoiding C UB.
- `lib/asn1_decoder_rust.rs:486-493`, `:628-635`, `:658-665`: a NULL action-table entry is rejected with `-EBADMSG` instead of performing a C NULL indirect call. The code comments this as avoiding C UB.

These are documented in-source and preserve the decoder/encoder error-return ABI (`-EBADMSG` / `-EINVAL`/`ERR_PTR`); they do not silently change success-path semantics.

## Findings

No findings.

## Validation-note (not a source defect)

The supplied validation facts are insufficient/misleading as proof of final link/integration correctness: "clean x86-64 built-in kernel compilation completed" conflicts with "trusted_tpm2.o has undefined references to all six encoder symbols and the decoder". Undefined references are a link failure, so the stated "compilation completed" cannot establish that the exported Rust C symbols link for all configured in-tree users (especially `trusted_tpm2`). The separate fact that `rsapubkey/rsaprivkey` decoder machines link to `asn1_ber_decoder` only covers the decoder symbol in that path, not the six encoder symbols or the `trusted_tpm2` configuration.

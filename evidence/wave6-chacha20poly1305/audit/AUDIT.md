# Independent audit adjudication — Wave 6

Model: `stealth/tinsel-alpha` via OpenRouter, verify-only. Every claim was checked
against this tree's headers or the C source.

## Accepted

- **D1 — XChaCha decrypt wrapper left the derived subkey state on the stack.**
  True of the C code as well: C's `xchacha20poly1305_decrypt()` also skips
  `chacha_zeroize_state()`, while the non-XChaCha wrapper clears it. The Rust port now
  zeroizes `chacha_state` in `xchacha20poly1305_decrypt` after the helper returns, on
  success, tag mismatch and early-return paths. This is a deliberate hardening
  improvement over C with no observable I/O change; the build was repeated (#105) and
  the suite re-gated.
- **D3 — `WARN_ON` diagnostics are not emitted.** Accepted and already documented in
  `EVIDENCE.md`: the warning branches and return values are preserved, the diagnostic
  text is not.

## Rejected with header evidence

- **D2 — `usize` vs `unsigned int` lengths.** This tree's
  `include/crypto/chacha20poly1305.h` declares every length as `const size_t`
  (`chacha20poly1305_encrypt(..., const size_t src_len, ..., const size_t ad_len, ...)`
  and the same for all six functions). `usize` is the correct ABI mapping; the audit
  assumed a different header revision.
- **Poly1305 `RSIZE` uncertainty.** `include/crypto/poly1305.h` defines
  `opaque_r[CONFIG_CRYPTO_LIB_POLY1305_RSIZE]` as an array of `struct poly1305_key`
  (a 24-byte union of `u32 r[5]` and `u64 r64[3]`), not a flat `u32` array. With
  `CONFIG_CRYPTO_LIB_POLY1305_RSIZE=11` the union is 264 bytes and the descriptor is
  328 bytes, matching the compile-time asserts.

## Not independently evidenced here

- The sg in-place paths still have no runtime KUnit vector; the audit’s by-inspection
  agreement is recorded but is not execution evidence.
- Constant-time behaviour of the tag comparison is not formally proven.

## Residual risk

The audit is a model review, not a proof. The binding evidence for this wave remains the
warning-free build, the 4/4 KUnit suite, the six-symbol export matrix and the exact
reconstruction.

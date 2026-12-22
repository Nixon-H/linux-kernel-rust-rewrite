# SHA-3 audit adjudication

## Final verdict

The corrected `kernel-rust/lib/crypto/sha3.c.rs` is accepted within the narrow x86-64 generic-software scope recorded in `EVIDENCE.md`.

## Review history

1. A swarm implementation draft was produced but explicitly uncompiled and unvalidated.
2. `initial-draft-review.md` statically accepted that draft. That review correctly checked layout, permutation structure, exports, padding, and squeeze logic, but it incorrectly accepted the lane XOR expression as semantically equivalent.
3. Compile validation initially produced warnings only; those were corrected before acceptance.
4. Runtime QEMU/KUnit validation then failed multi-block and incremental cases. This demonstrated that static review alone was insufficient.
5. The failure was reproduced in the Devin cloud environment. The root cause was the same state word being read both by the compound assignment and by its right-hand side:

   ```rust
   (*state).words[idx] ^= u64::to_le(u64::from_le((*state).words[idx]) ^ w);
   ```

   On little-endian x86-64 this effectively replaced the state lane with the input lane for nonzero prior state. First-block cases passed only because the initial state was zero.
6. The expression was corrected to:

   ```rust
   (*state).words[idx] ^= u64::to_le(w);
   ```

   This preserves the little-endian encoded state representation while XORing input into the existing lane.
7. `final-corrected-review.md` independently reviewed the exact corrected artifact and returned `ACCEPT WITH MINOR ISSUES`. It found no concrete runtime or interoperability defect in the implemented generic path.
8. The corrected artifact was rebuilt with zero warnings/errors, booted in QEMU on the clean post-0135 baseline, passed upstream `sha3` 20/20 with one upstream skip and embedded `rust_sha3` 6/6, passed the exact export/object matrix, and reproduced byte-for-byte through patch reconstruction.

## Adjudicated findings

- Compound-XOR/state replacement defect: real blocker in the initial draft; fixed and runtime-verified.
- Initial audit false negative: real process failure; mitigated by mandatory runtime validation and final corrected-artifact review.
- Missing `WARN_ON_ONCE` diagnostic: accepted documented limitation; valid-use output semantics are unchanged, but misuse diagnostics diverge.
- Missing arch dispatch/FIPS/module init behavior: explicit scope exclusion, not silently claimed as complete integration.
- `target_pointer_width` versus `CONFIG_64BIT` inline heuristic: nonsemantic performance/stack-shape difference in the validated x86-64 scope.
- Optional test breadth gaps noted by the final review: not blockers because upstream SHA3 KUnit supplied broad known-answer, incremental, boundary, guarded-buffer, and interrupt-context coverage.

## Independence limitation

OpenRouter `stealth/tinsel-alpha` became unavailable during this batch, and the earlier DeepSeek/OpenCode quota remains unavailable. Final independent review therefore used a separate adversarial Iceman swarm job rather than a different-model verifier. This reduced review diversity is explicitly recorded; it is not represented as DeepSeek or Tinsel verification.

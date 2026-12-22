# Initial adversarial review: `mpi-pow.c.rs`

Date: 2026-12-22 UTC. The reviewed candidate was superseded by later test corrections and the final diagnostic-line correction; exact final acceptance evidence uses the post-correction artifact hash recorded in `final-independent-mpi-pow.md`.

## Verdict

PASS. The review found no definite transcription error, memory-safety regression relative to upstream, or test expectation mismatch in the implementation candidate.

## Important inherited upstream defect confirmed

The review explicitly re-examined `assign_rp` and confirmed a latent upstream memory-safety defect in `mpi_powm`: when `res->alloced < size` and `res` aliases an input, upstream resets `rp` back to the old `res->d` immediately before `mpi_assign_limb_space(res, size)`. That allocation helper can free `res->d` and then install the same dangling old pointer as the new allocation, leaking the newly allocated buffer and creating later double-free/use-after-free risk.

This is exact upstream behavior, not a migration regression. The Rust migration intentionally preserves it for strict semantic parity. The batch tests therefore use output objects with sufficient allocation capacity for aliasing cases, exercising the safe upstream copy-out alias branches rather than deliberately triggering the latent defective `assign_rp` growth path.

## Detailed correspondence checks

- Marker/unwind allocation discipline is transcribed, including allocation-order reverse cleanup.
- Signed `mpi_size_t` arithmetic uses wrapping operations where overflow-checked Rust would otherwise diverge from upstream `-fno-strict-overflow` C.
- Oversized-base reduction through the `bsize > msize` path is preserved.
- The exponent bit loop, including final `swap(rp, xp)` behavior, matches upstream control flow.
- Karatsuba/temporary-space handling delegates through the migrated `mpih-mul` implementation and preserves ownership/error propagation.
- Normalization/shift copy-back and the negative-result fixup are preserved.
- `EXPORT_SYMBOL_GPL(mpi_powm)` parity is present.
- `cond_resched` remains a close configuration approximation, not a perfectly upstream-identical macro expansion.

## Test corrections prompted by review/tracing

- `(-2)^3 mod 5` with an odd exponent produces limbs `[2]`, sign `0`.
- `(-2)^4 mod 5` with an even exponent produces limbs `[1]`, sign `1`; the latter is an upstream sign-propagation quirk because the corrective `negative_result` path only runs for odd exponents.
- Zero exponent, modulus-one, zero-modulus, aliasing, oversized-base, normalized multi-limb, and unnormalized multi-limb/Karatsuba cases were included.

This was an initial review. Acceptance required the later exact-final independent audit and runtime evidence.

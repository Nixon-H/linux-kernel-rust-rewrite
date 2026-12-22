# Final adversarial audit: `mpih-div.c.rs` / `mpih-mul.c.rs` vs upstream

## Verdict

No BLOCKER or MAJOR findings in the final exact artifacts. The translation is arithmetically faithful: limb computations, carry/borrow propagation, division-estimate correction loops, pointer movement, and Karatsuba context lifecycle match upstream for contract-valid inputs.

## Correctness confirmations

- `add_ssaaaa`, `sub_ddmmss`, `umul_ppmm`, `count_leading_zeros`, `__udiv_qrnnd_c`, and `UDIV_QRNND_PREINV` are exact generic-fallback transcriptions, including nested correction steps and output-over-input aliasing order.
- `mpihelp_divrem` preserves the dsize=1/dsize=2/default paths, rare-case corrections, borrow propagation, fractional-limb handling, decrement placement, and pointer movement.
- `mpihelp_divmod_1` and `mpihelp_mod_1` preserve all normalized, preinv, non-preinv, and zero-size paths required on this x86-64 configuration.
- `mpih-mul` preserves basecase multiplication/squaring, recursive odd/even Karatsuba behavior, temporary-space sizing/reallocation, allocation-error propagation, context-list release order, and upstream statement ordering.
- Contract-reachable signed `mpi_size_t` arithmetic is explicit wrapping arithmetic. No valid-input overflow-check panic was identified.
- The corrected `prod_endp` construction is computed before the small-size branch and uses wrapping arithmetic; no remaining blocker/major exists in that correction.
- Upstream non-static symbols have correct unmangled C ABI visibility; private upstream helpers remain private. `karatsuba_ctx` is `repr(C)` and layout-compatible.

## Findings accepted as limitations

- The conditional `longlong_rust.rs` include concern is resolved: patch 0133 installs canonical `longlong.h.rs` under exactly that integrated filename, and the final clean rebuild compiled all three objects.
- Out-of-contract zero or unnormalized divisors can panic through Rust checked division rather than reproduce the exact CPU trap mechanism of invalid C execution. Both are non-continuing failure behavior outside the valid API contract.
- `mpihelp_add_1` defensively returns for invalid nonpositive size inputs where upstream C would continue undefined out-of-bounds behavior. Valid call sites pass positive sizes.
- `mpn_copy` uses `copy_nonoverlapping`, which is stricter than C's forward-copy overlap tolerance. Audited valid call sites are non-overlapping.
- `core::mem::zeroed()` is acceptable only because the current Karatsuba context is a plain pointer/integer POD; future layout changes require re-review.
- KUnit does not directly exercise allocation-failure paths, `mpihelp_divrem` case 2 with `qextra != 0`, or the zero-length fractional-limb branch.
- Suite naming is inconsistent (`mpi_mpih_div` versus `rust_mpi_mpih_mul`), cosmetic only.

## Acceptance statement

Acceptable with documented limitations. The final build and QEMU run in the parent evidence directory supply the compilation/runtime evidence that this read-only audit could not supply. No action items remain for the exact final artifact set beyond the explicitly recorded residual-risk items.

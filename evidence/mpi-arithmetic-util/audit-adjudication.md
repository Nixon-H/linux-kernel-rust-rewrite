# MPI arithmetic/util audit adjudication

Two independent read-only review passes inspected the exact migration candidates against the Linux 7.3.7 C sources. A final re-audit inspected the exact corrected bytes recorded in `SHA256SUMS.txt`.

## Findings accepted and corrected

1. **Negative tail-copy counts in add/sub helpers (MAJOR before correction).** The first draft cast `(s1_size - 1)` to `usize` in eight handwritten copy loops. For malformed negative sizes this became a huge positive iteration count. The final implementation uses signed `c_int` loop counters, preserving upstream signed-loop semantics and avoiding the huge conversion.
2. **Signed `s2_size` pointer offsets in add helpers (MINOR before correction).** The first draft cast `s2_size` to `usize` before pointer arithmetic. The final implementation uses signed `.offset(s2_size as isize)`, matching upstream pointer arithmetic for the valid-object contract.
3. **Negative `mpi_copy` limb count conversion (NIT before correction).** The final implementation computes a nonnegative `copy_limbs` count, so malformed negative `nlimbs` performs zero copy iterations rather than wrapping to a huge `usize` bound.
4. **Unsigned zero-fill indices in `mpi_set_bit` (corrected before final review).** The final implementation uses `c_uint` indices matching the upstream unsigned loop rather than signed indices that could write before the limb buffer for malformed negative counts.

## Findings dispositioned as malformed-object hardening or non-defects

- In `mpi_test_bit`, `mpi_set_bit`, and `mpi_rshift`, some comparisons use signed MPI counts rather than reproducing upstream's implicit unsigned conversion. This differs only for malformed objects with negative `nlimbs`, outside the upstream valid-MPI representation contract. The Rust result is strictly more defined (early return/zeroing rather than out-of-bounds access). This is documented as hardening, not claimed as valid-input semantic divergence.
- `mpihelp_rshift` uses mutable raw-pointer types because the already-verified `generic_mpih-rshift` Rust implementation exposes that ABI. Mutability in the FFI type does not imply mutation of the source operand.
- Hard-coded `ENOMEM = -12` matches the established project style in several leaf migrations. No behavior difference was found.

## Final independent verdicts

- `mpi-add.c.rs` and `mpi-sub-ui.c.rs`: **CLEAN** after signed-loop and signed-offset remediation. No remaining blocker or major valid-input issue.
- `mpi-bit.c.rs`, `mpi-mul.c.rs`, and `mpiutil.c.rs`: **CLEAN** after the `mpi_copy` remediation. No remaining blocker or major valid-input issue.

The reviews verified valid-object limb arithmetic, carry/borrow propagation, sign polarity, normalization, resize ordering, aliasing paths, allocation/free ownership, error propagation, export polarity, and meaningful KUnit assertions. They did not claim sanitizer, randomized differential arithmetic, native-consumer, non-x86, 32-bit, or performance validation; those remain explicit scope limitations.

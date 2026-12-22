# Final adversarial audit: `mpi-div.c.rs` vs upstream `mpi-div.c`

## Verdict

No BLOCKER or MAJOR findings. The transcription is line-by-line faithful, including allocation-failure unwinding order, aliasing cases, sign propagation, and signed `mpi_size_t` wrapping semantics. Evidence is acceptable with documented limitations.

## Correctness confirmations

- `mpi_fdiv_r`: `divisor_sign` captured before the alias copy, `-ENOMEM` early return on `mpi_copy` failure, `mpi_free(temp_divisor)` on both the `mpi_tdiv_r`-error path and the tail, and sign-XOR condition ordering match upstream.
- `mpi_tdiv_qr`: read-pointers-after-resize ordering, single-limb division/modulo selection, marker allocation/unwind ordering, temporary copies, normalization, quotient sizing, and aliasing behavior match upstream.
- Signed arithmetic: contract-reachable `mpi_size_t` arithmetic uses explicit wrapping operations, matching C `int` arithmetic under `-fno-strict-overflow` while avoiding Rust overflow-check divergence.
- `longlong.h.rs`: the carry/borrow helpers, four-half-limb multiplication, `__udiv_qrnnd_c` recurrence, and `UDIV_QRNND_PREINV` correction chain match upstream.
- ABI: all three upstream non-static functions are exported as unmangled C ABI symbols; upstream has no `EXPORT_SYMBOL*` entries for them.
- KUnit oracle: the bit-serial division oracle is correct and the sign/alias tests are structurally valid.

## Findings accepted as limitations

- MINOR: canonical support filename is `longlong.h.rs`, while the integrated include is `longlong_rust.rs`. Patch 0133 installs exactly that integrated filename; compilation proves resolution, but the convention is documented.
- MINOR: invalid negative/zero-size inputs can produce Rust pointer/overflow failure modes different from upstream C's undefined machine-level behavior. Such inputs violate the MPI representation contract.
- MINOR: `debug_assert!(nlimbs >= 0)` is defensive hardening for malformed MPI objects in debug builds.
- MINOR coverage gaps: allocator-failure unwind paths, parts of the unnormalized overlap-copy branch, some divisor/numerator size interactions, and `quot == NULL` alias combinations are not directly oracle-covered.
- NIT: the extra `qsize > 0` guard is redundant for valid control flow but does not alter valid-input semantics.
- NIT: `(q1 << HALF_BITS) | q0` is a range-safe representation of the upstream high-half multiplication expression.

## Acceptance statement

Acceptable with documented limitations. Actual compilation and runtime execution were later proven by the final build and QEMU evidence in the parent directory; residual uncovered branches/failure paths are recorded rather than treated as verified.

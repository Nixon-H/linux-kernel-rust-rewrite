# Final independent post-correction audit: `mpi-pow.c.rs`

Date: 2026-12-22 UTC. Exact canonical sha256 verified by the parent agent: `497177a8a9384b2b049f9a752c47a023a8cdcb1426bd38143f257f306f3e8659`.

## Verdict

PASS. No remaining BLOCKER or MAJOR transcription, memory-safety regression, control-flow, arithmetic, export, or test-oracle defect was found relative to upstream `mpi-pow.c`.

## Key correspondence checks

- Control flow faithfully encodes the upstream early `EINVAL`, zero-exponent path, `enomem`/`leave` structure, oversized-base reduction, main exponent loop, final copy-back/reduction, and negative-result correction.
- Signed `mpi_size_t` and limb arithmetic use `wrapping_*` where upstream C can wrap under `-fno-strict-overflow`.
- Allocation marker fields and cleanup order match upstream.
- `MPN_COPY`, `MPN_NORMALIZE`, `mpihelp_sub_1`, and `mpihelp_sub` match the upstream inline-helper behavior.
- The duplicated `karatsuba_ctx` field order/types match upstream and the migrated `mpih-mul` layout.
- FFI signatures match upstream prototypes and local migrated helper implementations.
- `EXPORT_SYMBOL_GPL(mpi_powm)` parity is present.

## Line-number correction

The final diagnostic call is:

```rust
bindings::__might_resched(c"lib/crypto/mpi/mpi-pow.c".as_ptr().cast(), 242, 0);
```

Upstream calls `cond_resched()` at `mpi-pow.c:242`. The corrected `242` is therefore the exact upstream call-site line. This is semantics-neutral diagnostic metadata and resolves the earlier `217` mismatch without altering scheduler decisions, arithmetic, ownership, or control flow.

## Test-oracle check

`../oracle-verification.txt` independently recomputes both 16-limb Karatsuba-sized vectors using Python arbitrary-precision integers:

- little-endian 64-bit limbs;
- exponent 65537;
- unnormalized 1023-bit modulus;
- normalized 1024-bit modulus.

Both recorded oracle limb arrays match the embedded expected arrays exactly. They are independent mathematical oracles, though still not randomized differential tests against upstream C.

## Residual minors / limitations

1. The inherited upstream `assign_rp` alias-growth defect remains intentionally preserved. It is exact upstream behavior, not a migration regression, and is deliberately not KUnit-triggered.
2. `cond_resched` is a configuration-aware approximation, not token-perfect preprocessor expansion.
3. Cross-unit `karatsuba_ctx` layout duplication is correct today but must remain synchronized.
4. The canonical support artifact uses the established integration rename to `longlong_rust.rs`; this is a naming convention, not a semantic defect.
5. Validation remains narrow: no allocation-failure injection, randomized upstream-C differential testing, sanitizer-specific evidence, 32-bit/non-x86 validation, or native `CONFIG_MPILIB` consumer path.

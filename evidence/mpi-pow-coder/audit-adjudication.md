# MPI pow/coder audit adjudication

Date: 2026-12-22 UTC.

## Review chain

The two final implementation artifacts were reviewed independently and then corrected where review or runtime evidence exposed real problems:

1. Initial `mpi-pow` adversarial review found no transcription error, but confirmed that the implementation intentionally inherits a latent upstream memory-safety defect in the `assign_rp` growth path.
2. Initial `mpicoder` implementation review was complicated by an invalid artificial scatterlist test input. After replacing that invalid harness with valid `sg_init_one`-constructed entries, the implementation transcription itself was found faithful.
3. Compilation exposed a real crate-boundary integration defect in `mpicoder`: `pr_info!` requires a crate-root `__LOG_PREFIX` in every separately compiled Rust object. This was corrected with `const __LOG_PREFIX: &[u8] = b"mpi\0";`.
4. Final independent review of `mpicoder` identified a real ordering divergence in `nlimbs`: an intermediate revision truncated `nbytes` to `u32` before round-up division. The final artifact now performs round-up division in `usize` first and only then converts the limb count to `c_uint`.
5. A first runtime boot failed the negative-base KUnit oracle. Investigation showed that the test expectation—not the implementation—was wrong: upstream propagates a positive-sign result for an even exponent without running the odd-exponent negative-result correction. The test was corrected to exact observable upstream behavior.
6. The `mpi-pow` `__might_resched` diagnostic line constant was corrected to the exact upstream call-site line 242. Because that byte-level correction occurred after an otherwise successful rehearsal boot, the final artifact was rebuilt and booted again; only the post-correction build/boot is acceptance evidence.
7. Final independent read-only audits of the exact final canonical artifacts reported no remaining BLOCKER or MAJOR findings.

Raw review summaries are in `audits/`.

## Adjudicated findings

### 1. Inherited upstream `assign_rp` defect: preserved, documented, not counted as a migration defect

In upstream `mpi_powm`, when `res->alloced < size` and `res` aliases an input, the implementation resets `rp` to the old `res->d` before calling `mpi_assign_limb_space`. That helper can free the old pointer and then install it as the new allocation pointer, leaking the newly allocated memory and creating later UAF/double-free risk.

This is exact upstream behavior. The strict migration intentionally preserves it rather than silently diverging from Linux. It is a genuine inherited memory-safety limitation and must not be hidden. It is not counted as a Rust migration regression.

Because deliberately entering this path would create memory corruption in the test kernel, the aliasing KUnit cases allocate sufficient result capacity (`alloced >= size`) and exercise the safe upstream copy-out branches instead. Consequently the defective `assign_rp` growth path is not runtime-covered. This is an explicit residual coverage gap.

### 2. Negative-base even-exponent sign behavior: upstream quirk, not ideal mathematics

The initial negative-base expectation was mathematically intuitive but upstream-inexact. Exact tracing shows:

- odd exponent `(-2)^3 mod 5` produces limbs `[2]`, sign `0` after the negative-result correction;
- even exponent `(-2)^4 mod 5` produces limbs `[1]`, sign `1` because `rsign` is seeded from the base sign and the corrective `negative_result` path runs only for odd exponents.

The final test documents observable upstream behavior, not mathematically idealized behavior. The first boot failure is preserved in `qemu-negative-oracle-failure.log` and must not be represented as a first-boot pass.

### 3. `mpicoder` limb-count ordering: real defect, fixed before acceptance

Upstream computes `DIV_ROUND_UP(nbytes, BYTES_PER_MPI_LIMB)` in `size_t` and assigns the result to an `unsigned int`. The final Rust artifact now performs the division in `usize` before conversion to `c_uint`. The intermediate truncation-before-division divergence is fixed. For realistic in-kernel inputs both forms agree, but strict transcription requires upstream ordering.

### 4. Scatterlist harness validity: resolved

The final two-entry scatterlist test manually constructs contiguous entries using `sg_init_one`, clears `SG_END` on the first entry, and does not rely on invalid raw `page_link` manipulation. It validly exercises:

- cross-entry zero padding in `mpi_write_to_sgl`;
- leading-zero scanning across the first entry;
- `miter.consumed` accounting and resume inside the second entry;
- expected write bytes `[0,0,0,0,0,0xde,0xad,0xbe,0xef,0x01]` for input value `0xdeadbeef01` with `nbytes=10`;
- read-side five payload bytes and `nbits=40` after stripping five leading zero bytes.

The audit confirmed the arithmetic and construction. Broader chained/multi-page scatterlist coverage remains absent.

### 5. Karatsuba oracle provenance: independently established mathematically

The exact final 16-limb modular exponentiation expectations were independently recomputed using Python arbitrary-precision integers from the exact test limb arrays (`oracle-verification.txt`):

- base limb count is 16, interpreted little-endian, with high limb `0x10000000000` at index 15 and total base width 1001 bits;
- exponent is 65537;
- unnormalized modulus has bit length 1023 and yields expected limbs beginning `0x5332d68932b1d46f, 0xd4dc2a2996c10f4a, ...`;
- normalized modulus has bit length 1024 and yields expected limbs beginning `0x60c79d773c5431a9, 0xc923dda33c90f311, ...`.

Both independent recomputations match the constants embedded in the final tests exactly. They are therefore independent mathematical oracles, not merely implementation self-consistency values. The historical transcript's `m1`/`m2` calculation printed these same values for these exact inputs, so its provenance is now established. They are still not randomized differential tests against upstream C.

### 6. `cond_resched`: accepted approximation, explicitly limited

The Rust implementation uses the available kernel bindings to approximate upstream `cond_resched` behavior: `__cond_resched` under non-preemptible/preempt-dynamic configurations and `__might_resched` under `CONFIG_DEBUG_ATOMIC_SLEEP`, with the upstream file string and corrected line 242. This is close and configuration-aware, but not a token-perfect expansion of the upstream macro. It is documented rather than represented as exact preprocessor equivalence.

### 7. Unsafe-heavy implementation: accepted for ABI transcription scope

Both files use substantial unsafe Rust because they implement exact kernel C ABI, pointer ownership, and MPI invariants. This is expected for the current migration strategy. It does not by itself invalidate the batch, but it means the artifacts are strict transcriptions rather than idiomatic safe-Rust redesigns.

### 8. Cross-unit `karatsuba_ctx` duplication: accepted minor integration wart

`mpi-pow` duplicates the ABI layout used by the separately compiled `mpih-mul` object. The layout is correct today. The duplication is documented because future structural changes would need synchronized review.

## Final verdict

The exact final artifacts are acceptable for the recorded narrow scope. No BLOCKER or MAJOR findings remain after correction. Residual risk is explicitly limited to the inherited upstream `assign_rp` defect and its intentionally uncovered path, allocation-failure/nonrandomized/non-chained-scatterlist coverage gaps, cfg approximation, cross-unit layout duplication, and lack of sanitizer/32-bit/non-x86/native-consumer validation.

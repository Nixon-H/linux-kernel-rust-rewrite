# MPI division/multiplication audit adjudication

Date: 2026-12-22 UTC.

## Review chain

The batch was reviewed more than once because real defects were found and fixed during validation:

1. Initial independent review of the exact first candidate artifacts:
   - `mpi-div`: no blocker/major; one redundant `qsize > 0` guard nit; one out-of-contract division-by-zero panic-mechanism difference.
   - `mpih-div`: no blocker/major; arithmetic judged bit-for-bit faithful; limitations centered on invalid-input panic mechanisms and missing allocation-failure coverage.
   - `mpih-mul`: **MAJOR** because several signed `mpi_size_t` operations still used plain arithmetic and could panic or diverge from C under Rust overflow checks.
2. The `mpih-mul` arithmetic was corrected to explicit wrapping arithmetic.
3. Independent re-review again reported:
   - `mpi-div`: clean, with the redundant guard retained as a nit.
   - `mpih-div`: clean for the corrected signed-overflow class.
   - `mpih-mul`: a remaining **MAJOR** in the `prod_endp` expression because the byte/limb offset was formed with plain `isize` addition/subtraction.
4. `prod_endp` was corrected to compute the final `mpi_size_t` limb offset with explicit wrapping arithmetic before conversion to `isize`.
5. Focused independent review of that exact correction reported no remaining blocker/major in the corrected expression.
6. Two independent final read-only audits of the exact final canonical artifacts found no blocker/major. Their detailed minor findings are adjudicated below.

The external model-generated reports and final independent audit summaries are preserved in `audits/`. The final audits were process-independent reviews of the exact final bytes. DeepSeek and OpenRouter Tinsel verification were unavailable because of credit/quota failures, so the substitute verification path and its limitation are explicitly documented rather than hidden.

## Accepted real fixes

- All contract-reachable signed `mpi_size_t` arithmetic in `mpih-mul` now uses explicit wrapping operations. This is required because upstream compiles C integer arithmetic with `-fno-strict-overflow`, while the Rust kernel configuration enables overflow checks.
- `prod_endp` is computed before the small-size branch, matching upstream statement placement, and its wrapping construction also models the transient one-before-end pointer for the out-of-contract tiny-size path without dereferencing it.

## Adjudicated findings

1. **`longlong_rust.rs` include conditional blocker: resolved.**
   The canonical support artifact is named `longlong.h.rs` because it is the Rust transcription of upstream `longlong.h`. Integration patch `0133` installs it as `lib/crypto/mpi/longlong_rust.rs`, which is exactly the filename used by `include!("longlong_rust.rs")`. The final build compiled all three objects after deleting their prior objects, so include resolution is proven. The canonical naming convention remains documented as a minor traceability wart, not a build defect.

2. **Out-of-contract division by zero: accepted documented difference.**
   Upstream's `mpihelp_divrem` contract requires `dsize > 0`; unnormalized divisors are also outside the valid division contract. C may reach a raw CPU divide trap in those invalid states. Rust uses a checked zero division/panic mechanism in some analogous paths. Both are non-continuing failure behavior outside the valid API contract; exact trap mechanics are not promised behavior. No valid-input semantic difference is established.

3. **Invalid negative-size pointer forms: accepted documented difference.**
   `mpi-div` and helper paths can form wildly invalid pointers if callers supply malformed MPI objects or negative counts. Upstream C would perform undefined machine-level arithmetic/access in those states. Rust's immediate pointer/overflow behavior can differ, but those inputs violate the representation contract. For valid MPI objects the audited pointer arithmetic matches upstream.

4. **Redundant `qsize > 0` guard in `mpi-div`: accepted nit.**
   The guard is not textually present in upstream, but earlier control flow makes the false case unreachable for valid inputs. It does not alter valid-input semantics. It is retained as defensive structure and explicitly documented.

5. **`(q1 << HALF_BITS) | q0` versus multiplication expression: accepted representation difference.**
   Upstream's macro algebra makes the high half placement range-safe. The shift uses a constant shift amount below the word width and cannot panic for shift-amount overflow. The resulting bit pattern is equivalent under the upstream precondition.

6. **`mpn_copy` uses `copy_nonoverlapping`: accepted documented restriction.**
   Upstream's forward byte/word copy tolerates some overlapping `dst < src` cases. Audited valid call sites are non-overlapping under the MPI multiplication contract, so this is sound. It is nevertheless a stricter Rust precondition and is documented as such.

7. **`mpihelp_add_1` defensive early return for `s1_size <= 0`: accepted documented invalid-input difference.**
   Upstream would continue undefined out-of-bounds propagation for invalid negative sizes. Valid call sites pass positive sizes. The Rust behavior is defensive and does not alter contract-valid behavior.

8. **`core::mem::zeroed()` Karatsuba context: accepted.**
   The upstream context structure is a plain C POD containing pointers and integer fields. Zero initialization is representation-valid for the current exact layout. Future layout changes would require re-review, but none are part of this batch.

9. **Evaluation-order and aliasing checks: verified faithful.**
   Final audits explicitly re-checked tuple assignment before rebinding, `n1 -= (n0 < d1)` before `n0 -= d1`, Karatsuba `negflg` behavior, temporary allocation/unwind marker ordering, high-level MPI sign capture/use ordering, resize-then-read-pointer ordering, and decrement placement in the restructured division loop. No blocker/major remained.

10. **Test coverage gaps: accepted as residual risk, not correctness proof.**
    Allocation-failure injection is not exercised. The multi-limb high-level division tests deliberately force normalization, so parts of the unnormalized (`normalization_steps == 0`) overlap-copy branch are not oracle-covered. `mpihelp_divrem` case 2 with `qextra != 0` and Karatsuba allocation-failure paths are also not directly exercised. These are explicit limitations below; they do not invalidate the substantial positive arithmetic/aliasing/sign coverage that did run.

## Final verdict

The final exact artifact set is acceptable for the recorded narrow scope: no blocker/major findings remain after correction, and all remaining minors are either out-of-contract failure-mechanism differences, defensive invalid-input differences, cosmetic/redundant forms, or explicitly documented test-coverage limitations. This verdict does not claim complete MPI-subsystem migration, native `CONFIG_MPILIB` activation, fault-injection coverage, 32-bit/non-x86 correctness, sanitizer validation, or performance equivalence.

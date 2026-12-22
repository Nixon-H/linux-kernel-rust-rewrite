# MPI exponentiation and external-coder migration evidence

Date: 2026-12-22 UTC. All compilation and QEMU execution was performed in the Devin-cloud environment.

This batch migrates the final two upstream Linux 7.3.7 compiled MPI implementation units:

| upstream source | Rust artifact | upstream sha256 |
|---|---|---|
| `lib/crypto/mpi/mpi-pow.c` | `kernel-rust/lib/crypto/mpi/mpi-pow.c.rs` | `a9bb1f7e91a9b7a5a9606309918023d3df777e7828b092a5adac7cbc1cb6a783` |
| `lib/crypto/mpi/mpicoder.c` | `kernel-rust/lib/crypto/mpi/mpicoder.c.rs` | `5fef9053058b50098f22db4c8839aa3cb14f290fcf45c3b9c34372ee29723b27` |

Final canonical artifact hashes:

- `mpi-pow.c.rs`: `497177a8a9384b2b049f9a752c47a023a8cdcb1426bd38143f257f306f3e8659`
- `mpicoder.c.rs`: `eac5019fe0aa09ee84e5d78732bd6f7d950281536784030d895e8d0c1ebd5c53`

`kernel-integration/linux-7.3.7/0134-mpi-pow-coder-rust.patch` deletes those two C implementation files, installs `mpi-pow_rust.rs` and `mpicoder_rust.rs`, substitutes `mpi-pow_rust.o` and `mpicoder_rust.o` in the existing MPI composite, and preserves the upstream conditional linkage form:

```make
obj-$(CONFIG_MPILIB) = mpi.o
```

After this patch, all 20 implementation objects in the upstream MPI `mpi.o` composite are `_rust.o` objects and no `.c` implementation file remains in `lib/crypto/mpi`. This is **not** a claim that every MPI header/support concern is migrated or that MPI is validated as a production subsystem. `mpi-internal.h`, `mpi-inline.h`, upstream `longlong.h`, and the public MPI headers remain upstream C headers/support artifacts; `longlong_rust.rs` remains migration support and is not counted as a migrated implementation file. There is still no native in-tree `CONFIG_MPILIB` consumer in the exact baseline configuration.

## Implementation correspondence

### `mpi-pow.c.rs`

The implementation is a strict transcription of upstream `mpi_powm`, including:

- marker/unwind allocation discipline;
- signed wrapping `mpi_size_t` arithmetic;
- base reduction when `bsize > msize`;
- exponent bit-scanning loop and exact `swap(rp, xp)` behavior;
- basecase/Karatsuba square-and-multiply dispatch and temporary-space ownership;
- normalization/shift copy-back;
- odd-exponent negative-result correction;
- exact upstream sign-propagation behavior for even exponents;
- `EXPORT_SYMBOL_GPL(mpi_powm)` parity.

`cond_resched` remains a close configuration approximation: `__cond_resched` is used for the non-preemptible/preempt-dynamic cases and `__might_resched` for `CONFIG_DEBUG_ATOMIC_SLEEP`, with the exact upstream file string and corrected line 242. It is not represented as token-perfect preprocessor equivalence.

The migration intentionally preserves a latent upstream `assign_rp` memory-safety defect. When `res->alloced < size` and `res` aliases an input, upstream copy-back can reset `rp` to the old `res->d`; `mpi_assign_limb_space` can then free that pointer and reinstall it as the new dangling pointer, leaking the newly allocated buffer and creating later UAF/double-free risk. This is exact upstream behavior, not a migration regression. It is documented in `audit-adjudication.md` and deliberately not triggered by KUnit because doing so would corrupt the test kernel.

### `mpicoder.c.rs`

The implementation transcribes the external MPI representation functions:

- `mpi_read_raw_data`;
- `mpi_read_from_buffer`;
- `mpi_read_buffer`;
- `mpi_get_buffer`;
- `mpi_write_to_sgl`;
- `mpi_read_raw_from_sgl`.

It preserves sign encoding, header/nbytes validation, `EOVERFLOW` behavior, allocation sizing, leading-zero byte accounting, big-endian limb serialization, scatterlist iterator stop/resume state, `miter.consumed` behavior, negative `ENOMEM`/`ERR_PTR` encoding, and all six upstream GPL exports. The final artifact computes the limb count by round-up division in `usize` before conversion to `c_uint`, correcting the intermediate truncation-order divergence found in review.

No C implementation fallback or C export shim is used for either migrated file. Use of ordinary kernel primitive bindings/APIs is not a fallback to the migrated C implementations.

## Validation harness scope

The exact baseline configuration does not enable `CONFIG_MPILIB`, and no in-tree Kconfig path currently selects it on x86-64. Runtime validation therefore used the documented temporary forced-link harness in the experimental tree only:

- parent `lib/crypto/Makefile`: `obj-y += mpi/`;
- `lib/crypto/mpi/Makefile`: `obj-y = mpi.o`.

The final patch does **not** contain that harness. Patch application explicitly verified the conditional upstream form `obj-$(CONFIG_MPILIB) = mpi.o`. This evidence proves compilation/linking/execution of the Rust objects, not activation by a real native MPILIB consumer.

## Initial runtime failure and correction

`qemu-negative-oracle-failure.log` preserves an early failed boot. The negative-base test expected the mathematically intuitive even-exponent sign, but exact upstream tracing showed that upstream propagates a positive-sign representation differently: `rsign` is seeded from the base sign and the corrective `negative_result` path runs only for odd exponents. The final tests document exact observable upstream behavior:

- odd exponent `(-2)^3 mod 5` → limbs `[2]`, sign `0`;
- even exponent `(-2)^4 mod 5` → limbs `[1]`, sign `1`.

That early boot therefore is not a first-boot pass and is not counted as acceptance evidence. It is retained as failure-analysis evidence.

## Independent review and oracle verification

Raw audit summaries are in `audits/`; the detailed adjudication is in `audit-adjudication.md`.

Real corrections made before acceptance include:

- crate-root `const __LOG_PREFIX: &[u8] = b"mpi\0";` required by the kernel printing macro expansion in the separately compiled `mpicoder` object;
- `usize` round-up division before `c_uint` conversion in `mpicoder`;
- exact negative-base upstream test expectations;
- corrected `__might_resched` line constant 242;
- valid `sg_init_one`-based two-entry scatterlist construction rather than invalid raw `page_link` manipulation.

Final independent read-only audits of the exact final canonical artifacts found no remaining BLOCKER or MAJOR findings. Residual minors are the inherited upstream `assign_rp` defect, the intentionally uncovered defective alias-growth path, cfg approximation, duplicated ABI-compatible `karatsuba_ctx` layout, unsafe-heavy ABI transcription, and explicit coverage gaps.

The 16-limb Karatsuba-sized modular-exponent oracle constants are independently established mathematical oracles. `oracle-verification.txt` recomputes `base^65537 mod modulus` with Python arbitrary-precision integers from the exact little-endian test arrays. Both recomputed limb arrays match the embedded expectations exactly:

- unnormalized modulus bit length 1023;
- normalized modulus bit length 1024;
- base width 1001 bits.

These are independent mathematical oracles, but they are not randomized differential tests against upstream C.

## Final unambiguous build evidence

The earlier build6 chronology was not accepted because concurrent transfer/build output ordering made its exact source provenance ambiguous. A new unambiguous rebuild was therefore performed. `build-provenance.txt` records that the same cloud shell:

1. verified the exact final hashes of both source files;
2. deleted both prior objects;
3. rebuilt the kernel;
4. verified the same hashes again after the build.

Final build evidence (`build.log`):

- both `mpicoder_rust.o` and `mpi-pow_rust.o` were freshly compiled in the same build;
- `BUILD_RC=0`;
- zero `warning:` lines;
- zero `error:` lines;
- kernel build number `#13`;
- final bzImage sha256 `e50fbb7517ff7f971c9fa95e6030a9ddcc42bed2903e66512d4aaa7c8a8b79f3`;
- build-log sha256 `3993789959c13f33e5b19a78cbb9df75d9ad03599627ebb4a41be6d423ffadfc`.

## Final QEMU validation

The exact final bzImage `e50fbb7517ff7f971c9fa95e6030a9ddcc42bed2903e66512d4aaa7c8a8b79f3` was booted once at SMP=2. `qemu-final.log` and `qemu-final.audit` record:

- `INITRAMFS_ALIVE` exactly once;
- `INITRAMFS_TESTS_COMPLETE` exactly once;
- 111 top-level passing suites;
- aggregate KUnit totals: 615 pass / 0 fail / 6 skip / 621 total;
- `rust_mpi_coder`: 8/8;
- `mpi_powm_rust`: 8/8;
- zero occurrences of `Kernel panic`, `BUG:`, `WARNING:`, `Oops`, `not ok`, `Call Trace`, `RIP:`, or `general protection`;
- QEMU exit status 124 because the wrapper timeout terminates the already-completed boot when poweroff is unavailable; this is expected and not counted as a kernel failure.

Final QEMU log: 84,162 bytes, sha256 `ae2be25ec4ac41e6252854f347b0c16519aaba0e1ba879bc543e9588efb16321`.

The `mpi_powm` suite covers small exact exponentiation, zero exponent/modulus-one edges, zero-modulus `EINVAL`, negative-base upstream sign behavior, oversized-base reduction, output aliasing with safe capacity, and 16-limb normalized/unnormalized Karatsuba-sized modular exponentiation. The `mpicoder` suite covers raw/header/buffer round trips, error/overflow behavior, zero MPI, one-entry scatterlists, and the two-entry cross-entry padding/leading-zero/`miter.consumed` case.

## Symbol and export surface

`symbols.txt` records the exact final build surface.

`Module.symvers` contains exactly these seven expected entries, all `EXPORT_SYMBOL_GPL`:

- `mpi_powm`;
- `mpi_read_raw_data`;
- `mpi_read_from_buffer`;
- `mpi_read_buffer`;
- `mpi_get_buffer`;
- `mpi_write_to_sgl`;
- `mpi_read_raw_from_sgl`.

The final objects define exactly the corresponding global function symbols, and the same seven symbols are present in `vmlinux`. No additional upstream export surface is introduced by this batch.

## Patch application and rolling reconstruction

Final patch sha256: `3f958c3cace56532e6472d81679efe83e69d6abb16e0ef7e48493073e3703c89`.

Applying patch 0134 to the verified pre-batch reconstruction succeeded with `patch -p1` (`patch-apply.log`). The patched tree:

- preserved `obj-$(CONFIG_MPILIB) = mpi.o`;
- used `mpicoder_rust.o` and `mpi-pow_rust.o` in the composite;
- deleted `mpicoder.c` and `mpi-pow.c`;
- produced byte-identical copies of both tested Rust artifacts:
  - `mpi-pow_rust.rs` sha256 `497177a8a9384b2b049f9a752c47a023a8cdcb1426bd38143f257f306f3e8659`;
  - `mpicoder_rust.rs` sha256 `eac5019fe0aa09ee84e5d78732bd6f7d950281536784030d895e8d0c1ebd5c53`;
- produced final MPI Makefile sha256 `f0c6e571a7ebcff298f6f4b2c799708d219eb8510181f5ffce1ae44bc5bd5c2b` (596 bytes);
- produced no `.rej` or `.orig` files under `lib/crypto/mpi`.

`reconstruction.diff` is intentionally empty, representing zero differences for the canonical/tested migration surface.

The rolling current manifest was then extended and validated end-to-end with `tools/reconstruct_baseline.py`. Final rolling reconstruction (`reconstruction-summary.json`, sha256 `a900413d6d4be8c0d57bd96e2c814ddda5f845c45b777029cf0fc2314ba6b992`) passed:

- 105 patches;
- 147/147 artifact rows verified;
- 146 unique canonical artifacts copied;
- 60/60 control files verified;
- 144/144 deleted C sources verified;
- 2/2 explicit decompressor-boundary files verified;
- zero errors;
- only the eight documented overlapping-anchor patch failures.

A direct check of the reconstructed MPI directory found no remaining `.c` implementation files, the exact final Makefile/hash, and byte-identical final Rust artifacts.

## Explicit limitations

- Forced-link validation only; no native `CONFIG_MPILIB` consumer selected these objects in the exact baseline configuration.
- The latent upstream `assign_rp` UAF/double-free/leak behavior is preserved for strict parity and is deliberately not KUnit-covered.
- No allocation-failure injection.
- No randomized differential testing against upstream C.
- Two-entry contiguous scatterlist coverage only; no broader chained/multi-page scatterlist matrix.
- No KASAN/UBSAN/KFENCE/LOCKDEP/KCSAN validation specific to this batch.
- No 32-bit or non-x86 validation.
- No broad RSA/keyring/crypto consumer stress or performance comparison.
- `cond_resched` is a close configuration approximation, not exact upstream macro expansion.
- Karatsuba constants are independent mathematical oracles, not randomized C-versus-Rust differential oracles.
- MPI headers/support files remain upstream C artifacts outside this implementation-file batch.
- This batch closes the compiled MPI C implementation units in the exact `mpi.o` composite, but does not by itself prove production readiness, complete header migration, complete ABI breadth, or full crypto-subsystem equivalence.

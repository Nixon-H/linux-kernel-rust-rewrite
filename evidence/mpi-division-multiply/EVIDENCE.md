# MPI division and low-level multiplication migration evidence

Date: 2026-12-22 UTC. All compilation and QEMU execution was performed in the Devin-cloud environment.

This batch migrates three upstream Linux 7.3.7 C implementation files:

| upstream source | Rust artifact | upstream sha256 |
|---|---|---|
| `lib/crypto/mpi/mpi-div.c` | `kernel-rust/lib/crypto/mpi/mpi-div.c.rs` | `e77f18c08af41dee947466cdb96f5c276ccf0e5cd65e8ed6623890439f5a4b1e` |
| `lib/crypto/mpi/mpih-div.c` | `kernel-rust/lib/crypto/mpi/mpih-div.c.rs` | `b15eb790c92f5f9c3fe33e2a42f5b46a3d4f43cdf858c276fad9374229cfba54` |
| `lib/crypto/mpi/mpih-mul.c` | `kernel-rust/lib/crypto/mpi/mpih-mul.c.rs` | `b11a56180808e6127115f7d5d0c01d7eda46f5a96c83dd1b7dd42c78f5d6d9a7` |

`kernel-integration/linux-7.3.7/0133-mpi-division-multiply-rust.patch` deletes those three C implementations, adds the Rust implementations at `lib/crypto/mpi/*_rust.rs`, and substitutes the three objects inside the existing `obj-$(CONFIG_MPILIB) = mpi.o` composite. It does not change the parent `lib/crypto/Makefile` linkage condition.

The patch also adds `lib/crypto/mpi/longlong_rust.rs`, a Rust transcription of the architecture-independent arithmetic subset of upstream `longlong.h` needed by these files. This support artifact is **not counted as a migrated implementation file**. Upstream `longlong.h` intentionally remains in the C tree because remaining C MPI files still include it. The batch count is exactly three: `mpi-div.c`, `mpih-div.c`, and `mpih-mul.c`.

This is not MPI-subsystem completion. Upstream C remains for at least `mpicoder.c`, `mpi-pow.c`, `mpi-internal.h`, and `longlong.h`.

## Implementation correspondence

- `mpi-div.c.rs` implements `mpi_fdiv_r`, `mpi_tdiv_qr`, and `mpi_tdiv_r`, including temporary allocation/unwind ordering, resize/read-pointer ordering, signed size arithmetic, sign propagation, normalization, quotient/remainder sizing, and aliasing cases.
- `mpih-div.c.rs` implements `mpihelp_mod_1`, `mpihelp_divrem`, and `mpihelp_divmod_1`, including normalized and unnormalized divisor paths, quotient-estimate correction loops, borrow/carry propagation, fractional-limb handling, and exact non-static ABI visibility.
- `mpih-mul.c.rs` implements `mpih_sqr_n_basecase`, `mpih_sqr_n`, `mpihelp_mul`, `mpihelp_mul_karatsuba_case`, and `mpihelp_release_karatsuba_ctx`, plus the private basecase/recursive multiplication helpers, signed wrapping size arithmetic, Karatsuba temporary-space ownership, context-list release order, and allocation-error propagation.
- `longlong_rust.rs` transcribes the generic fallback arithmetic used on this x86-64 target: `add_ssaaaa`, `sub_ddmmss`, `umul_ppmm`, `count_leading_zeros`, `udiv_qrnnd`/`__udiv_qrnnd_c`, and `udiv_qrnnd_preinv`/`UDIV_QRNND_PREINV`.
- No C implementation fallback or C export shim is used for the migrated functions.

## Validation harness scope

The exact baseline configuration does not enable `CONFIG_MPILIB`, and no in-tree Kconfig path currently selects it on x86-64. Runtime validation therefore used a temporary forced-link harness in the experimental tree only:

- parent `lib/crypto/Makefile`: `obj-$(CONFIG_MPILIB) += mpi/` temporarily changed to `obj-y += mpi/`;
- `lib/crypto/mpi/Makefile`: `obj-$(CONFIG_MPILIB) = mpi.o` temporarily changed to `obj-y = mpi.o`.

The final patch preserves the upstream conditional `obj-$(CONFIG_MPILIB)` form. Patch application explicitly verified `obj-$(CONFIG_MPILIB) = mpi.o` in the final integrated Makefile. This evidence proves compilation/linking/execution of the Rust objects, not activation by a real native MPILIB consumer.

## Initial runtime failure and root cause

The first QEMU boot of the initial candidate did **not** pass. `qemu-initial-invalid-tests-panic.log` preserves the failure: immediately after `test_divmod_1_zero_size`, `test_divrem_case1_basic` faulted at `longlong_rust.rs:106` with `attempt to calculate the remainder with a divisor of zero`, followed by repeated kernel oopses and `not ok` results.

The root cause was invalid test input, not an implementation arithmetic defect: the early divrem test generator supplied divisors whose most significant limb could be zero, violating the upstream `mpihelp_divrem` requirement that the divisor be normalized/weighted so its most significant bit is set. The tests were corrected to satisfy the upstream precondition before any pass was counted. This initial failure is deliberately retained as evidence and must not be represented as a first-boot pass.

## Independent review and correction chain

Independent review found a real signed-overflow defect in `mpih-mul`: signed `mpi_size_t` arithmetic initially used plain Rust arithmetic, which could panic under overflow-checked Rust rather than reproduce upstream two's-complement wrapping under `-fno-strict-overflow`. That defect was corrected with explicit wrapping arithmetic. A focused final review of the corrected `prod_endp` construction found no remaining blocker/major.

Final read-only adversarial audits of the exact final canonical artifacts found no blocker/major. Detailed findings and dispositions are in `audit-adjudication.md`; raw reports are in `audits/`.

Important adjudicated limitations include out-of-contract panic/trap mechanism differences, stricter non-overlap preconditions for Rust copies, defensive invalid-negative-size behavior, the redundant `qsize > 0` guard, the canonical `longlong.h.rs` versus integrated `longlong_rust.rs` filename convention, and explicit KUnit coverage gaps. DeepSeek/OpenRouter verification was unavailable because of provider quota/credit failures; substitute process-independent review is documented and not hidden.

## Final build and QEMU validation

Final evidence build `#6` (`build.log`):

- all three final Rust objects were forcibly recompiled in the same build after deleting their prior objects;
- `BUILD_RC=0`;
- zero `warning:` lines;
- zero `error:` lines;
- build-log sha256 `e43b65c73fab5db3eac11192c182388796ff1e1fd5196def224c9bea5561e109`;
- final bzImage sha256 `9e34415f13ffc8d02ba7f9da423001ea1689cc021e72f148e0b5aba4691b18f3`.

The exact final bzImage was booted once at SMP=2 (`qemu-final.log`). The boot:

- printed `INITRAMFS_ALIVE` exactly once;
- printed `INITRAMFS_TESTS_COMPLETE` exactly once;
- completed 109 top-level passing suites;
- aggregated 599 pass / 0 fail / 6 skip / 605 total;
- had zero occurrences of `Kernel panic`, `BUG:`, `WARNING:`, `Oops`, `not ok`, `Call Trace`, `RIP:`, or `general protection`;
- was terminated by the audit wrapper timeout after completion, which is expected and not counted as a kernel failure.

Per-suite results:

- `rust_mpi_div`: 11/11
- `mpi_mpih_div`: 12/12
- `rust_mpi_mpih_mul`: 9/9

Final QEMU log: 81,838 bytes, sha256 `cecd468199d6fedab5705eb2b49a9bd7a3465fa4bbe6fcbdd4264daece56c632`.

Before the final `mpih-mul` fix, two boots of the same division/high-level tests and the pre-fix multiplication implementation had already produced the same aggregate shape (109 suites, 599/0/6/605). Those are supporting history only; acceptance is based on the post-fix final build and boot above.

## Symbol and export surface

`nm` on the final objects showed exactly the expected non-static global definitions (`symbols.txt`):

- `mpi-div_rust.o`: `mpi_fdiv_r`, `mpi_tdiv_qr`, `mpi_tdiv_r`
- `mpih-div_rust.o`: `mpihelp_divmod_1`, `mpihelp_divrem`, `mpihelp_mod_1`
- `mpih-mul_rust.o`: `mpih_sqr_n`, `mpih_sqr_n_basecase`, `mpihelp_mul`, `mpihelp_mul_karatsuba_case`, `mpihelp_release_karatsuba_ctx`

The same symbols were present in `vmlinux`. No `Module.symvers` entry exists for these division/multiplication symbols. This matches upstream: these files define intra-MPI implementation symbols but do not use `EXPORT_SYMBOL*`; the remaining upstream MPI exports are in `mpicoder.c` and `mpi-pow.c`, which are outside this batch.

## Patch application and reconstruction

Canonical artifact hashes are in `SHA256SUMS.txt`; the exact same hashes were present in the tested cloud tree before the final build.

Final patch sha256: `515fe05d6e765fa97d66b2cba8b05bd7ea5465af5431a98b51e3d932753d12ba`.

Applying the patch to the verified 142-row plus foundation reconstruction succeeded with `patch -p1` (`patch-apply.log`, sha256 `8483b3a49a7ea64e2cdbaca5c04747cd5c1ff3dd2a7f055c3c9a9ad7834caabb`). The patched tree:

- preserved `obj-$(CONFIG_MPILIB) = mpi.o`;
- used `mpi-div_rust.o`, `mpih-div_rust.o`, and `mpih-mul_rust.o` in the composite;
- deleted `mpi-div.c`, `mpih-div.c`, and `mpih-mul.c`;
- produced byte-identical copies of all four tested Rust artifacts;
- produced no `.rej` or `.orig` files.

`reconstruction.diff` is intentionally empty, representing zero differences for the canonical/tested migration surface.

The rolling current manifest was then extended and validated end-to-end with `tools/reconstruct_baseline.py`. Final rolling reconstruction (`reconstruction-summary.json`, sha256 `6c3376456d2c99c8c7885b3ae251286df1dfce99a8efb299776b28d4c31ab607`) passed:

- 104 patches;
- 145/145 artifact rows verified;
- 144 unique canonical artifacts copied;
- 60/60 control files verified;
- 142/142 deleted C sources verified;
- 2/2 explicit decompressor-boundary files verified;
- zero errors;
- only the eight documented overlapping-anchor patch failures.

## Explicit limitations

- Forced-link validation only; no native `CONFIG_MPILIB` consumer selected these objects in the exact baseline configuration.
- Allocation-failure injection is not exercised.
- High-level multi-limb division tests force normalization; parts of the unnormalized overlap-copy branch are not oracle-covered.
- `mpihelp_divrem` case 2 with `qextra != 0` and Karatsuba allocation-failure paths are not directly oracle-covered.
- No randomized differential arithmetic testing against upstream C.
- No UBSAN/KASAN/KFENCE/LOCKDEP/KCSAN validation specific to this batch.
- No 32-bit or non-x86 validation.
- No broad crypto/RSA/keyring consumer stress or performance comparison.
- MPI is still partly C; this batch must not be represented as MPI-subsystem completion.

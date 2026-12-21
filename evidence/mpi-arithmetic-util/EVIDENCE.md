# MPI arithmetic/bitwise/multiplication/utility migration evidence

Date: 2026-12-21 UTC. All compilation and QEMU execution was performed in the Devin-cloud environment.

This batch migrates five upstream Linux 7.3.7 files:

| upstream source | Rust artifact | upstream sha256 |
|---|---|---|
| `lib/crypto/mpi/mpi-add.c` | `kernel-rust/lib/crypto/mpi/mpi-add.c.rs` | `cb5dd4f5b40f96f732dec9edae2924c57126357f7aa9c37aa33e98fb504cebdb` |
| `lib/crypto/mpi/mpi-sub-ui.c` | `kernel-rust/lib/crypto/mpi/mpi-sub-ui.c.rs` | `db551104b2c3e093d2a2ce38e3059470c83318af69ecb7b943c1882561399dff` |
| `lib/crypto/mpi/mpi-bit.c` | `kernel-rust/lib/crypto/mpi/mpi-bit.c.rs` | `520570aa61e4e7da28588cda7ec834041af75afd2cb150aadfd296a729ff97bb` |
| `lib/crypto/mpi/mpi-mul.c` | `kernel-rust/lib/crypto/mpi/mpi-mul.c.rs` | `c62a088a934d4565414573407e84fef27f44e1c2afd7e4a2d5f6c24e6c765076` |
| `lib/crypto/mpi/mpiutil.c` | `kernel-rust/lib/crypto/mpi/mpiutil.c.rs` | `f19445a56aedbcd48748ea2effc01d2194381c0b489e418b243e76fc73a0aaf8` |

`kernel-integration/linux-7.3.7/0131-mpi-arithmetic-util-rust.patch` deletes the five upstream C implementations, adds the five Rust implementations at their integrated `lib/crypto/mpi/*_rust.rs` paths, and replaces the five C objects with Rust objects in the existing `obj-$(CONFIG_MPILIB) = mpi.o` composite. It does not change the parent `lib/crypto/Makefile` linkage condition.

This is not MPI-subsystem completion. The same Makefile still builds upstream C objects for `mpicoder.o`, `mpi-div.o`, `mpih-div.o`, `mpih-mul.o`, and `mpi-pow.o`.

## Implementation correspondence

- `mpi-add.c.rs` transcribes the inline carry/borrow helpers needed by upstream (`mpihelp_add_1`, `mpihelp_add`, `mpihelp_sub`, `mpihelp_sub_1`) plus `mpi_add`, `mpi_sub`, `mpi_addm`, and `mpi_subm`.
- `mpi-sub-ui.c.rs` transcribes the required add/sub-one helpers and `mpi_sub_ui`.
- `mpi-bit.c.rs` implements `mpi_normalize`, `mpi_get_nbits`, `mpi_test_bit`, `mpi_set_bit`, and `mpi_rshift`.
- `mpi-mul.c.rs` implements `mpi_mul` and `mpi_mulm`, including temporary-input copies, preallocated-output aliasing, sign XOR, carry sizing, and error-path limb ownership.
- `mpiutil.c.rs` implements `mpi_alloc`, `mpi_alloc_limb_space`, `mpi_free_limb_space`, `mpi_assign_limb_space`, `mpi_resize`, `mpi_free`, and `mpi_copy`.

The inline helpers are transcribed in Rust rather than calling back into C helper objects. Exported functions are emitted directly from Rust; there is no C export shim.

Malformed MPI objects with negative counts are outside the upstream representation contract. Independent review identified places where upstream's implicit signed/unsigned conversion would produce undefined/out-of-bounds behavior for such malformed objects. The Rust implementation uses signed loop bounds or nonnegative copy lengths there. For valid MPI objects there is no semantic difference; the malformed-object behavior is defensive hardening and is documented rather than hidden.

## Validation harness scope

The exact baseline configuration does not enable `CONFIG_MPILIB`, and no in-tree Kconfig path currently selects it on x86-64. Therefore runtime validation used a temporary forced-link harness in the experimental tree only:

- parent `lib/crypto/Makefile`: `obj-$(CONFIG_MPILIB) += mpi/` temporarily changed to `obj-y += mpi/`;
- `lib/crypto/mpi/Makefile`: `obj-$(CONFIG_MPILIB) = mpi.o` temporarily changed to `obj-y = mpi.o`.

The final patch preserves the upstream conditional `obj-$(CONFIG_MPILIB)` form. This proves compilation/linking/execution of the Rust objects, not activation by a real native MPILIB consumer.

## Build, QEMU, and export results

Final evidence build `#8`:

- all five Rust objects compiled in the same final build (`build.log`);
- `RC=0`;
- zero `warning:` lines;
- zero `error:` lines;
- `build.log` sha256 `3bd3a1563696dacdd300a55339937c23c2d2ea4d8f657102a75262319229cb4f`.

Two independent QEMU boots at SMP=2 were run from that exact final build. Each boot:

- printed `INITRAMFS_ALIVE` exactly once;
- printed `INITRAMFS_TESTS_COMPLETE` exactly once;
- completed 106 top-level passing suites;
- aggregated 567 pass / 0 fail / 6 skip / 573 total;
- had zero occurrences of `Kernel panic`, `BUG:`, `WARNING:`, `Oops`, `not ok`, `Call Trace`, `RIP:`, or `general protection`.

Per-suite results in both boots:

- `mpi_add_rust`: 9/9
- `mpi_bit_rust`: 8/8
- `mpi_sub_ui_rust`: 7/7
- `mpi_mul_rust`: 7/7
- `mpiutil_rust`: 5/5
- `once_rust`: 3/3 (regression check for the independently repaired baseline test)

Boot-log hashes:

1. `qemu-boot1.log`: 78,398 bytes, sha256 `0e362330be5f52497488a75766dff47eb752164cca229dd41250b227c4f8c59e` (preserved here).
2. boot 2: 78,479 bytes, sha256 `b0966cbc0185233ab8aec106e97853421013d0127a1a84d0fe8bb5baddc10ec5` (cloud evidence only).

The exact 13 expected exports are present exactly once and are all `EXPORT_SYMBOL_GPL` (`exports.txt`):

`mpi_add`, `mpi_addm`, `mpi_alloc`, `mpi_free`, `mpi_get_nbits`, `mpi_mul`, `mpi_mulm`, `mpi_rshift`, `mpi_set_bit`, `mpi_test_bit`, `mpi_sub`, `mpi_sub_ui`, `mpi_subm`.

## Reconstruction and byte identity

Canonical artifact hashes are in `SHA256SUMS.txt`; the exact same hashes were present in the tested cloud tree before the final build.

The final patch sha256 is `542e51be0136afaaa77355e86ae3ebf49f7d6312c9a42765d9910511d8a8ba25`. Applying it to the verified reconstructed 137-row baseline succeeded with `patch -p1` and:

- preserved `obj-$(CONFIG_MPILIB) = mpi.o`;
- produced byte-identical copies of all five tested Rust artifacts;
- deleted all five upstream C implementation files;
- produced a byte-identical final `lib/crypto/mpi/Makefile`.

`reconstruction.diff` is intentionally empty, representing zero differences for the reconstructed migration surface. `patch-apply.log` records the successful application.

The rolling `data/current-verified-manifest.json` was also validated end-to-end with `tools/reconstruct_baseline.py`: status `PASS`, 102 patches, 142/142 artifact rows, 141 unique canonical artifacts, 53/53 control files, 139/139 deleted upstream C sources, 2/2 explicit decompressor-boundary files, zero errors, and only the seven documented overlapping-anchor patch failures. The summary is preserved as `current-reconstruction-summary.json` (sha256 `48bab5eaad791ae8b7807be9f101c4e38ceea159b58f16ed6dbe5848d83cd000`). The reconstructed integrated `mpi-add_rust.rs` and final MPI Makefile hashes match the canonical/tested bytes.

## Independent review

Final independent re-review verdicts were CLEAN for both review partitions after correction of real signed-count conversion defects. Detailed findings and dispositions are in `audit-adjudication.md`.

## Explicit limitations

- Forced-link validation only; no native `CONFIG_MPILIB` consumer selected these objects in the exact baseline configuration.
- No randomized differential arithmetic testing against the upstream C implementation.
- No UBSAN/KASAN/KFENCE/LOCKDEP/KCSAN validation specific to this batch.
- No 32-bit or non-x86 validation.
- No broad crypto/RSA/keyring consumer stress or performance comparison.
- The remainder of MPI is still partly C; this batch must not be represented as MPI-subsystem completion.

# MPI core pure-Rust migration evidence

Migrated files: `lib/crypto/mpi/generic_mpih-add1.c`, `generic_mpih-sub1.c`, `generic_mpih-mul1.c`, `mpih-cmp.c`, and `mpi-cmp.c`.

Final validation:
- full LLVM/Clang build `#51`: zero warnings, zero errors;
- QEMU reached `INITRAMFS_ALIVE` and `INITRAMFS_TESTS_COMPLETE`;
- embedded KUnit suites passed: `mpihelp_mul1_rust`, `mpihelp_sub1_rust`, `mpihelp_add1_rust`, `mpi_cmp_rust`, and `mpih_cmp_rust`;
- exact export matrix: `mpi_cmp_ui` and `mpi_cmp` are GPL exports; the four `mpihelp_*` symbols are not exported;
- canonical and integrated Rust files are byte-identical;
- patch reconstruction diff is zero bytes.

Validation-scope disclosure: `CONFIG_MPILIB` has no active consumer in the recorded x86-64 configuration, so validation used a temporary forced-link parent/object harness. The final patch preserves upstream `CONFIG_MPILIB` conditional linkage. Non-x86, 32-bit, native-consumer, performance, and broad cryptographic stress validation are not claimed.

Audit adjudication: independent Tinsel reports are in `audit/`. Valid findings were corrected before final validation: wrong KUnit arithmetic expectations, non-exact const-qualified helper signatures, and underspecified positive-size contracts. Claims that `mpi_size_t` is unsigned or that `gcry_mpi.sign` is unsigned were rejected against the inspected upstream headers (`typedef int mpi_size_t`, `int sign`). Concerns about zero/negative sizes concern callers outside the valid upstream contract; valid positive-size behavior is exact.

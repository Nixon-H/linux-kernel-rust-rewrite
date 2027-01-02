# lib/crypto/mpi/mpi-cmp.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/lib/crypto/mpi/mpi-cmp.c.rs`
Patch: `kernel-integration/linux-7.3.7/0357-lib-crypto-mpi-mpi-cmp-genuine-rust.patch`

Source-level Rust implementation of `mpi_cmp_ui` and `mpi_cmp`, preserving normalization, sign and limb comparison behavior.
Warning-free kbuild compile; symbol and undefined symbol parity with pristine oracle; zero panic/unwrap relocations.

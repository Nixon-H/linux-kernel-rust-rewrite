# lib/crypto/mpi/mpi-add.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/lib/crypto/mpi/mpi-add.c.rs`
Patch: `kernel-integration/linux-7.3.7/0373-lib-crypto-mpi-mpi-add-genuine-rust.patch`

Source-level Rust implementation of `mpi_add`, `mpi_sub`, `mpi_addm`, and `mpi_subm`, with inline limb add/sub helpers.
Warning-free kbuild compile; symbol and undefined symbol parity with pristine oracle; zero panic/unwrap relocations.

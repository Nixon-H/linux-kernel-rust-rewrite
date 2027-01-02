# lib/crypto/mpi/mpi-sub-ui.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/lib/crypto/mpi/mpi-sub-ui.c.rs`
Patch: `kernel-integration/linux-7.3.7/0365-lib-crypto-mpi-mpi-sub-ui-genuine-rust.patch`

Source-level Rust implementation of `mpi_sub_ui`, including inline add_1/sub_1 limb helpers and normalization behavior.
Warning-free kbuild compile; symbol and undefined symbol parity with pristine oracle; zero panic/unwrap relocations.

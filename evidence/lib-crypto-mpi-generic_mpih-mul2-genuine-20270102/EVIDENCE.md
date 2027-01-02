# lib/crypto/mpi/generic_mpih-mul2.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/lib/crypto/mpi/generic_mpih-mul2.c.rs`
Patch: `kernel-integration/linux-7.3.7/0361-lib-crypto-mpi-generic_mpih-mul2-genuine-rust.patch`

Source-level Rust implementation of `mpihelp_addmul_1`, preserving multiply-add limb and carry semantics.
Warning-free kbuild compile; symbol parity with pristine oracle; no undefined symbols; zero panic/unwrap relocations.

# lib/crypto/mpi/generic_mpih-mul1.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/lib/crypto/mpi/generic_mpih-mul1.c.rs`
Patch: `kernel-integration/linux-7.3.7/0360-lib-crypto-mpi-generic_mpih-mul1-genuine-rust.patch`

Source-level Rust implementation of `mpihelp_mul_1`, preserving limb multiplication and carry propagation semantics.
Warning-free kbuild compile; symbol parity with pristine oracle; no undefined symbols; zero panic/unwrap relocations.

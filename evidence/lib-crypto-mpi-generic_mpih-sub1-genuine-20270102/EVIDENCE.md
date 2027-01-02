# lib/crypto/mpi/generic_mpih-sub1.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/lib/crypto/mpi/generic_mpih-sub1.c.rs`
Patch: `kernel-integration/linux-7.3.7/0358-lib-crypto-mpi-generic_mpih-sub1-genuine-rust.patch`

Source-level Rust implementation of `mpihelp_sub_n`, preserving limb subtraction and carry propagation semantics.
Warning-free kbuild compile; symbol parity with pristine oracle; no undefined symbols; zero panic/unwrap relocations.

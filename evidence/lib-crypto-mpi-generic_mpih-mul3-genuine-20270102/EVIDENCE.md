# lib/crypto/mpi/generic_mpih-mul3.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/lib/crypto/mpi/generic_mpih-mul3.c.rs`
Patch: `kernel-integration/linux-7.3.7/0362-lib-crypto-mpi-generic_mpih-mul3-genuine-rust.patch`

Source-level Rust implementation of `mpihelp_submul_1`, preserving multiply-subtract limb and carry semantics.
Warning-free kbuild compile; symbol parity with pristine oracle; no undefined symbols; zero panic/unwrap relocations.

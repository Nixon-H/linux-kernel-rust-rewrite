# lib/crypto/mpi/generic_mpih-lshift.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/lib/crypto/mpi/generic_mpih-lshift.c.rs`
Patch: `kernel-integration/linux-7.3.7/0363-lib-crypto-mpi-generic_mpih-lshift-genuine-rust.patch`

Source-level Rust implementation of `mpihelp_lshift`, preserving limb shift and return semantics.
Warning-free kbuild compile; symbol parity with pristine oracle; no undefined symbols; zero panic/unwrap relocations.

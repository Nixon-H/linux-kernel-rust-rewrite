# lib/crypto/mpi/generic_mpih-rshift.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/lib/crypto/mpi/generic_mpih-rshift.c.rs`
Patch: `kernel-integration/linux-7.3.7/0364-lib-crypto-mpi-generic_mpih-rshift-genuine-rust.patch`

Source-level Rust implementation of `mpihelp_rshift`, preserving limb shift and return semantics.
Warning-free kbuild compile; symbol parity with pristine oracle; no undefined symbols; zero panic/unwrap relocations.

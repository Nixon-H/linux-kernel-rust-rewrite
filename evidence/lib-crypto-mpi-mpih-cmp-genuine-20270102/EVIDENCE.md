# lib/crypto/mpi/mpih-cmp.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/lib/crypto/mpi/mpih-cmp.c.rs`
Patch: `kernel-integration/linux-7.3.7/0356-lib-crypto-mpi-mpih-cmp-genuine-rust.patch`

Source-level Rust implementation of `mpihelp_cmp`, preserving backward limb scan and comparison semantics.
Warning-free kbuild compile; symbol parity with pristine oracle; no undefined symbols; zero panic/unwrap relocations.

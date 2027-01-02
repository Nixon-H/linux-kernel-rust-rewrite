# lib/crypto/arc4.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/lib/crypto/arc4.c.rs`
Patch: `kernel-integration/linux-7.3.7/0366-lib-crypto-arc4-genuine-rust.patch`

Source-level Rust implementation of `arc4_setkey` and `arc4_crypt`, preserving ARC4 state and cipher semantics.
Warning-free kbuild compile; symbol and undefined symbol parity with pristine oracle; zero panic/unwrap relocations.

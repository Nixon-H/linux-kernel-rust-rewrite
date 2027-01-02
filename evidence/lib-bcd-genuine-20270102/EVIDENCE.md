# lib/bcd.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/lib/bcd.c.rs`
Patch: `kernel-integration/linux-7.3.7/0298-lib-bcd-genuine-rust.patch`

Source-level Rust implementations of `_bcd2bin` and `_bin2bcd`. Warning-free
kbuild compile; no undefined symbols; zero panic/unwrap relocations.

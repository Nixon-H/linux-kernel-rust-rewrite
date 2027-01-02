# lib/check_signature.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/lib/check_signature.c.rs`
Patch: `kernel-integration/linux-7.3.7/0293-lib-check_signature-genuine-rust.patch`

Source-level Rust implementation of `check_signature` using volatile byte
reads. Warning-free kbuild compile; no undefined symbols; zero panic/unwrap
relocations.

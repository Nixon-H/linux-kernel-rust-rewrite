# lib/argv_split.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/lib/argv_split.c.rs`
Patch: `kernel-integration/linux-7.3.7/0299-lib-argv_split-genuine-rust.patch`

Source-level Rust implementations of `argv_free` and `argv_split`. Warning-free
kbuild compile; undefined symbols match the C oracle; zero panic/unwrap
relocations.

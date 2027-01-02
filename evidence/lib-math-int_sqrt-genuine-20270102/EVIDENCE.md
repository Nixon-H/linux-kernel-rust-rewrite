# lib/math/int_sqrt.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/lib/math/int_sqrt.c.rs`
Patch: `kernel-integration/linux-7.3.7/0369-lib-math-int_sqrt-genuine-rust.patch`

Source-level Rust implementation of `int_sqrt`, preserving the shift-and-subtract integer square root algorithm.
Warning-free kbuild compile; symbol parity with pristine oracle; no undefined symbols; zero panic/unwrap relocations.

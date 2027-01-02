# lib/math/lcm.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/lib/math/lcm.c.rs`
Patch: `kernel-integration/linux-7.3.7/0355-lib-math-lcm-genuine-rust.patch`

Source-level Rust implementation of `lcm` and `lcm_not_zero`, preserving zero handling and gcd delegation.
Warning-free kbuild compile; symbol and undefined symbol parity with pristine oracle; zero panic/unwrap relocations.

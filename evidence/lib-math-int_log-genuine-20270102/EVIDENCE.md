# lib/math/int_log.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/lib/math/int_log.c.rs`
Patch: `kernel-integration/linux-7.3.7/0371-lib-math-int_log-genuine-rust.patch`

Source-level Rust implementation of `intlog2` and `intlog10`, preserving lookup-table and interpolation arithmetic.
Warning-free kbuild compile; symbol parity with pristine oracle; no undefined symbols; zero panic/unwrap relocations.

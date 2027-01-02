# lib/debug_locks.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/lib/debug_locks.c.rs`
Patch: `kernel-integration/linux-7.3.7/0368-lib-debug_locks-genuine-rust.patch`

Source-level Rust implementation of the debug_locks globals and `debug_locks_off()`.
Warning-free kbuild compile; symbol and undefined symbol parity with pristine oracle; zero panic/unwrap relocations.

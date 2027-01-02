# lib/cmpxchg-emu.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/lib/cmpxchg-emu.c.rs`
Patch: `kernel-integration/linux-7.3.7/0300-lib-cmpxchg-emu-genuine-rust.patch`

Source-level Rust implementation of `cmpxchg_emu_u8` built on a 32-bit atomic
compare-exchange. Warning-free kbuild compile; no undefined symbols; zero
panic/unwrap relocations.

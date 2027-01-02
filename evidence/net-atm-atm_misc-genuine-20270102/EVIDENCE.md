# net/atm/atm_misc.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/net/atm/atm_misc.c.rs`
Patch: `kernel-integration/linux-7.3.7/0312-net-atm-atm_misc-genuine-rust.patch`

Source-level Rust implementation of `atm_charge` using atomic operations and explicit socket/vcc layout structures.
Warning-free baseline kbuild compile; no undefined symbols matching oracle; zero panic/unwrap relocations.

# lib/stmp_device.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/lib/stmp_device.c.rs`
Patch: `kernel-integration/linux-7.3.7/0374-lib-stmp_device-genuine-rust.patch`

Source-level Rust implementation of `stmp_reset_block` and the clear/poll helper, preserving MMIO sequencing and timeout behavior.
Warning-free kbuild compile; symbol and undefined symbol parity with pristine oracle; zero panic/unwrap relocations.

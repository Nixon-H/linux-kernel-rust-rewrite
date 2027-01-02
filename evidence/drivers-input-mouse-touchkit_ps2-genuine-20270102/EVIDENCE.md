# drivers/input/mouse/touchkit_ps2.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/drivers/input/mouse/touchkit_ps2.c.rs`
Patch: `kernel-integration/linux-7.3.7/0386-drivers-input-mouse-touchkit_ps2-genuine-rust.patch`

Source-level Rust implementation of `touchkit_ps2_detect` and the packet handler, preserving probe, property setup, and input-event behavior.
Warning-free kbuild compile; symbol and undefined symbol parity with pristine oracle; zero panic/unwrap relocations.

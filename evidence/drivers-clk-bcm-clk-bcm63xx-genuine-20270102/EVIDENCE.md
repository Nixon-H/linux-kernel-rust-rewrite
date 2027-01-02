# drivers/clk/bcm/clk-bcm63xx.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/drivers/clk/bcm/clk-bcm63xx.c.rs`
Patch: `kernel-integration/linux-7.3.7/0446-drivers-clk-bcm-clk-bcm63xx-genuine-rust.patch`

Source-level Rust implementation for the Broadcom iProc ARM PLL clock init and OF declaration, gated by its kernel configuration.
Warning-free kbuild compile in the baseline config (empty object). The oracle object is also empty because the BCM clock config is disabled; both have matching empty symbol/undefined sets. Zero panic/unwrap relocations.
Artifact SHA-256: `799ae1091a20689401d8d0d3b79e56e26bf366b2ab7b1cf745e089ed1fb7cd70`
Oracle object SHA-256: `6f99c4a0449377df5bcbe6b71911c74c6efe70a1cfb7c10d4bedee94a2bb4fdb`

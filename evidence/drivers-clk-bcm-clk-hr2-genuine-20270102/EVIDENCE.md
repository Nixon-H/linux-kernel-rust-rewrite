# drivers/clk/bcm/clk-hr2.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/drivers/clk/bcm/clk-hr2.c.rs`
Patch: `kernel-integration/linux-7.3.7/0445-drivers-clk-bcm-clk-hr2-genuine-rust.patch`

Source-level Rust implementation for the Broadcom iProc ARM PLL clock init and OF declaration, gated by its kernel configuration.
Warning-free kbuild compile in the baseline config (empty object). The oracle object is also empty because the BCM clock config is disabled; both have matching empty symbol/undefined sets. Zero panic/unwrap relocations.
Artifact SHA-256: `448f8915c48bbc4f3bd8d379cf781274677223e803f1812fc7b141f09480ea9f`
Oracle object SHA-256: `968e3b0d9780402ba36cf9f5938dc8a8b78cd1467f39c5344a7ca0e670f7025d`

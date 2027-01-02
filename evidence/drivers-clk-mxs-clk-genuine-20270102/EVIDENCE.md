# drivers/clk/mxs/clk.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/drivers/clk/mxs/clk.c.rs`
Patch: `kernel-integration/linux-7.3.7/0304-drivers-clk-mxs-clk-genuine-rust.patch`

Source-level Rust implementation of `mxs_clk_wait` and the `mxs_lock` object.
Warning-free kbuild compile; undefined symbol `jiffies` matches the C oracle;
zero panic/unwrap relocations.

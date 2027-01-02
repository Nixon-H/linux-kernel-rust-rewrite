# drivers/base/firmware_loader/builtin/main.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/drivers/base/firmware_loader/builtin/main.c.rs`
Integrated file: `drivers/base/firmware_loader/builtin/main_rust.rs`
Patch: `kernel-integration/linux-7.3.7/0277-firmware-builtin-main-genuine-rust.patch`

Source-level Rust implementation of the builtin firmware lookup helpers, guarded
by `cfg(CONFIG_FW_LOADER)` exactly as upstream. Baseline-137 has
`CONFIG_FW_LOADER=n`, so both the C oracle and the Rust object are empty.
Verified:
- warning-free kbuild compile
- identical empty symbol table and undefined set
- zero panic/unwrap relocations

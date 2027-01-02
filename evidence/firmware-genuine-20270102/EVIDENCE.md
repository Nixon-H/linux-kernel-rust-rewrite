# drivers/base/firmware.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/drivers/base/firmware.c.rs`
Integrated file: `drivers/base/firmware_rust.rs`
Patch: `kernel-integration/linux-7.3.7/0268-firmware-genuine-rust.patch`

Source-level Rust implementation of `firmware_init()` and the GPL-exported `firmware_kobj` pointer.
Verified against the reconstructed Linux 7.3.7 tree with baseline-137 configuration:
- warning-free kbuild compile
- same defined symbols and export marker (`firmware_init`, `firmware_kobj`,
  `__export_symbol_firmware_kobj`) and same undefined symbol (`kobject_create_and_add`) as C oracle
- zero panic/unwrap relocations

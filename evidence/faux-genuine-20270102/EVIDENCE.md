# drivers/base/faux.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/drivers/base/faux.c.rs`
Integrated file: `drivers/base/faux_rust.rs`
Patch: `kernel-integration/linux-7.3.7/0276-faux-genuine-rust.patch`

Source-level Rust implementation of the faux bus device creation/destruction and
bus initialisation helpers.
Verified against the reconstructed Linux 7.3.7 tree with baseline-137 configuration:
- warning-free kbuild compile (`make O=build LLVM=1 drivers/base/faux_rust.o`)
- defined exported symbols and GPL export markers match the C oracle
- undefined symbols identical (16 symbols, including the cached kmalloc, root
  device, bus and driver registration helpers)
- zero panic/unwrap relocations

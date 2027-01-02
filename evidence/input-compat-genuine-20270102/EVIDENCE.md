# drivers/input/input-compat.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/drivers/input/input-compat.c.rs`
Integrated file: `drivers/input/input-compat_rust.rs`
Patch: `kernel-integration/linux-7.3.7/0271-input-compat-genuine-rust.patch`

Source-level Rust implementation of the native-word (`CONFIG_COMPAT=n`) input
usercopy wrappers and `input_bits_to_string()`.
Verified against the reconstructed Linux 7.3.7 tree with baseline-137 configuration:
- warning-free kbuild compile (`make O=build LLVM=1 drivers/input/input-compat_rust.o`)
- defined symbols `input_event_from_user`, `input_event_to_user`,
  `input_ff_effect_from_user`, `input_bits_to_string` (T) and their GPL export markers match the C oracle
- undefined symbols identical: `_copy_from_user`, `_copy_to_user`, `snprintf`
- usercopy sizes (24 for `struct input_event`, 48 for `struct ff_effect`) match the oracle
- zero panic/unwrap relocations

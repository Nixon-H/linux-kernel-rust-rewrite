# drivers/base/transport_class.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/drivers/base/transport_class.c.rs`
Integrated file: `drivers/base/transport_class_rust.rs`
Patch: `kernel-integration/linux-7.3.7/0275-transport-class-genuine-rust.patch`

Source-level Rust implementation of transport class registration, anonymous
transport classes and the setup/add/configure/remove/destroy triggers.
Verified against the reconstructed Linux 7.3.7 tree with baseline-137 configuration
(`CONFIG_SYSFS=n`, so sysfs group helpers are the upstream no-op stubs):
- warning-free kbuild compile (`make O=build LLVM=1 drivers/base/transport_class_rust.o`)
- defined exported symbols and GPL export markers match the C oracle
- undefined symbols identical (11 attribute_container/class/put_device symbols)
- zero panic/unwrap relocations

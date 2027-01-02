# drivers/base/container.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/drivers/base/container.c.rs`
Integrated file: `drivers/base/container_rust.rs`
Patch: `kernel-integration/linux-7.3.7/0270-container-genuine-rust.patch`

Source-level Rust implementation of the container bus type (`container_subsys`),
its `online`/`offline` callbacks and `container_dev_init()`.
Verified against the reconstructed Linux 7.3.7 tree with baseline-137 configuration:
- warning-free kbuild compile (`make O=build LLVM=1 drivers/base/container_rust.o`)
- defined symbols `container_dev_init` (T), `container_subsys` (R, 168 bytes) match the C oracle
- undefined symbols identical: `_printk`, `subsys_system_register`
- `container_offline` reads the callback at the same `struct container_dev` offset 0x1d0
- zero panic/unwrap relocations

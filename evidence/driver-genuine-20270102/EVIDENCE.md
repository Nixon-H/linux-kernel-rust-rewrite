# drivers/base/driver.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/drivers/base/driver.c.rs`
Integrated file: `drivers/base/driver_rust.rs`
Patch: `kernel-integration/linux-7.3.7/0273-driver-genuine-rust.patch`

Source-level Rust implementation of the driver-core device iteration, sysfs
attribute helpers and driver registration functions.
Verified against the reconstructed Linux 7.3.7 tree with baseline-137 configuration
(`CONFIG_SYSFS=n`, so sysfs file/group helpers are the upstream no-op stubs):
- warning-free kbuild compile (`make O=build LLVM=1 drivers/base/driver_rust.o`)
- defined symbols and GPL export markers match the C oracle
- undefined symbols identical (11 symbols: `_printk`, `bus_add_driver`, `bus_is_registered`,
  `bus_remove_driver`, `deferred_probe_extend_timeout`, `driver_find`, `get_device`,
  `klist_iter_exit`, `klist_iter_init_node`, `klist_next`, `kobject_uevent`)
- klist device iteration and registration control flow match the oracle disassembly
- zero panic/unwrap relocations

# drivers/base/init.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/drivers/base/init.c.rs`
Integrated file: `drivers/base/init_rust.rs`
Patch: `kernel-integration/linux-7.3.7/0267-driver-init-genuine-rust.patch`

The object transcription was replaced by a source-level `driver_init()` calling the same
driver-model init helpers in upstream order. Compiled warning-free against the reconstructed
Linux 7.3.7 tree with the baseline-137 configuration:
- exported symbol: `driver_init` (T)
- undefined symbols identical to the C oracle (bdi_init, buses_init, classes_init,
  container_dev_init, cpu_dev_init, devices_init, faux_bus_init, firmware_init,
  noop_backing_dev_info, platform_bus_init, software_node_init)
- zero panic/unwrap relocations
- call sequence matches the C oracle (10 call targets)

# drivers/tty/serial/serial_ctrl.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/drivers/tty/serial/serial_ctrl.c.rs`
Patch: `kernel-integration/linux-7.3.7/0450-drivers-tty-serial-serial-ctrl-genuine-rust.patch`

Source-level Rust implementation of the serial-core controller device driver, port registration pass-throughs, init/exit hooks, and module metadata.
Warning-free kbuild compile; oracle global/undefined symbol parity; matching device_driver data layout, modinfo metadata, and probe/remove behavior; zero panic/unwrap relocations.
Artifact SHA-256: `0d3c574cb1ff66dc17f9a1fc6831528abf3aa0668446f5bf58683e2054b82c51`
Oracle object SHA-256: `00ee7381fb9467ba9af18e8a30033a74d083ee64767d7ed234d2ad7ac8180021`

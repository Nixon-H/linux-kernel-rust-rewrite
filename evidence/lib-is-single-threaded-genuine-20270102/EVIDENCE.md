# lib/is_single_threaded.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/lib/is_single_threaded.c.rs`
Patch: `kernel-integration/linux-7.3.7/0420-lib-is-single-threaded-genuine-rust.patch`

Source-level Rust implementation of single-threaded task-group detection with the pristine task/signal/mm layout offsets and RCU preempt-count composition.
Warning-free kbuild compile; oracle symbol/undefined parity; zero panic/unwrap relocations.
Artifact SHA-256: `754118607991724ff2e7bae4ac29390721e79735959e9defdc232aa8b8470604`
Oracle object SHA-256: `d91d834d4f55cd63643a4e8f41756af7f761042bdbcf13bc3310cc7601c63a3b`

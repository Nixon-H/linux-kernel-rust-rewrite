# fs/fs_pin.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/fs/fs_pin.c.rs`
Integrated file: `fs/fs_pin_rust.rs`
Patch: `kernel-integration/linux-7.3.7/0280-fs-pin-genuine-rust.patch`

Source-level Rust implementation of mount pinning (`pin_insert`, `pin_remove`,
`pin_kill`, `mnt_pin_kill`, `group_pin_kill`). Warning-free kbuild compile;
undefined symbols match the C oracle exactly; exported symbols present;
zero panic/unwrap relocations.

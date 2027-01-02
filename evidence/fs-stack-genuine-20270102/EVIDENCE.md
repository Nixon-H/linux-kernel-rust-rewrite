# fs/stack.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/fs/stack.c.rs`
Integrated file: `fs/stack_rust.rs`
Patch: `kernel-integration/linux-7.3.7/0289-fs-stack-genuine-rust.patch`

Source-level Rust implementation of the fsstack inode size and attribute copy helpers. Warning-free kbuild compile; defined symbols and undefined set match the C oracle; zero panic/unwrap relocations.

Correction: preserved `FS_I_CTIME_QUERIED` masking (`0x7fffffff`) before `inode_set_ctime_to_ts`, and used acquire/release atomic `i_size` accesses.

# fs/fs_dirent.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/fs/fs_dirent.c.rs`
Integrated file: `fs/fs_dirent_rust.rs`
Patch: `kernel-integration/linux-7.3.7/0280-fs-fs_dirent-genuine-rust.patch`

Source-level Rust implementation of the on-disk file type conversions with
the upstream lookup tables and GPL export markers. Warning-free kbuild compile;
defined symbols match the C oracle; zero panic/unwrap relocations.

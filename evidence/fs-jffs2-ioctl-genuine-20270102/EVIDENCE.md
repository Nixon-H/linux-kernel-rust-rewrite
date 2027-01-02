# fs/jffs2/ioctl.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/fs/jffs2/ioctl.c.rs`
Patch: `kernel-integration/linux-7.3.7/0351-fs-jffs2-ioctl-genuine-rust.patch`

Source-level Rust implementation of `jffs2_ioctl` returning `-ENOTTY`.
Warning-free kbuild compile; symbol set `jffs2_ioctl` matches oracle; no undefined symbols; zero panic/unwrap relocations.

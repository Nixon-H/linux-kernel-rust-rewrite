# fs/bad_inode.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/fs/bad_inode.c.rs`
Patch: `kernel-integration/linux-7.3.7/0453-fs-bad-inode-genuine-rust.patch`

Source-level Rust implementation of bad-inode operations, bad-file operations, export metadata, and the three exported kernel helpers.
Warning-free kbuild compile; oracle undefined symbol and export/addressable metadata parity; matching inode/file ops tables; zero panic/unwrap relocations.
Artifact SHA-256: `5e03802c7c099ea41592f678cfc12544d5c42c667f13744fb8cd939bc23e9b89`
Oracle object SHA-256: `dc999be2a907fcf9f778cf3e712003b0c5a526cb7235958d6263af3cabf04312`

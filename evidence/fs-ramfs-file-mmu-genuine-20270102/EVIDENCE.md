# fs/ramfs/file-mmu.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/fs/ramfs/file-mmu.c.rs`
Integrated file: `fs/ramfs/file-mmu_rust.rs`
Patch: `kernel-integration/linux-7.3.7/0286-fs-ramfs-file-mmu-genuine-rust.patch`

Source-level Rust implementation of the ramfs file and inode operation tables
and the MMU get_unmapped_area wrapper. Warning-free kbuild compile; data
symbols and undefined set match the C oracle; zero panic/unwrap relocations.

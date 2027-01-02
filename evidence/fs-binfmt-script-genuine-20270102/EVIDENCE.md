# fs/binfmt_script.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/fs/binfmt_script.c.rs`
Patch: `kernel-integration/linux-7.3.7/0452-fs-binfmt-script-genuine-rust.patch`

Source-level Rust implementation of the script binary format loader, parser helpers, init/exit registration, and module metadata.
Warning-free kbuild compile; oracle undefined symbol and export/addressable metadata parity; matching script format data layout and initcall registration; zero panic/unwrap relocations.
Artifact SHA-256: `a18da645ff57f7dbf88ea43b7ef0ee68dcc8fcd1f182e41fe360eeb233218886`
Oracle object SHA-256: `2de5c434cc9f2fdc5f5e6d5a58e50f00a7229fff01e4d85f803f2faa902b3c4f`

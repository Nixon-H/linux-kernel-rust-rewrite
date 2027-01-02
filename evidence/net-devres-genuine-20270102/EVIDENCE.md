# net/devres.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/net/devres.c.rs`
Integrated file: `net/devres_rust.rs`
Patch: `kernel-integration/linux-7.3.7/0285-net-devres-genuine-rust.patch`

Source-level Rust implementation of the devres network allocation and
registration helpers. Warning-free kbuild compile; defined symbols and
undefined set match the C oracle; zero panic/unwrap relocations.

# net/9p/trans_common.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/net/9p/trans_common.c.rs`
Patch: `kernel-integration/linux-7.3.7/0353-net-9p-trans_common-genuine-rust.patch`

Source-level Rust implementation of `p9_release_pages` with the upstream null check and folio release logic.
Warning-free kbuild compile; symbol and undefined symbol parity with pristine oracle; zero panic/unwrap relocations.

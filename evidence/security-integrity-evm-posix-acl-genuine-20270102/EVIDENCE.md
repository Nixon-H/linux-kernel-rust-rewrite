# security/integrity/evm/evm_posix_acl.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/security/integrity/evm/evm_posix_acl.c.rs`
Patch: `kernel-integration/linux-7.3.7/0307-security-integrity-evm-posix-acl-genuine-rust.patch`

Source-level Rust implementation of `posix_xattr_acl`. Warning-free kbuild
compile; undefined symbols `strlen` and `strncmp` match the C oracle; zero
panic/unwrap relocations.

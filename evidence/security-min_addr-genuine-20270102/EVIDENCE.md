# security/min_addr.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/security/min_addr.c.rs`
Integrated file: `security/min_addr_rust.rs`
Patch: `kernel-integration/linux-7.3.7/0288-security-min_addr-genuine-rust.patch`

Source-level Rust implementation of the mmap minimum-address sysctl handler. Warning-free kbuild compile; defined symbols and undefined set match the C oracle; zero panic/unwrap relocations.

Correction: retained `.initcall0.init` registration for `mmap_min_addr_init` so the boot initcall initializes `mmap_min_addr`.

Initcall record uses the PREL32 `.long mmap_min_addr_init - .` form in `.initcall0.init` (4 bytes), matching `CONFIG_HAVE_ARCH_PREL32_RELOCATIONS`.

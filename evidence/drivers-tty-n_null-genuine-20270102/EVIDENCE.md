# drivers/tty/n_null.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/drivers/tty/n_null.c.rs`
Integrated file: `drivers/tty/n_null_rust.rs`
Patch: `kernel-integration/linux-7.3.7/0290-drivers-tty-n_null-genuine-rust.patch`

Source-level Rust implementation of the null line discipline with read/write
stubs and init/exit registration. Warning-free kbuild compile; undefined
symbols (`tty_register_ldisc`, `tty_unregister_ldisc`) match the C oracle;
zero panic/unwrap relocations.

Correction: retained `.initcall6.init` registration for `n_null_init`.

Initcall record uses the PREL32 `.long n_null_init - .` form in `.initcall6.init` (4 bytes), matching `CONFIG_HAVE_ARCH_PREL32_RELOCATIONS`.

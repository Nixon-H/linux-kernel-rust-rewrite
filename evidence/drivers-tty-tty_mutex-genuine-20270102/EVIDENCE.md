# drivers/tty/tty_mutex.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/drivers/tty/tty_mutex.c.rs`
Integrated file: `drivers/tty/tty_mutex_rust.rs`
Patch: `kernel-integration/linux-7.3.7/0287-drivers-tty-tty_mutex-genuine-rust.patch`

Source-level Rust implementation of tty legacy mutex locking and reference handling. Warning-free kbuild compile; defined symbols and undefined set match the C oracle; zero panic/unwrap relocations.

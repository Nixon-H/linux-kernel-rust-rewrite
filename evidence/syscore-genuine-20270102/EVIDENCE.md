# drivers/base/syscore.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/drivers/base/syscore.c.rs`
Integrated file: `drivers/base/syscore_rust.rs`
Patch: `kernel-integration/linux-7.3.7/0272-syscore-genuine-rust.patch`

Source-level Rust implementation of `register_syscore()`, `unregister_syscore()`
and `syscore_shutdown()` for the `CONFIG_PM_SLEEP=n` migration configuration,
including the upstream list insertion/deletion and shutdown-callback traversal.
Verified against the reconstructed Linux 7.3.7 tree with baseline-137 configuration:
- warning-free kbuild compile (`make O=build LLVM=1 drivers/base/syscore_rust.o`)
- defined symbols and GPL export markers match the C oracle
- undefined symbols identical: `_printk`, `initcall_debug`, `mutex_lock`, `mutex_unlock`
- list mutation and shutdown traversal disassembly match the oracle's inline compositions
- zero panic/unwrap relocations

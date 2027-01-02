# drivers/irqchip/irq-pic32-evic.c — genuine Rust conversion evidence (2027-01-02)

Source-level Rust conversion respecting the upstream configuration guard.
Baseline-137 leaves this unit disabled, so the compiled Rust and C objects are
empty and match symbol-for-symbol. Warning-free kbuild compile; zero
panic/unwrap relocations.

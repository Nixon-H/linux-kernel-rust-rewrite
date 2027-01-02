# lib/ratelimit.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/lib/ratelimit.c.rs`
Patch: `kernel-integration/linux-7.3.7/0418-lib-ratelimit-genuine-rust.patch`

Source-level Rust implementation of rate limiting using the pristine struct layout, raw spinlock irqsave flow, atomic counters, and deferred printk path.
Warning-free kbuild compile; oracle symbol/undefined parity; zero panic/unwrap relocations.
Artifact SHA-256: `a4e3abfbc7b1de523d00ffb7105b4e6813ff5fb7cb1e9103fedfbb32512e6b94`
Oracle object SHA-256: `f1093917c49f4aeeec64356f81a8c655bc2a2b8fc664ec2466a3dfb865f956c2`

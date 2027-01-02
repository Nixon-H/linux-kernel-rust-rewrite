# lib/seq_buf.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/lib/seq_buf.c.rs`
Patch: `kernel-integration/linux-7.3.7/0425-lib-seq-buf-genuine-rust.patch`

Source-level Rust implementation of seq_buf printf/puts/putbuf/path/user/hex-dump functionality with pristine struct layout and C va_list handling.
Warning-free kbuild compile; oracle symbol/undefined parity; zero panic/unwrap relocations.
Artifact SHA-256: `7784c522fededf84e5f8a568b28a85036b806a440877f6c9e53b04a901515eb1`
Oracle object SHA-256: `9c72b3b8ad95cbc469a8cfe8095341096f7d4e5ea8430d61548cd2a3827fe88b`

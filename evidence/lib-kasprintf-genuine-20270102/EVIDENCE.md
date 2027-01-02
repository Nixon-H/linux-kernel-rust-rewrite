# lib/kasprintf.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/lib/kasprintf.c.rs`
Patch: `kernel-integration/linux-7.3.7/0424-lib-kasprintf-genuine-rust.patch`

Source-level Rust implementation of kernel asprintf helpers using C-compatible va_list handling and allocator/string primitives.
Warning-free kbuild compile; oracle symbol/undefined parity; zero panic/unwrap relocations.
Artifact SHA-256: `912060aa0d0c3ce4913894fc775bf921e30eaead9855e01bc3ec677094913167`
Oracle object SHA-256: `1f6a4d37d4bb17c151fb7a06af5fb872f8929d68211e9ecdc7d9608076f80d71`

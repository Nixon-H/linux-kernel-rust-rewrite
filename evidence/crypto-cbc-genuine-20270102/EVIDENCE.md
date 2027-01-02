# crypto/cbc.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/crypto/cbc.c.rs`
Patch: `kernel-integration/linux-7.3.7/0454-crypto-cbc-genuine-rust.patch`

Source-level Rust implementation of the CBC linear skcipher template, including segment/in-place encrypt and decrypt paths, IV handling, template creation, registration, and module metadata.
Extended-config oracle path: enabled `CONFIG_CRYPTO*` options in both `build` and `oracle_build` configs, rebuilt the Rust bindings, and compiled the pristine `crypto/cbc.o` oracle with `make O=... crypto/cbc.o`.
Warning-free kbuild compile; oracle undefined symbol parity; matching initcall/addressable/modinfo/data metadata; zero panic/unwrap relocations.
Artifact SHA-256: `ad6a79afe71e6bb97e76adb91aa6f8d23b6e5275445e165f50f765cbb3363e16`
Oracle object SHA-256: `d1b113e4f841f3c336c3ebd59d3d22485495bc118abc469d9767860063ebb72b`

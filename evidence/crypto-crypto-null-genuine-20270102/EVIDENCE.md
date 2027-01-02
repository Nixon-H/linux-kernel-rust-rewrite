# crypto/crypto_null.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/crypto/crypto_null.c.rs`
Patch: `kernel-integration/linux-7.3.7/0455-crypto-crypto-null-genuine-rust.patch`

Source-level Rust implementation of the null hash and null skcipher algorithms, callbacks, registration init/exit, and module metadata.
Extended-config oracle path: enabled `CONFIG_CRYPTO` and `CONFIG_CRYPTO_NULL`, added the hash and scatterwalk crypto headers to the Rust bindings helper, and compiled the pristine `crypto/crypto_null.o` oracle on demand.
Warning-free kbuild compile; oracle undefined symbol parity; matching initcall/addressable/modinfo/data metadata; zero panic/unwrap relocations.
Artifact SHA-256: `c041fc098f50837a016cdc4b4373e84d6ecb0c8e4661777b8f8bc24f16ba14d5`
Oracle object SHA-256: `ad754d32fdd6474bd6bf8b32730eb2f74f1cb527dfd87812e34475574a1683dc`

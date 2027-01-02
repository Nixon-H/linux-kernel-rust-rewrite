# net/core/hotdata.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/net/core/hotdata.c.rs`
Patch: `kernel-integration/linux-7.3.7/0460-net-core-hotdata-genuine-rust.patch`

Source-level Rust implementation of the network hot-path data object and aligned network data object.
Extended-config oracle path: compiled pristine `net/core/hotdata.o` under CONFIG_NET/INET/IPV6.
Warning-free kbuild compile; oracle export/addressable metadata parity; matching cacheline alignment, data layout, and exported object size; zero panic/unwrap relocations.
Artifact SHA-256: `908e3002d1f97a6a1389cc9692822db740f2cb694844fd57e78c40b82c121756`
Oracle object SHA-256: `ccce3a7c36ebd02147639ed43e86f10ca0b4ca13047558f1f06226bd408ddf6c`

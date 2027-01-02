# net/ipv6/exthdrs_core.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/net/ipv6/exthdrs_core.c.rs`
Patch: `kernel-integration/linux-7.3.7/0459-net-ipv6-exthdrs-core-genuine-rust.patch`

Source-level Rust implementation of IPv6 extension-header classification, skipping, TLV scanning, and header-walk helpers.
Extended-config oracle path: enabled `CONFIG_NET`, `CONFIG_INET`, and `CONFIG_IPV6`, added the IPv6 headers to the Rust bindings helper, and compiled the pristine `net/ipv6/exthdrs_core.o` oracle on demand.
Warning-free kbuild compile; oracle undefined-symbol and export/addressable metadata parity; zero panic/unwrap relocations.
Artifact SHA-256: `9ab4d981d1271939e50de693a46c407e69b92392c94a2d9ee0ac932d771932dc`
Oracle object SHA-256: `c5555898d0dc7e20b5ce8f4c1cb80e2a453367d1ba681b78420877ade22ba283`

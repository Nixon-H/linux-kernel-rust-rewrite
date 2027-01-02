# net/ipv6/ip6_checksum.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/net/ipv6/ip6_checksum.c.rs`
Integrated file: `net/ipv6/ip6_checksum_rust.rs`
Patch: `kernel-integration/linux-7.3.7/0292-net-ipv6-ip6_checksum-genuine-rust.patch`

Source-level Rust implementation of `udp6_set_csum` including IPv6 pseudo-header
checksum folding and local checksum-offload adjustment. Warning-free kbuild
compile; undefined symbol (`csum_partial`) matches the C oracle; zero
panic/unwrap relocations.

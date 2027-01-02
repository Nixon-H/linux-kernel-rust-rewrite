# net/ipv6/ip6_icmp.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/net/ipv6/ip6_icmp.c.rs`
Integrated file: `net/ipv6/ip6_icmp_rust.rs`
Patch: `kernel-integration/linux-7.3.7/0278-ip6-icmp-genuine-rust.patch`

Source-level Rust implementation of `icmpv6_ndo_send()`, guarded by
`cfg(all(CONFIG_IPV6, CONFIG_NF_NAT))` exactly as upstream. Baseline-137 leaves
both options unset, so the C oracle and Rust object are both empty.
Verified:
- warning-free kbuild compile
- identical empty symbol table and undefined set
- zero panic/unwrap relocations

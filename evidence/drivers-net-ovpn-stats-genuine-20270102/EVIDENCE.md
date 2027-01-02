# drivers/net/ovpn/stats.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/drivers/net/ovpn/stats.c.rs`
Patch: `kernel-integration/linux-7.3.7/0317-drivers-net-ovpn-stats-genuine-rust.patch`

Source-level Rust implementation of `ovpn_peer_stats_init` using atomic stores.
Warning-free kbuild compile; no undefined symbols; zero panic/unwrap relocations.

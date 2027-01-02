# drivers/virtio/virtio_anchor.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/drivers/virtio/virtio_anchor.c.rs`
Patch: `kernel-integration/linux-7.3.7/0303-drivers-virtio-virtio_anchor-genuine-rust.patch`

Source-level Rust implementation of the Virtio memory-access callbacks. Warning-free
kbuild compile; exported symbols match the C oracle; zero panic/unwrap
relocations.

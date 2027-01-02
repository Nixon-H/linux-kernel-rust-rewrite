# drivers/base/map.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/drivers/base/map.c.rs`
Integrated file: `drivers/base/map_rust.rs`
Patch: `kernel-integration/linux-7.3.7/0274-map-genuine-rust.patch`

Source-level Rust implementation of the kobject dev_t map: `kobj_map()`,
`kobj_unmap()`, `kobj_lookup()` and `kobj_map_init()`.
Verified against the reconstructed Linux 7.3.7 tree with baseline-137 configuration:
- warning-free kbuild compile (`make O=build LLVM=1 drivers/base/map_rust.o`)
- defined symbols `kobj_map`, `kobj_unmap`, `kobj_lookup`, `kobj_map_init` (T) match the C oracle
- undefined symbols identical: `__kmalloc_cache_noprof`, `__kmalloc_noprof`,
  `kfree`, `kmalloc_caches`, `mutex_lock`, `mutex_unlock`
- `kzalloc` cache indices (11 for 0x800, 6 for 0x38) and GFP flags match the oracle
- zero panic/unwrap relocations

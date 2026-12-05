# xxhash migration evidence

`lib/xxhash.c` is implemented by canonical pure-Rust source `kernel-rust/lib/xxhash.c.rs`; the original C implementation was removed and `obj-$(CONFIG_XXHASH)` now builds `xxhash_rust.o`. There is no C fallback implementation and no C export shim.

Rust implements the complete xxh32 and xxh64 arithmetic, little-endian unaligned input encoding, streaming reset/update/digest buffering, total-length wrapping, null-input `-EINVAL` behavior, ABI-compatible `struct xxh64_state`, module metadata, and all five upstream plain exports. `linux/xxhash.h` was added to bindgen inputs so the exported function signatures and state layout are type-checked against the upstream C ABI.

## Validation

- Warning-free kernel/module build; `bzImage` build `#91`.
- QEMU reached `INITRAMFS_TESTS_COMPLETE`.
- Embedded `xxhash_rust` KUnit passed 3/3: independent xxh32/xxh64 reference vectors, streaming versus one-shot digests across chunk boundaries and lengths crossing the 32-byte state buffer, null-input error behavior, and deliberately unaligned inputs.
- Exactly five plain exports are present: `xxh32`, `xxh64`, `xxh64_reset`, `xxh64_update`, `xxh64_digest`.
- Canonical/tested source sha256 `65396c36feca3e1f8de6068483236c3aa7bc19da15cc3a3c6cf572901ae4dfe9`.
- Patch `0050-xxhash-rust.patch` reconstructs the tested integration tree with zero differences.
- Final log scan found no kernel WARNING, BUG, Oops, panic, or failing-KUnit report. `panic=-1` is a command-line parameter, test names containing `noops` are benign, and the intentional upstream `rbtree_test` module-load artifact is previously documented.

Scope remains narrow x86-64 tiny QEMU/KUnit validation. Big-endian runtime behavior, broad consumer stress, crypto-testmgr coverage when enabled, non-x86 runtime behavior, production readiness, and performance parity are not claimed.

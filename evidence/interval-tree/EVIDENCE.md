# interval_tree migration evidence

`lib/interval_tree.c` is implemented by canonical pure-Rust source `kernel-rust/lib/interval_tree.c.rs`; the original C implementation was removed and `obj-$(CONFIG_INTERVAL_TREE)` now builds `interval_tree_rust.o`. There is no C fallback implementation and no C export shim.

Rust implements the complete augmented interval-tree insertion/removal machinery, cached-leftmost handling, subtree search, overlap iteration, conditional span iteration, union-aliased span advance behavior, rbtree parent/color manipulation, ABI, and export metadata. The implementation uses the already verified Rust rbtree implementation's exported insertion/erase rebalancing primitives, just as upstream interval tree uses generic rbtree primitives; no interval-tree algorithm is delegated to C. The trivial intrusive-node link initialization is also implemented locally in Rust.

The patch additionally makes the upstream `INTERVAL_TREE_TEST` Kconfig entry select `INTERVAL_TREE_SPAN_ITER`. This test-harness configuration change does not alter production interval-tree behavior; it enables validation of the conditional span-iterator implementation and exports.

## Validation

- Warning-free final kernel/module build; `bzImage` build `#105`.
- QEMU reached `INITRAMFS_TESTS_COMPLETE`.
- Embedded `interval_tree_rust` KUnit passed 3/3:
  - fixed edge insertion/query/removal, including duplicate starts and a `ULONG_MAX` endpoint;
  - deterministic pseudo-random insertion, exact linear-oracle query comparison, augmentation validation, and complete removal;
  - duplicate intervals and deep removal/rebalancing.
- The unchanged upstream `interval_tree_test` module executed its insert/remove, search, iteration, and span-iteration phases. The span phase compares greedy hole/used spans against maple-tree state and emitted no warning. Its `insmod: Resource temporarily unavailable` message is the intentional upstream `-EAGAIN` self-unload artifact, matching the documented rbtree harness pattern.
- Exactly the eight configuration-correct GPL exports are present: `interval_tree_insert`, `interval_tree_remove`, `interval_tree_subtree_search`, `interval_tree_iter_first`, `interval_tree_iter_next`, `interval_tree_span_iter_first`, `interval_tree_span_iter_next`, and `interval_tree_span_iter_advance`.
- Canonical/tested source sha256 `728dd58b6a4a283012f8ed2af1e7b8f4dfacd51631799801f3d8cc07f6848d5f`.
- Patch `0054-interval-tree-rust.patch` reconstructs the tested integration tree with zero differences (`reconstruction.diff` is empty).
- Final log scan found zero kernel `WARNING`, `BUG:`, `Oops`, panic, or positive failing-KUnit counts.

## Configuration and scope limitations

Validation is the recorded tiny x86-64 Linux 7.3.7 QEMU/KUnit configuration with `CONFIG_INTERVAL_TREE=y`, `CONFIG_INTERVAL_TREE_SPAN_ITER=y`, and `CONFIG_INTERVAL_TREE_TEST=m`. The nested environment does not provide meaningful multi-core stress validation. Broad consumer stress, allocation-failure injection, lockdep/KCSAN validation, non-x86 behavior, production readiness, and performance parity are not claimed. The implementation is nevertheless complete for both configuration-conditional upstream export families.

# Red-black tree migration evidence

Scope: Linux 7.3.7, tiny x86-64 QEMU/KUnit configuration only.

`lib/rbtree.c` is replaced by `kernel-rust/lib/rbtree.c.rs`. This is a genuine Rust implementation of insertion rebalancing, structural erase, erase-color rebalancing, linked-node erase, augmented insertion support, logical iteration, node replacement including RCU publication ordering, and postorder traversal. There is no C fallback or C export shim.

Validation recorded here:

- warning-free kernel/module build; `bzImage` produced
- embedded `rbtree_rust` KUnit: pass 2, fail 0
- upstream `rbtree_test` module executed its non-augmented and augmented benchmark/invariant suites
- no WARN/WARN_ON_ONCE, BUG, Oops, panic, or invariant failure appeared in the QEMU log
- upstream `rbtree_test` intentionally returns `-EAGAIN` after successful tests so the module unloads; the resulting `MODULE_LOAD_FAIL`/`Resource temporarily unavailable` message is a harness artifact, not a test failure
- historical exported symbols are present in `Module.symvers`
- patch series `0001` through `0009` reconstructs the tested tree byte-for-byte when `reconstruction-diff.txt` is empty

Limitations: x86-64-only tiny configuration. The upstream test is strong functional/invariant evidence but is not a dedicated multicore race stress test. Lockless lookup behavior retains upstream non-atomic rotation limitations. No broad-config, non-x86, production, sanitizer, fuzzing, or full subsystem migration claim is made.

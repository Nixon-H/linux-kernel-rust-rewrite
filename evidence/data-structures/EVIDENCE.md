# Data-structure migration evidence

Scope: Linux 7.3.7, tiny x86-64 QEMU/KUnit configuration only.

This checkpoint revalidates `lib/rbtree.c` after correcting the composite-object/stale-object packaging defect, and migrates `lib/timerqueue.c` and `lib/plist.c` to genuine Rust implementations. There is no C fallback implementation or C export shim for these files. Rust objects are placed directly at the original `lib-y` object positions.

Validation recorded here:

- warning-free kernel/module build; `bzImage` produced
- embedded `rbtree_rust` KUnit: pass 2, fail 0
- embedded `timerqueue_rust` KUnit: pass 2, fail 0
- embedded `plist_rust` KUnit: pass 3, fail 0, including a deterministic randomized invariant/FIFO/representative-ring stress test
- upstream `rbtree_test` executed both non-augmented and augmented invariant/benchmark suites twice without WARN/BUG/Oops/panic
- the `MODULE_LOAD_FAIL rbtree_test` line is the known harness artifact caused by upstream `rbtree_test` intentionally returning `-EAGAIN` after successful tests so the module unloads
- all regression modules loaded; boot reached `INITRAMFS_TESTS_COMPLETE`
- historical timerqueue GPL exports are present in `Module.symvers`; plist functions are not exported because upstream does not export them
- applying patch `0010` to the validated nine-patch state reconstructs the tested tree with zero `diff -qr --no-dereference` differences

Important defect correction: the initial `rbtree` checkpoint used `rbtree-y := rbtree_rust.o` plus `obj-y += rbtree.o` while stale C objects remained in the output tree. That packaging could reuse stale objects. This checkpoint replaces that scheme with direct `lib-y` placement of `rbtree_rust.o`/`timerqueue_rust.o`/`plist_rust.o` and uses the fresh runtime evidence above.

Limitations: x86-64-only tiny configuration. `CONFIG_DEBUG_PLIST` is disabled, so upstream debug-plist boot self-test coverage is not claimed; the Rust migration currently implements the production plist operations and stronger embedded invariant tests, but not the upstream debug-only selftest harness. No broad-config, non-x86, production, sanitizer, fuzzing, or full subsystem migration claim is made.

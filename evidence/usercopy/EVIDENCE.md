# Evidence: lib/usercopy.c pure-Rust migration

`lib/usercopy.c` is verified as a pure-Rust migration in the narrow x86-64 Linux 7.3.7 validation scope. The original C implementation is removed. There is no C fallback implementation and no C export shim.

Rust implements the out-of-line copy control flow directly: `might_fault` ordering, fault-injection ordering, masked-user-access versus `access_ok` plus speculation-barrier behavior, instrumentation ordering, raw-copy invocation, copy-from-user zero-tail handling, copy-to-user non-zeroing behavior, and the complete `check_zeroed_user` alignment/widened-access/masking/tri-state algorithm.

Primitive-only helpers in `rust/helpers/uaccess.c` expose architecture and instrumentation primitives that are macros/static inline operations: access validation/masking, speculation barrier, fault injection, raw copies, user access windows, single-word unsafe user loads, and instrumentation hooks. They implement none of the migrated control flow and export nothing.

Validation: warning-free kernel/module build #74; embedded `usercopy_rust` passed 3/3; unchanged upstream `usercopy` KUnit passed 4/4 (`usercopy_test_valid`, `usercopy_test_invalid`, `usercopy_test_check_nonzero_user`, and `usercopy_test_copy_struct_from_user`); boot reached `INITRAMFS_TESTS_COMPLETE`; no `WARNING`, `BUG:`, `Oops`, kernel panic, or failing-KUnit reports appeared apart from literal `panic=-1` command-line text; `_copy_from_user`, `_copy_to_user`, and `check_zeroed_user` are present as plain `EXPORT_SYMBOL` entries; patch `0040-usercopy-rust.patch` reconstructs the tested tree with zero differences; canonical source is byte-identical to the tested integrated source.

Scope remains narrow x86-64 tiny QEMU/KUnit validation only. This is not evidence for powerpc, riscv, alpha, csky, big-endian, 32-bit, sanitizer, or production validation. Those architecture matrices are documented in the implementation and require separate validation. Known `MODULE_LOAD_FAIL` messages for `test-kstrtox` and `rbtree_test` are documented intentional upstream test-module artifacts.

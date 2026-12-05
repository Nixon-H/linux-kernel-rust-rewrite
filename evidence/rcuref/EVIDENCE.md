# Evidence: lib/rcuref.c pure-Rust migration

`lib/rcuref.c` is verified as a pure-Rust migration in the narrow x86-64 Linux 7.3.7 validation scope. The original C implementation is removed. There is no C fallback implementation and no C export shim.

Rust implements both out-of-line slow paths: dead-zone failure and restoration, saturation warning/restoration, final-reference release cmpxchg, raced-final-transition failure, imbalanced-put handling, saturation restoration after put, and acquire ordering after the successful control dependency. Primitive-only helpers expose two fixed-format `WARN_ONCE` operations and `smp_acquire__after_ctrl_dep()`; they implement no rcuref state machine.

The fast-path inline operations remain in `include/linux/rcuref.h`, exactly as upstream organizes them. This verification covers the complete implementation responsibility of `lib/rcuref.c`; migration of inline header fast paths is separate header-implementation work and is not falsely counted here.

Validation: warning-free kernel/module build #78; embedded `rcuref_rust` passed 4/4; `refcount_rust` regression remained 4/4 and `objpool_rust` regression remained 8/8; boot reached `INITRAMFS_TESTS_COMPLETE`; no `WARNING`, `BUG:`, `Oops`, kernel panic, or failing-KUnit reports appeared apart from literal `panic=-1` command-line text; exactly two GPL exports (`rcuref_get_slowpath`, `rcuref_put_slowpath`) appeared in `Module.symvers`; patch `0043-rcuref-rust.patch` reconstructs the tested tree with zero differences; canonical source is byte-identical to the tested integrated source.

Scope remains narrow x86-64 tiny QEMU/KUnit validation only. The embedded tests exercise representative dead-zone, final-transition, raced-transition, and saturation-zone states but do not claim formal memory-model proof, multi-CPU adversarial racing, non-x86 validation, or production readiness. Known MODULE_LOAD_FAIL messages for upstream test modules are documented intentional artifacts.

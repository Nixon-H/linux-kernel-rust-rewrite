# Math cordic/polynomial and concurrency primitive evidence

Scope: Linux 7.3.7, tiny x86-64 QEMU/KUnit configuration only.

Migrated implementation files in this checkpoint:

- `lib/math/cordic.c` -> `kernel-rust/lib/math/cordic.c.rs`
- `lib/math/polynomial.c` -> `kernel-rust/lib/math/polynomial.c.rs`
- `lib/errseq.c` -> `kernel-rust/lib/errseq.c.rs`
- `lib/llist.c` -> `kernel-rust/lib/llist.c.rs`

All four are pure Rust implementations: no C fallback implementation and no C export shim. Export metadata is emitted from Rust.

Validation recorded here:

- warning-free kernel/module build; `bzImage` produced
- `llist_rust` KUnit: pass 2, fail 0
- `errseq_rust` KUnit: pass 3, fail 0
- `cordic_rust` KUnit: pass 3, fail 0
- `polynomial_rust` KUnit: pass 3, fail 0
- upstream `math-polynomial` KUnit: pass 16, fail 0
- module loads for CRC regression modules, `cordic`, `polynomial`, and `polynomial_kunit` succeeded
- boot reached `INITRAMFS_TESTS_COMPLETE` without panic/Oops/BUG
- `Module.symvers` records the historical exported symbols
- patch series `0001` through `0008` reconstructs the tested tree byte-for-byte when `reconstruction-diff.txt` is empty

Limitations: x86-64-only tiny configuration; no broad-config, production workload, sanitizer, fuzzing, non-x86, or full subsystem migration claim. Errseq and lockless-list concurrency are validated functionally here, but not stress-tested for races in this checkpoint.

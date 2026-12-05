# objpool memory-ordering correction evidence

This is a correctness correction to the already-counted `lib/objpool.c` migration. It does not increase the verified-file count.

## Defect corrected

The prior implementation used Rust/C++ `core::sync::atomic` operations and volatile accesses to represent upstream Linux Kernel Memory Model operations. That is not the project-required exact representation of upstream `READ_ONCE()`, `WRITE_ONCE()`, `smp_load_acquire()`, `smp_store_release()`, `try_cmpxchg_release()`, and `try_cmpxchg_acquire()` semantics.

The corrected implementation uses Rust-for-Linux `kernel::sync::atomic` primitives:

- relaxed kernel atomic loads for upstream `READ_ONCE()`;
- relaxed kernel atomic stores for upstream `WRITE_ONCE()`;
- acquire kernel atomic load for upstream acquire head load;
- release kernel atomic store for upstream `smp_store_release()`;
- `cmpxchg(..., Release)` for upstream `try_cmpxchg_release()`;
- `cmpxchg(..., Acquire)` for upstream `try_cmpxchg_acquire()`.

Rust-for-Linux failed cmpxchg operations use relaxed ordering for the failure load, matching the upstream suffixed try-cmpxchg contracts. No objpool algorithm or export boundary changed.

## Validation performed

- Final kernel build: warning-free; `bzImage` build `#8` in `build.log`.
- QEMU reached `INITRAMFS_TESTS_COMPLETE` exactly once in `qemu.log`.
- Embedded `objpool_rust` KUnit result: **8/8 pass**.
- Unchanged upstream `test_objpool` executed all ten stress scenarios and printed their summaries before its intentional self-unload/resource-unavailable module artifact.
- No `WARNING:`, `BUG:`, `Oops`, kernel panic, or positive failing-KUnit count was present in the final failure scan.
- Export matrix in `module-symvers.txt`: exactly six GPL exports:
  - `objpool_init`
  - `objpool_free`
  - `objpool_drop`
  - `objpool_fini`
  - `objpool_pop`
  - `objpool_push`
- Canonical `kernel-rust/lib/objpool.c.rs` and tested `lib/objpool_rust.rs` are byte-identical.
- Patch `kernel-integration/linux-7.3.7/0065-objpool-memory-ordering-fix.patch` reconstructs the tested file with zero differences; `reconstruction.diff` is empty.

## Explicit limitations

The nested environment exposes effectively one boot CPU, so true multi-CPU lockless behavior is not proven. KCSAN/lockdep stress, non-x86 validation, production readiness, fault injection, and performance parity remain unclaimed. The runtime evidence is narrow-scope correctness evidence, not a production proof.

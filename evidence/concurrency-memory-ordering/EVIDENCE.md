# random32/debug_locks/rbtree memory-ordering correction evidence

This is a correctness correction to three already-counted migrations: `lib/random32.c`, `lib/debug_locks.c`, and `lib/rbtree.c`. It does not increase the verified-file count.

## Defects corrected

The prior implementations used Rust/C++ `core::sync::atomic` operations or volatile accesses to represent upstream Linux Kernel Memory Model operations. Those are not the project-required LKMM-compatible kernel atomic representations.

The corrected implementations use Rust-for-Linux `kernel::sync::atomic` primitives:

- `random32`: relaxed kernel atomic loads/stores for the intentionally racy per-word state accesses;
- `debug_locks`: relaxed kernel atomic control-word accesses and a fully ordered kernel atomic exchange for the upstream `xchg` transition, while preserving the exported objects as C `int` storage;
- `rbtree`: relaxed kernel atomic loads/stores for locklessly visible child/root words and a release kernel atomic store for the RCU publication path.

No target algorithm, control flow, export boundary, or ABI signature was intentionally changed.

## Validation performed

- Clean rebuild used the established LLVM/Rust kernel toolchain and the authoritative validated `.config` restored byte-for-byte before `olddefconfig`.
- Final build: zero compiler/linker errors and zero warning lines in `build.log`; `bzImage` build `#10` completed.
- QEMU reached `INITRAMFS_TESTS_COMPLETE` in `qemu.log`.
- Embedded KUnit results:
  - `debug_locks_rust`: **4/4 pass**;
  - `random32_rust`: **6/6 pass**;
  - `rbtree_rust`: **2/2 pass**.
- The unchanged upstream `rbtree_test` module executed its basic and augmented red-black-tree checks/performance loops. Its `MODULE_LOAD_FAIL ... Resource temporarily unavailable` line is the upstream intentional `-EAGAIN` self-unload artifact after successful tests, not a test failure.
- Failure scan found no `WARNING:`, `BUG:`, `Oops`, kernel panic, `not ok`, or positive failing-KUnit count.
- Export matrix in `module-symvers.txt`:
  - `random32`: plain `prandom_u32_state`, `prandom_bytes_state`, `prandom_seed_full_state`, plus KUnit-conditional `prandom_warmup` marked `EXPORTED_FOR_KUNIT_TESTING`;
  - `debug_locks`: GPL `debug_locks`, `debug_locks_silent`, `debug_locks_off`;
  - `rbtree`: ten plain exports (`__rb_erase_color`, `rb_insert_color`, `rb_erase`, `__rb_insert_augmented`, `rb_next`, `rb_prev`, `rb_replace_node`, `rb_replace_node_rcu`, `rb_next_postorder`, `rb_first_postorder`) and one GPL export (`rb_erase_linked`).
- Canonical sources and tested integrated sources are byte-identical:
  - `random32` SHA256 `9c1eeeff55774015701756935c5da4a7d2f0df4aba48d4f5fa299be2a3ea5c93`;
  - `debug_locks` SHA256 `5b3ddcc82facb1c5d047f43a2fcdddda563ce35b06383fb1b4047d2b70901bd4`;
  - `rbtree` SHA256 `415dfd41d8b4be8af16c6c1da0c4950384225bf7c11486aeed07e36a9adc7ee3`.
- Patch `kernel-integration/linux-7.3.7/0090-concurrency-memory-ordering-fixes.patch` reconstructs the three tested files with zero differences; `reconstruction.diff` is empty.

## Explicit limitations

Although QEMU was invoked with two vCPUs, the boot log activated only one processor in this nested environment. True multi-CPU concurrency, KCSAN/lockdep stress, non-x86 validation, production readiness, fault injection, and performance parity remain unclaimed. Runtime evidence is narrow-scope correctness evidence, not a production proof.

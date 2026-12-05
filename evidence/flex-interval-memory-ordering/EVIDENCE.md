# flex_proportions/interval_tree memory-ordering correction evidence

This is a correctness correction to two already-counted migrations: `lib/flex_proportions.c` and `lib/interval_tree.c`. It does not increase the verified-file count.

## Defects corrected

The prior implementations used volatile accesses to represent upstream intentionally racy scalar accesses or `WRITE_ONCE` tree-link stores. Volatile is not the project-required Linux Kernel Memory Model representation.

The corrected implementations use Rust-for-Linux `kernel::sync::atomic` primitives:

- `flex_proportions`: relaxed kernel atomic loads/stores for shared global/local period words and UP percpu-counter scalar state;
- `interval_tree`: relaxed kernel atomic stores for upstream `WRITE_ONCE` red-black-tree link publication.

No target algorithm, control flow, locking/seqcount discipline, export boundary, or ABI signature was intentionally changed. The UP-only integer store helper is cfg-gated so the validated SMP build remains warning-free.

## Validation performed

- Incremental rebuild used the established LLVM/Rust kernel toolchain and authoritative validated configuration.
- Final build `build.log`: zero errors and zero warning lines; `bzImage` build `#11` completed.
- QEMU reached `INITRAMFS_TESTS_COMPLETE` in `qemu.log`.
- Embedded KUnit results:
  - `interval_tree_rust`: **3/3 pass**;
  - `flex_proportions_rust`: **4/4 pass**.
- The unchanged upstream `interval_tree_test` module executed insert/remove, search, iteration, and span-iteration checks. Its `MODULE_LOAD_FAIL ... Resource temporarily unavailable` line is the upstream intentional `-EAGAIN` self-unload artifact after successful tests, not a test failure.
- Failure scan found no `WARNING:`, `BUG:`, `Oops`, kernel panic, `not ok`, or positive failing-KUnit count.
- Export matrix in `module-symvers.txt`:
  - `flex_proportions`: no exports, exactly as upstream;
  - `interval_tree`: eight GPL exports — `interval_tree_insert`, `interval_tree_remove`, `interval_tree_subtree_search`, `interval_tree_iter_first`, `interval_tree_iter_next`, `interval_tree_span_iter_first`, `interval_tree_span_iter_next`, `interval_tree_span_iter_advance`.
- Canonical sources and tested integrated sources are byte-identical:
  - `flex_proportions` SHA256 `e7e0f400d95291b628ee5c9300b71522235f24c2db13ddc60605c6f2cf701b1d`;
  - `interval_tree` SHA256 `b05f3c094e6d2de0c2f37a9f8dbf45424c3713c5a0144bb0932e8b7320c60c4d`.
- Patch `kernel-integration/linux-7.3.7/0091-flex-interval-memory-ordering-fixes.patch` reconstructs both tested files with zero differences; `reconstruction.diff` is empty.

## Explicit limitations

Although QEMU was invoked with two vCPUs, prior boot logs in this nested environment activated only one processor. True multi-CPU concurrency, KCSAN/lockdep stress, non-x86 validation, production readiness, fault injection, and performance parity remain unclaimed. Runtime evidence is narrow-scope correctness evidence, not a production proof.

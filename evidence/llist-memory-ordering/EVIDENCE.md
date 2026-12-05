# llist memory-ordering correction evidence

The originally integrated Rust `llist` implementation used Rust/C++ atomics with `AcqRel` success and `Acquire` failure ordering. That is not an exact rendering of upstream Linux 7.3.7 `lib/llist.c`, which uses `smp_load_acquire()`, `READ_ONCE()`, and non-suffixed `try_cmpxchg()` (fully ordered on success, unordered/relaxed on failure) under the Linux Kernel Memory Model.

The corrected pure-Rust implementation uses `kernel::sync::atomic`: acquire atomic load for `smp_load_acquire`, relaxed atomic load for `READ_ONCE`, and `cmpxchg(..., Full)` for the exact non-suffixed LKMM operation, including retry-current-value behavior. No C fallback implementation or export shim exists.

## Validation

- Warning-free kernel build; bzImage build #4 in the post-xarray validation tree.
- Embedded `llist_rust` KUnit: 3/3.
- QEMU reached `INITRAMFS_TESTS_COMPLETE`.
- Runtime scan found zero kernel `WARNING`, `BUG`, `Oops`, panic, or failing-KUnit reports.
- Exactly three GPL exports are present: `llist_del_first`, `llist_del_first_this`, and `llist_reverse_order`.
- Canonical `kernel-rust/lib/llist.c.rs` is byte-identical to the tested `lib/llist_rust.rs`.
- Patch `0060-llist-memory-ordering-fix.patch` reconstructs the corrected integrated file with zero differences.

## Scope limitation

x86-64 QEMU/KUnit cannot make the ordering difference architecturally visible in a reliable negative test. The correction is primarily an exact LKMM source-semantics fix validated by inspection, compile, exports, and runtime regression; cross-architecture, KCSAN, multi-core stress, and production validation are not claimed.

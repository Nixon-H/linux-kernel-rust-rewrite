# is_single_threaded Rust migration evidence (patch 0029)

## Scope

`lib/is_single_threaded.c` is replaced by pure Rust `lib/is_single_threaded_rust.rs` (canonical copy `kernel-rust/lib/is_single_threaded.c.rs`). There is no C fallback implementation or export shim, and the original C implementation file is removed. The Rust object directly occupies the original unconditional built-in `obj-y` position.

## Fidelity

The implementation preserves upstream Linux 7.3.7 behavior:

- `current->mm` is read before either atomic fast path;
- `signal->live != 1` returns false;
- `mm_users == 1` returns true;
- the fallback path performs RCU-protected process/thread-list traversal in upstream order;
- kernel threads and the current thread-group leader are excluded;
- a matching non-current `mm` returns false;
- the unusual inner-loop break on the first non-null nonmatching `mm` is preserved;
- the read barrier before advancing through a null-`mm` exiting thread is preserved;
- RCU unlock occurs on both true and false exits.

## Export validation

`current_is_single_threaded` is globally visible for built-in callers but absent from `Module.symvers`, exactly matching upstream's lack of `EXPORT_SYMBOL`.

## Validation

- Warning-free kernel/module build with genuine `CONFIG_RUST=y`; final `bzImage` build `#49`.
- Embedded `is_single_threaded_rust` KUnit: **2/2 pass**, including the singleton-mm fast path and a forced scan path with a private mm.
- Regression boot reached `INITRAMFS_TESTS_COMPLETE`.
- Final scanned QEMU log contains zero `WARNING`, `BUG:`, `Oops`, panic, or failing KUnit reports.
- Parser/UUID/packing and prior regression suites remained passing in the same boot.

## Reconstruction

Applying `0029-is-single-threaded-rust.patch` to the exact post-0028 reconstruction tree reproduces the tested integrated tree with **zero differences** (`reconstruction.diff` is empty).

## Limitations

- x86-64 tiny-config QEMU/KUnit evidence only.
- No production workload, non-x86 architecture, broad distro configuration, sanitizer, fuzzing, or race stress validation is claimed.
- The embedded tests do not construct a real multi-process false-sharing thread group; they validate the fast path and scan-path control flow with a private mm.

# random32/debug_locks Rust migration evidence (patch 0030)

## Scope

`lib/random32.c` and `lib/debug_locks.c` are replaced by pure Rust implementations. There are no C fallback implementations or export shims, and both original C implementation files are removed. The Rust objects directly occupy the original unconditional built-in `obj-y` positions.

## Fidelity

`random32` preserves the upstream LFSR113 recurrence, seed minima, ten-step warmup, native-endian unaligned full-word stores, least-significant-byte-first tail behavior, zero-length no-op behavior, per-CPU seeding over possible CPUs, and exact upstream export behavior. Relaxed atomic word accesses make Rust's memory discipline explicit while preserving upstream per-word atomicity and deliberately not serializing complete generator invocations.

`debug_locks` preserves the two exported control words, direct C ABI access, `__read_mostly` placement on applicable targets, the atomic one-shot disable exchange, silent behavior, `console_verbose()` side effect, and exact GPL-only export behavior.

The patch also adds a pure-Rust `export_c_symbol_ns!` metadata macro so `prandom_warmup` can preserve the upstream `EXPORT_SYMBOL_NS(..., EXPORTED_FOR_KUNIT_TESTING)` ABI. No C implementation logic was added.

## Export validation

- `prandom_u32_state`, `prandom_bytes_state`, and `prandom_seed_full_state` are ordinary exports.
- `prandom_warmup` is an ordinary export in the `EXPORTED_FOR_KUNIT_TESTING` namespace.
- `debug_locks`, `debug_locks_silent`, and `debug_locks_off` are GPL-only exports.

## Validation

- Warning-free kernel/module build with genuine `CONFIG_RUST=y`; final `bzImage` build `#50`.
- `CONFIG_PRANDOM_KUNIT_TEST=y` enabled and upstream test object built.
- Embedded `random32_rust` KUnit: **6/6 pass**, including boundary vectors, 100 GSL Tausworthe vectors, endian/unaligned/tail behavior, and zero-length behavior.
- Unchanged upstream `prandom` KUnit: **2/2 pass** (covering all upstream seed and 100-iteration vectors).
- Embedded `debug_locks_rust` KUnit: **4/4 pass**.
- Regression boot reached `INITRAMFS_TESTS_COMPLETE`.
- Final scanned QEMU log contains zero `WARNING`, `BUG:`, `Oops`, panic, or failing KUnit reports.

## Reconstruction

Applying `0030-random32-debug-locks-rust.patch` to the exact post-0029 reconstruction tree reproduces the tested integrated tree with **zero differences** (`reconstruction.diff` is empty).

## Limitations

- x86-64 tiny-config SMP QEMU/KUnit evidence only (`CONFIG_NR_CPUS=2`).
- No production workload, non-x86, broad distro configuration, UP build, sanitizer, fuzzing, interrupt/NMI stress, or deterministic cross-CPU concurrency validation is claimed.
- KUnit-enabled conditional visibility is implemented for `CONFIG_KUNIT=y` and `m`, but only `y` is runtime-validated here.

# packing + bust_spinlocks Rust migration evidence (patch 0026)

## Scope

This patch verifies two independent pure-Rust migrations in one integration slice:

- `lib/packing.c` -> `lib/packing_rust.rs`, canonical copy `kernel-rust/lib/packing.c.rs`
- `lib/bust_spinlocks.c` -> `lib/bust_spinlocks_rust.rs`, canonical copy `kernel-rust/lib/bust_spinlocks.c.rs`

Neither migration uses a C fallback implementation or a C export shim. The original C implementation files are deleted from the integrated tree. `packing` preserves the upstream object name through composite Kbuild packaging (`packing-y := packing_rust.o`); `bust_spinlocks` is a built-in-only object and its Rust object directly occupies the original `lib-y` position.

## packing fidelity

Implemented from upstream Linux 7.3.7 `lib/packing.c`, `include/linux/packing.h`, and `lib/packing_test.c`:

- wrapping `size_t` box-address arithmetic;
- `QUIRK_LSW32_IS_FIRST`, `QUIRK_LITTLE_ENDIAN`, and `QUIRK_MSB_ON_THE_RIGHT` transformations;
- logical bit-projection arithmetic and byte truncation behavior;
- exact validation order and error codes, including that width exactly 64 is valid and `ERANGE` begins only at width 65;
- deprecated `packing()` wrapper dispatch;
- `pack_fields_u8/u16` and `unpack_fields_u8/u16` using bindgen-generated structure layouts;
- truncation warning behavior preserved through the kernel Rust warning mechanism;
- bit reversal uses the already migrated exported `byte_rev_table` implementation, not a C fallback.

## bust_spinlocks fidelity

Implemented from upstream Linux 7.3.7 `lib/bust_spinlocks.c`:

- `bust_spinlocks(1)` increments the intentionally lockless global `oops_in_progress` counter;
- `bust_spinlocks(0)` calls `console_unblank()`, decrements the counter, and calls `wake_up_klogd()` only when the count reaches zero;
- the deliberately lockless panic-time protocol is retained rather than replacing it with different locking semantics;
- the function remains globally visible but unexported, exactly as upstream.

## Export validation

`Module.symvers` contains exactly the upstream packing export surface, all non-GPL `EXPORT_SYMBOL`:

- `pack`
- `unpack`
- `packing`
- `pack_fields_u8`
- `pack_fields_u16`
- `unpack_fields_u8`
- `unpack_fields_u16`

No `bust_spinlocks` export is present, matching upstream.

## Runtime/build validation

- Warning-free kernel/module build; final `bzImage` build `#44`.
- `CONFIG_PACKING=y` and `CONFIG_PACKING_KUNIT_TEST=y` were enabled for validation.
- Embedded `packing_rust` KUnit: **5/5 pass**.
- Upstream `packing` KUnit: **4/4 pass**, including:
  - `packing_test_pack`: **34/34 pass**
  - `packing_test_unpack`: **34/34 pass**
  - pack-fields and unpack-fields suites
- Embedded `bust_spinlocks_rust` KUnit: **2/2 pass**, including paired entry/exit restoration and nested-entry nesting behavior.
- Regression boot reached `INITRAMFS_TESTS_COMPLETE`.
- Final scanned QEMU log contains zero `WARNING`, `BUG:`, `Oops`, panic, or failing KUnit reports.
- The known `rbtree_test` module-load artifact remains the intentional upstream self-unloading test harness behavior.

## Reconstruction

Applying `kernel-integration/linux-7.3.7/0026-packing-bustspin-rust.patch` to the exact post-0025 reconstruction tree reproduces the tested integrated tree with **zero differences** (`reconstruction.diff` is empty).

## Test-oracle correction

The first packing validation boot exposed an embedded-test oracle error: the test incorrectly expected width-64 packing to return `ERANGE`, while upstream accepts width exactly 64. The implementation already matched upstream, as confirmed by the unchanged upstream parameterized suite; the oracle was corrected and the final boot passed.

## Limitations

- Runtime validation remains little-endian x86-64 tiny-config QEMU/KUnit evidence only.
- No production workload, non-x86 architecture, broad distro configuration, sanitizer, fuzzing, or stress validation is claimed.
- `bust_spinlocks` tests use controlled paired counter manipulation; they do not intentionally panic the kernel or validate the complete panic/oops console pipeline.
- `packing` behavior is byte-addressed like upstream, but big-endian runtime validation remains future work.

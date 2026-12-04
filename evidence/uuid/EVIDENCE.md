# uuid Rust migration evidence (patch 0027)

## Scope

`lib/uuid.c` is replaced by pure Rust `lib/uuid_rust.rs` (canonical copy `kernel-rust/lib/uuid.c.rs`). There is no C fallback implementation or export shim, and the original C implementation file is removed. The Rust object directly occupies the original built-in `lib-y` position.

## Fidelity

The implementation preserves the upstream Linux 7.3.7 behavior:

- exact `guid_null`/`uuid_null` zero data objects and `guid_index`/`uuid_index` permutations;
- RFC 4122 version/variant bit positions for UUID and GUID generation, including the byte-swapped GUID positions;
- exact 36-byte shape validation with no inspection of byte 36 or any trailing text/NUL;
- parsing permutations and nibble positions for both UUID and GUID forms;
- invalid parse input returns `-EINVAL` without touching the output object;
- randomness continues to come from the kernel `get_random_bytes` service, exactly as upstream.

## Export validation

`Module.symvers` preserves the exact upstream export surface:

- non-GPL: `guid_null`, `uuid_null`, `generate_random_uuid`, `generate_random_guid`, `uuid_is_valid`, `guid_parse`, `uuid_parse`
- GPL: `guid_gen`, `uuid_gen`
- `guid_index` and `uuid_index` remain unexported, matching upstream.

## Rust-for-Linux infrastructure correction validated here

The build environment was corrected so `bindgen` 0.72.1, matching libclang/LLVM 23.1.7, and the Rust sysroot are visible to Kbuild. `CONFIG_RUST=y` is now genuinely enabled rather than relying on stale Rust-core objects. `rust/core.o`, `rust/kernel.o`, and `rust/exports.o` are present in `vmlinux.a`. This corrects the latent module-linkage defect exposed when embedded Rust KUnit objects were rebuilt.

## Runtime/build validation

- Warning-free kernel/module build; final `bzImage` build `#47`.
- `CONFIG_UUID_KUNIT_TEST=y` enabled for validation.
- Embedded `uuid_rust` KUnit: **6/6 pass**.
- Unchanged upstream `uuid` KUnit: **8/8 pass**.
- Regression boot reached `INITRAMFS_TESTS_COMPLETE`.
- Final scanned QEMU log contains zero `WARNING`, `BUG:`, `Oops`, panic, or failing KUnit reports.
- Packing/bust_spinlocks and prior regression suites remained passing in the same boot.

## Reconstruction

Applying `0027-uuid-rust.patch` to the exact post-0026 reconstruction tree reproduces the tested integrated tree with **zero differences** (`reconstruction.diff` is empty).

## Limitations

- x86-64 tiny-config QEMU/KUnit evidence only.
- No production workload, non-x86, broad distro configuration, sanitizer, fuzzing, or randomness-quality validation is claimed.
- Concurrent mutation of the input string during validation/parsing remains outside the tested contract, as it does upstream.

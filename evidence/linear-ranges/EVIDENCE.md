# linear_ranges migration evidence

`lib/linear_ranges.c` is implemented by canonical pure-Rust source `kernel-rust/lib/linear_ranges.c.rs`; the original C implementation was removed and `obj-$(CONFIG_LINEAR_RANGES)` now builds `linear_ranges_rust.o`. There is no C fallback implementation and no C export shim. `rust/bindings/bindings_helper.h` now includes the upstream linear-range header solely so bindgen exposes the existing ABI type/prototypes to Rust.

Rust implements value counting, maximum/value lookup, low/high/within selector mapping, array scanning, exact `-EINVAL` behavior, zero-step behavior, null handling for the single upstream null-checked entry point, negative/empty array iteration behavior, module metadata, ABI, and export metadata. Unsigned 32-bit arithmetic uses explicit wrapping operations where upstream C unsigned arithmetic can wrap.

## Validation

- Warning-free final kernel/module build; `bzImage` build `#106`; no objtool warning.
- QEMU reached `INITRAMFS_TESTS_COMPLETE`.
- Embedded `linear_ranges_rust` KUnit passed 3/3, including fixed/array behavior, zero-step/null/boundary behavior, and explicit unsigned wrapping arithmetic.
- The unchanged upstream `linear-ranges-test` module passed 4/4.
- Exactly the ten expected GPL exports are present: `linear_range_values_in_range`, `linear_range_values_in_range_array`, `linear_range_get_max_value`, `linear_range_get_value`, `linear_range_get_value_array`, `linear_range_get_selector_low`, `linear_range_get_selector_low_array`, `linear_range_get_selector_high`, `linear_range_get_selector_high_array`, and `linear_range_get_selector_within`.
- Canonical/tested source sha256 `e47b264b595c206c5a61ad012840ade866adcc94f5ace23aa2fab024523daec1`.
- Patch `0055-linear-ranges-rust.patch` reconstructs the tested integration tree with zero differences (`reconstruction.diff` is empty).
- Final log scan found zero kernel `WARNING`, `BUG:`, `Oops`, panic, or positive failing-KUnit counts.

## Configuration and scope limitations

Validation is the recorded tiny x86-64 Linux 7.3.7 QEMU/KUnit configuration with `CONFIG_LINEAR_RANGES=m` and `CONFIG_LINEAR_RANGES_TEST=m`. Broad consumer stress, fault-injection, non-x86 behavior, production readiness, and performance parity are not claimed. The Rust object preserves exported-symbol ABI and module metadata; as with other migrations in this project, the built module object carries the integration object name `linear_ranges_rust` rather than the original object name.

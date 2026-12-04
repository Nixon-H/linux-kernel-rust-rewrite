# Pure-Rust export/fallback retrofit evidence

Scope: Linux 7.3.7, x86-64 tiny cloud QEMU/KUnit configuration. This retrofit removes the transitional C fallback implementations and C export shims for the previously verified CRC/math leaf migrations. The sorting migrations were already pure Rust.

## Evidence

- `build-pure-retrofit.log`: kernel and modules build successfully with no compiler warnings.
- `qemu-pure-retrofit.log`: embedded Rust suites pass for sorting, gcd, lcm, int_log, int_pow, int_sqrt, reciprocal_div, crc4, crc7, crc8, crc16, crc-ccitt, and crc-itu-t; upstream math-gcd, int_log, int_pow, int_sqrt, list_sort, and lib_sort tests pass; all CRC modules load; `INITRAMFS_TESTS_COMPLETE` is reached.
- `Module.symvers` in the build tree preserves the historical exported functions/table symbols. `gcd` and `efficient_ffs_key` are GPL exports.
- `gcd-jumplabel-probe.log`: `gcd_rust.o` compiles with `CONFIG_JUMP_LABEL=y`. Object inspection shows `efficient_ffs_key` size 4 without jump labels and 16 with jump labels, matching the C static-key layouts.
- The seven-patch series reconstructs the tested integration tree with zero `diff -qr --no-dereference` differences.

## Limitations

Validation remains narrow x86-64 tiny-config QEMU/KUnit evidence. No production workload, non-x86 runtime, broad-config runtime, sanitizer, fuzzing, or controlled performance validation is claimed. The jump-label result is compile/object-layout evidence, not a jump-label-enabled runtime boot.

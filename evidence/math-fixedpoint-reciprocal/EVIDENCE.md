# Fixed-point/rational/reciprocal math Rust migration evidence

Scope: Linux 7.3.7, x86-64, tiny QEMU/KUnit configuration in the existing Devin cloud VM. This evidence covers three additional math leaf files only and is not subsystem migration, production validation, non-x86 validation, sanitizer validation, or a controlled performance benchmark.

## Verified files

- `lib/math/int_log.c` -> `kernel-rust/lib/math/int_log.c.rs`
- `lib/math/rational.c` -> `kernel-rust/lib/math/rational.c.rs`
- `lib/math/reciprocal_div.c` -> `kernel-rust/lib/math/reciprocal_div.c.rs`

## Integration and build evidence

- `0005-math-fixedpoint-reciprocal-rust.patch` preserves the original C implementations as `*_c.c` fallbacks, adds Kbuild/Kconfig selection, adds metadata-only export shims, and compiles the arithmetic implementations as Rust objects.
- `build-math-fixedpoint-reciprocal.log` records successful compilation of `int_log_rust.o`, `rational_rust.o`, and `reciprocal_div_rust.o` and production of `arch/x86/boot/bzImage`.
- `module-symvers-math-fixedpoint-reciprocal.txt` records the historical exports `intlog2`, `intlog10`, `rational_best_approximation`, `reciprocal_value`, and `reciprocal_value_adv` together with the prior math exports.
- `CONFIG_COMMON_CLK=y` was enabled so the hidden `RATIONAL` symbol is selected by a real in-kernel consumer rather than merely forcing the library into the build.
- Rustfmt check passed for the three canonical Rust implementations before integration.
- After correcting a patch-generation path/context mistake, the complete five-patch series applied cleanly to a pristine Linux 7.3.7 extraction. `diff -qr --no-dereference` between the reconstructed tree and tested integration tree produced zero differences.

## QEMU/KUnit evidence

`qemu-math-fixedpoint-reciprocal.log` records:

- embedded Rust suites: `int_log_rust` 4/4, `reciprocal_div_rust` 4/4, and `rational_rust` 4/4
- upstream parameterized `math-int_log` suite passing with 17/17 parameterized expectations
- upstream `rational_test` passing 8/8 against the Rust implementation
- reciprocal basic-division property checks across divisors 1..1024 and representative dividends, including zero and `u32::MAX`
- continued passing of prior embedded math Rust suites and upstream gcd/int_pow/int_sqrt suites
- continued passing of all six prior CRC Rust suites and the complete C ABI CRC suite `pass:26 fail:0 skip:0`
- no module-load failures and no matching kernel panic/Oops/BUG lines

QEMU exits with timeout status because this tiny VM cannot power off (`Power off not available: System halted instead`); the KUnit and module markers completed before timeout.

## Implementation safety/semantic notes

- `int_log` implements the lookup/interpolation arithmetic in safe Rust. Zero is outside the documented API contract; the implementation preserves the C numerical result of zero but does not reproduce the C `WARN_ON` diagnostic.
- `rational` implements continued-fraction approximation in safe Rust. Unsafe operations are confined to the two output-pointer writes at the C ABI boundary. Null output pointers are invalid callers and are made a deterministic no-op rather than a null dereference.
- `reciprocal_div` returns the exact bindgen-generated ABI structure types. Division/control-value arithmetic is safe Rust. Zero divisors and the unsupported advanced-division `ceil(log2(d)) == 32` case return zero-initialized control values rather than triggering a hardware divide error or invalid shift.
- Arithmetic that wraps in the C implementation uses explicit Rust wrapping operations where overflow is possible, avoiding dependence on kernel overflow-check configuration.

## Test correction during validation

The first QEMU run failed one newly added embedded test because the test author wrote the wrong expected value for `LOGTABLE[128]` (`0x80fb` instead of the table's actual `0x95c0`). The upstream parameterized `math-int_log` suite already passed, indicating that this was an incorrect test expectation rather than an algorithm error. The expectation was corrected and the final boot passed all four embedded int_log tests. This failure and correction are intentionally recorded rather than hidden.

## Limitations

No controlled performance comparison, non-x86 validation, production workload, sanitizer/fuzzing evidence, or broad-config validation has been performed for this slice. `rational` is validated in built-in mode through the real `COMMON_CLK` selection path; module-mode packaging for `CONFIG_RATIONAL=m` remains untested.

## Follow-up module-mode validation

`CONFIG_RATIONAL=m` was validated by disabling `COMMON_CLK`, enabling `COMPILE_TEST`, and using the real `SERIAL_IMX=m` consumer selection path. Build evidence shows no compiler warnings/errors and produced `lib/math/rational.ko`, `lib/math/tests/rational_kunit.ko`, and the real consumer module `drivers/tty/serial/imx.ko`. `Module.symvers` records `rational_best_approximation` as `EXPORT_SYMBOL` from `lib/math/rational`.

QEMU module evidence in `qemu-rational-module.log` records `MODULE_LOAD_OK rational`, `MODULE_LOAD_OK rational_kunit`, and `MODULE_LOAD_OK imx`. Loading `rational.ko` executes the embedded `rational_rust` suite 4/4; loading `rational_kunit.ko` executes upstream `rational_test` 8/8. The iMX serial consumer module loads after the Rust rational module. QEMU timeout status remains a shutdown-path artifact after test completion.

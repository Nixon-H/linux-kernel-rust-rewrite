# rational KUnit pure-Rust migration evidence

## Scope

- Deleted `lib/math/tests/rational_kunit.c` and replaced it with
  `lib/math/tests/rational_kunit_rust.rs`.
- `lib/math/tests/Makefile`: `CONFIG_RATIONAL_KUNIT_TEST` now builds
  `rational_kunit_rust.o`.
- The suite calls the existing exported `rational_best_approximation`; it does not
  reimplement the algorithm.

## Artifact identity

| Artifact | SHA256 |
| --- | --- |
| `kernel-rust/lib/math/tests/rational_kunit.c.rs` | `cca9ceb86df79df7429f81ebbfa1c04a3fc497a82a813319319a4f44ac34c5e4` |
| tested `lib/math/tests/rational_kunit_rust.rs` (byte-identical) | `cca9ceb86df79df7429f81ebbfa1c04a3fc497a82a813319319a4f44ac34c5e4` |
| `kernel-integration/linux-7.3.7/0113-rational-kunit-rust.patch` | `06252faf20acdc514677f1ab2c4476fedf6ee1e7b0e2c265cc55455c81d79738` |

`reconstruction.diff` is zero bytes.

## Build

- Kernel 7.3.7, x86_64, project LLVM/clang 23.1.7 and project Rust toolchain.
- Final build: `BUILD_EXIT=0`, `grep -c "warning:"` = 0.
- Gate caveats:
  - `CONFIG_RATIONAL_KUNIT_TEST=m` in the test config, so the gate forced the Rust
    test object builtin (`obj-y`) to run it during boot. The final patch keeps the
    tristate Kconfig line.
  - `CONFIG_RATIONAL=n` in the test config, so the gate forced the already-migrated
    `rational_rust.o` implementation in as well; the final patch is unchanged for it.
- The suite name is `rational_kunit_rust` (valid Rust identifier); upstream module
  description/license are preserved and the module name remains `rational_kunit`.

## Runtime / KUnit

QEMU boot with the project harness at `-smp 2`:

```
ok 42 rational_kunit_rust
# rational_rust: pass:4 fail:0 skip:0 total:4
INITRAMFS_TESTS_COMPLETE
```

All eight upstream parameter sets are preserved in order (bounds, semi-convergents,
closest-to-zero, exact answer, numerator/denominator limits), each asserting both the
numerator and denominator outputs.

## Export matrix

- The test file exports nothing.
- `nm vmlinux`: `rational_best_approximation` is present as the existing exported
  implementation symbol called by the test.
- No `rational_kunit.o` C object is linked; only `rational_kunit_rust.o`.

## Independent audit

- Tinsel/OpenRouter adversarial audit pending for this file; findings will be appended
  under `audit/`.

## Not claimed

- The tristate `=m` loadable-module path was not runtime-tested (the gate forced builtin).
- No 32-bit/non-x86 build and no performance benchmark.
- No claim is made about unrelated subsystems.

# polynomial KUnit pure-Rust migration evidence

## Scope

- Deleted `lib/math/tests/polynomial_kunit.c` and replaced it with
  `lib/math/tests/polynomial_kunit_rust.rs`.
- `lib/math/tests/Makefile`: `CONFIG_POLYNOMIAL_KUNIT_TEST` now builds
  `polynomial_kunit_rust.o`.
- The suite calls the existing exported `polynomial_calc`; it does not reimplement it.

## Artifact identity

| Artifact | SHA256 |
| --- | --- |
| `kernel-rust/lib/math/tests/polynomial_kunit.c.rs` | `a5abdcc7db6c810c565726cf31519ff40805d0c69c37921b692d526740ffa800` |
| tested `lib/math/tests/polynomial_kunit_rust.rs` (byte-identical) | `a5abdcc7db6c810c565726cf31519ff40805d0c69c37921b692d526740ffa800` |
| `kernel-integration/linux-7.3.7/0114-polynomial-kunit-rust.patch` | `fb4539c339922afbb16e54f9960d5daa80529c01ecb1b4340b96120cc7ede662` |

`reconstruction.diff` is zero bytes.

## Build

- Kernel 7.3.7, x86_64, project LLVM/clang 23.1.7 and project Rust toolchain.
- Final build: `BUILD_EXIT=0`, `grep -c "warning:"` = 0.
- Gate caveats:
  - `CONFIG_POLYNOMIAL=m` and `CONFIG_POLYNOMIAL_KUNIT_TEST=m`, so the gate forced both the
    migrated implementation and the test object builtin. The final patch keeps the tristate
    Kconfig line.
  - Forcing two `=m` implementation objects builtin at once produced duplicate
    `init_module`/`cleanup_module` symbols; the already-verified rational objects were removed
    from the test tree before this gate, leaving polynomial as the only forced implementation.
  - Module/type integration fixes: a documented `unsafe impl Sync` for the immutable test
    parameter table, a no-argument KUnit `#[test]`, plain KUnit `assert_eq!`, the real
    `polynomial_kunit` module name/type, private helper structs and crate documentation.
- `nm vmlinux`: `polynomial_calc` present.

## Runtime / KUnit

QEMU boot with the project harness at `-smp 2`:

```
ok 42 polynomial_kunit_rust
# polynomial_rust: pass:3 fail:0 skip:0 total:3
INITRAMFS_TESTS_COMPLETE
```

All 16 upstream polynomial cases are preserved (constant, quadratic, negative coefficient,
total divider, step divider, leftover, zero coefficient, zero total divider, cubic, and
positive/negative boundary inputs), with each case checked against the expected output.

## Export matrix

- The test file exports nothing.
- No `polynomial_kunit.o` C object is linked; only `polynomial_kunit_rust.o`.
- The underlying `polynomial_rust` implementation remains a `=m` object in the real config.

## Independent audit

- Tinsel/OpenRouter adversarial audit pending for this file; findings will be appended under
  `audit/`.

## Not claimed

- The tristate `=m` loadable-module path was not runtime-tested (the gate forced builtin).
- No 32-bit/non-x86 build and no performance benchmark.
- No claim is made about unrelated subsystems.

# div64 and math KUnit pure-Rust migration evidence

## Scope

- Deleted `lib/math/div64.c` and replaced it with `lib/math/div64_rust.rs`:
  all config-conditional division helpers plus `iter_div_u64_rem` and
  `mul_u64_add_u64_div_u64`.
- Deleted `lib/math/tests/gcd_kunit.c` and `lib/math/tests/int_sqrt_kunit.c` and replaced
  them with Rust KUnit suites in `lib/math/tests/gcd_kunit_rust.rs` and
  `lib/math/tests/int_sqrt_kunit_rust.rs`.
- `lib/math/Makefile`: `div64.o` -> `div64_rust.o`.
- `lib/math/tests/Makefile`: `gcd_kunit.o` -> `gcd_kunit_rust.o`,
  `int_sqrt_kunit.o` -> `int_sqrt_kunit_rust.o`.
- No C fallback and no export shim.

## Artifact identity

| Artifact | SHA256 |
| --- | --- |
| `kernel-rust/lib/math/div64.c.rs` | `4bf82c83d76d7859263eddb0e77ddcba2f09c44d9434816890a8882bf4ebc1b0` |
| tested `lib/math/div64_rust.rs` (byte-identical) | `4bf82c83d76d7859263eddb0e77ddcba2f09c44d9434816890a8882bf4ebc1b0` |
| `kernel-rust/lib/math/tests/gcd_kunit.c.rs` | `03024cbdf5aa04c3b57ff1f937070df1c7c248081e5c6f380225b576ff334867` |
| tested `lib/math/tests/gcd_kunit_rust.rs` (byte-identical) | `03024cbdf5aa04c3b57ff1f937070df1c7c248081e5c6f380225b576ff334867` |
| `kernel-rust/lib/math/tests/int_sqrt_kunit.c.rs` | `f309adaa0b6411d5546ca5abfea9c43709a179a49b964d94f2b74ee4e25a004b` |
| tested `lib/math/tests/int_sqrt_kunit_rust.rs` (byte-identical) | `f309adaa0b6411d5546ca5abfea9c43709a179a49b964d94f2b74ee4e25a004b` |
| `kernel-integration/linux-7.3.7/0108-div64-math-kunit-rust.patch` | `e76d4e68a6f71b93e993158df231c619c939cde53d3692376419f179ec9ddea6` |

`reconstruction.diff` is zero bytes.

## Build

- Kernel 7.3.7, x86_64, project LLVM/clang 23.1.7 and project Rust toolchain.
- Final incremental build: `BUILD_EXIT=0`, `grep -c "warning:"` = 0.
- Integration corrections made during bring-up (documented, algorithm preserved):
  - `mul_u64_add_u64_div_u64` uses `#[no_mangle]` because bindgen does not declare it
    (its declaration is conditionally hidden in `math64.h`); the symbol and plain
    `EXPORT_SYMBOL` are still emitted by `export_c_symbol!`.
  - The KUnit reference division no longer uses `u128 / u128`, which emits the unavailable
    `__udivti3`; a shift/subtract reference divider is used instead. Production code never
    divides u128.
  - The test oracles were corrected where the draft literals disagreed with the upstream
    semantics: `MAX*MAX+MAX` divided by `MAX` overflows to `!0`, and
    `123456789*987654321+42` divided by `1000000007` is `121932630`.
  - The KUnit `assert_eq!` override does not accept format messages, so the case-name
    strings are retained in the tables but not in assertion text.
- The Kconfig test options `CONFIG_GCD_KUNIT_TEST=y` and `CONFIG_INT_SQRT_KUNIT_TEST=y`
  are enabled in the test config, so these suites run through the real selection path.

## Runtime / KUnit

QEMU boot with the project harness at `-smp 2`:

```
# div64_rust: pass:2 fail:0 skip:3 total:5
ok 31 div64_rust
ok 38 math_gcd
ok 41 math_int_sqrt
INITRAMFS_TESTS_COMPLETE
```

The three skipped div64 cases are the `cfg(not(CONFIG_64BIT))` tests, not applicable on
x86_64. The div64 suite covers `iter_div_u64_rem` (fixed vectors plus 64 deterministic
pseudo-random small-quotient cases) and `mul_u64_add_u64_div_u64` (fixed vectors including
overflow and small-dividend paths plus 128 deterministic pseudo-random cases), all checked
against a shift/subtract reference divider and u128 multiply/add arithmetic.
`test_iter_div_u64_rem` runs in about 3.8 s and KUnit notes it should be marked slow; it
passes. The math suites preserve all 11 GCD and 21 int_sqrt cases in upstream order.

## Export matrix

- x86_64 emits exactly two exported symbols from `div64_rust.o`:
  `__ksymtab_iter_div_u64_rem` and `__ksymtab_mul_u64_add_u64_div_u64`; both are plain
  `EXPORT_SYMBOL`, matching upstream on this configuration.
- The 32-bit-only `__div64_32`, `div_s64_rem`, `div64_u64_rem`, `div64_u64`,
  `div64_s64_rem`, and `div64_s64` are compiled out on x86_64, exactly like upstream.
- The test files export nothing and add no module metadata beyond the upstream
  description/license (plus the upstream author for gcd).
- No `div64.o`, `gcd_kunit.o`, or `int_sqrt_kunit.o` C object exists in the build.

## Independent audit

- `evidence/div64-math-kunit/audit/verify-tinsel.md` (Tinsel/OpenRouter) found no x86_64
  functional defect. It flagged 32-bit/arch-override fidelity gaps: the 32-bit
  `div_u64_rem`/`div_u64` path used native u64 division (libcall risk and override bypass),
  `__div64_32` is weak in C while Rust emits a strong symbol, and the upstream `#ifndef`
  override guards cannot be expressed. The source was revised so the 32-bit helpers route
  through `__div64_32`; the weak-symbol/override and panic-vs-trap differences are documented
  as limitations rather than faked. Build and KUnit were rerun after the revision.
- The audit also noted cfg approximation by `CONFIG_64BIT` versus `__SIZEOF_INT128__`/
  `__LONG_WIDTH__` and the zero-divisor trap mechanism difference; both are documented.
- 32-bit and non-x86 paths remain uncompiled and unverified.

## Not claimed

- No 32-bit or non-x86 build: the six 32-bit-only division helpers are therefore unverified.
- No native in-kernel consumer stress test and no performance benchmark.
- Suite names necessarily changed from `math-gcd`/`math-int_sqrt` to valid Rust identifiers
  `math_gcd`/`math_int_sqrt`; parameterized cases run as one loop rather than per-case KUnit
  entries, which changes reporting granularity only.
- No claim is made about unrelated subsystems.

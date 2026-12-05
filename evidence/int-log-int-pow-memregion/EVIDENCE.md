# int_log/int_pow KUnit and memregion pure-Rust migration evidence

## Scope

- Deleted `lib/math/tests/int_log_kunit.c` and `lib/math/tests/int_pow_kunit.c` and replaced
  them with Rust KUnit suites `lib/math/tests/int_log_kunit_rust.rs` and
  `lib/math/tests/int_pow_kunit_rust.rs`.
- Deleted `lib/memregion.c` and replaced it with `lib/memregion_rust.rs`: a single static IDA
  plus the two plain-exported wrappers.
- `lib/math/tests/Makefile`: `int_log_kunit.o` / `int_pow_kunit.o` ->
  `int_log_kunit_rust.o` / `int_pow_kunit_rust.o`.
- `lib/Makefile`: `obj-$(CONFIG_MEMREGION) += memregion_rust.o`.
- No C fallback or shim.

## Artifact identity

| Artifact | SHA256 |
| --- | --- |
| `kernel-rust/lib/math/tests/int_log_kunit.c.rs` | `8756a39db9ce5f930bdd974df374351ac2ad570caf6934d48143c15e7177024f` |
| tested `lib/math/tests/int_log_kunit_rust.rs` (byte-identical) | `8756a39db9ce5f930bdd974df374351ac2ad570caf6934d48143c15e7177024f` |
| `kernel-rust/lib/math/tests/int_pow_kunit.c.rs` | `e758f9e18ebe928962aeaef9c4e4c8f05be5afea27fad24b6cadb104d48d2d87` |
| tested `lib/math/tests/int_pow_kunit_rust.rs` (byte-identical) | `e758f9e18ebe928962aeaef9c4e4c8f05be5afea27fad24b6cadb104d48d2d87` |
| `kernel-rust/lib/memregion.c.rs` | `51f887ad36dacf1763e770987435a58131527adef2aeb8346b75082c07c888d4` |
| tested `lib/memregion_rust.rs` (byte-identical) | `51f887ad36dacf1763e770987435a58131527adef2aeb8346b75082c07c888d4` |
| `kernel-integration/linux-7.3.7/0109-int-log-int-pow-memregion-rust.patch` | `f23940dcd837e19225bf402146370ddf1b69473089edf8401afe8a9546cd9af0` |

`reconstruction.diff` is zero bytes.

## Build

- Kernel 7.3.7, x86_64, project LLVM/clang 23.1.7 and project Rust toolchain.
- Final incremental build: `EXIT=0`, `grep -c "warning:"` = 0.
- `CONFIG_INT_LOG_KUNIT_TEST=y` and `CONFIG_INT_POW_KUNIT_TEST=y` are enabled in the test
  config, so those suites run through the real Kconfig selection path.
- Integration corrections during bring-up:
  - memregion exports use `#[no_mangle]` because `CONFIG_MEMREGION` is not enabled in the test
    config and `include/linux/memregion.h` only declares the prototypes under that config; the
    symbol names and plain `EXPORT_SYMBOL` are unchanged. The final patch keeps the real
    `CONFIG_MEMREGION` Makefile conditional.
  - `IDA_INIT_FLAGS` is a C macro and is not emitted by bindgen; the initializer composes the
    exact value `XA_FLAGS_ALLOC | 1` (`XA_FLAGS_LOCK_IRQ == XA_LOCK_IRQ == 1`) after the
    zero-initialized `struct ida`.
- Test harness caveat for memregion: `CONFIG_MEMREGION` is not enabled, so the test tree forced
  `obj-y += memregion_rust.o`. This validates compilation, linkage, exports and KUnit, not the
  Kconfig selection path.

## Runtime / KUnit

QEMU boot with the project harness at `-smp 2`:

```
ok 39 math_int_log
ok 40 math_int_pow
ok 62 memregion_rust
INITRAMFS_TESTS_COMPLETE
```

- `math_int_log: pass:2 fail:0` covers all 9 `intlog2` and 8 `intlog10` upstream vectors.
- `math_int_pow: pass:1 fail:0` covers all 9 upstream `int_pow` vectors, including the large
  result and `u64::MAX` base.
- `memregion_rust: pass:1 fail:0` allocates three IDs, verifies distinctness, frees the middle
  ID and verifies the IDA reuses exactly that lowest free ID, then frees the rest.

## Export matrix

- `nm vmlinux`: `__ksymtab_memregion_alloc` and `__ksymtab_memregion_free`, both plain
  non-GPL exports, matching upstream `EXPORT_SYMBOL`.
- No `memregion.o`, `int_log_kunit.o`, or `int_pow_kunit.o` C object exists in the build.
- Test files add no exports and preserve the upstream description/license.

## Independent audit

- Tinsel/OpenRouter adversarial audit of the larger min_heap/div64 work and deepseek audits are
  tracked separately; source-level findings, if any, are resolved before changing verification
  claims.

## Not claimed

- No 32-bit or non-x86 build of these objects.
- No native memregion consumer (ACPI NUMA/CXL/NVDIMM) runtime test and no performance benchmark.
- The static IDA initializer assumes the zeroed spinlock/xarray representation is the unlocked
  state on this configuration; that assumption is documented in the source and only validated
  on x86_64.
- Suite names changed from `math-int_log`/`math-int_pow` to valid Rust identifiers
  `math_int_log`/`math_int_pow`; parameterized cases run in one loop per upstream case function.
- No claim is made about unrelated subsystems.

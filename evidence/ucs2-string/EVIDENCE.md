# ucs2_string pure-Rust migration evidence

## Scope

- Deleted `lib/ucs2_string.c` (169 lines) and replaced it with `lib/ucs2_string_rust.rs`.
- `lib/Makefile`: the `CONFIG_UCS2_STRING` object is now `ucs2_string_rust.o`.
- `rust/bindings/bindings_helper.h`: added `#include <linux/ucs2_string.h>` so `#[export]`
  can type-check each function against its bindgen declaration.
- All seven exports remain plain `EXPORT_SYMBOL` (not GPL): `ucs2_strnlen`, `ucs2_strlen`,
  `ucs2_strsize`, `ucs2_strscpy`, `ucs2_strncmp`, `ucs2_utf8size`, `ucs2_as_utf8`.
- No C fallback, no export shim, and no call into the original C implementation.

## Artifact identity

| Artifact | SHA256 |
| --- | --- |
| `kernel-rust/lib/ucs2_string.c.rs` | `e87b6d73c53c8bed246763a4cdff56b189baa86f2b0f0d1cf53eff6d7805413a` |
| tested `lib/ucs2_string_rust.rs` (byte-identical) | `e87b6d73c53c8bed246763a4cdff56b189baa86f2b0f0d1cf53eff6d7805413a` |
| `kernel-integration/linux-7.3.7/0106-ucs2-string-rust.patch` | `d2101c8818b0d43cf80c3578305404c99c14d93465320a39940878fdd9f8a2fe` |

`reconstruction.diff` is zero bytes: the canonical source and the built source are identical.

## Build

- Kernel: Linux 7.3.7, x86_64, project LLVM/clang 23.1.7 and project Rust toolchain.
- Incremental build after applying the patch and regenerating bindings: `EXIT=0`.
- Warning scan: `grep -ci warning build.log` = 0.
- First integration attempt failed with seven `E0425` errors because `#[export]` requires the
  bindgen declaration and `linux/ucs2_string.h` was not yet included by `bindings_helper.h`.
  Adding the include and regenerating bindings fixed it; that fix is part of the final patch.
- Test harness caveat: the minimal test config does not enable `CONFIG_UCS2_STRING`, so the test
  tree forced `obj-y += ucs2_string_rust.o`. The final patch keeps the real Kconfig conditional.
  This validates compilation, linkage and KUnit, not the Kconfig selection path.

## Runtime / KUnit

QEMU boot of the rebuilt `bzImage` with the project initramfs:

```
    # Subtest: ucs2_string_rust
# ucs2_string_rust: pass:6 fail:0 skip:0 total:6
ok 61 ucs2_string_rust
INITRAMFS_TESTS_COMPLETE
```

QEMU exit status 124 is the harness timeout: the guest completed `INITRAMFS_TESTS_COMPLETE`, but
`poweroff -f` did not terminate this QEMU invocation. No test failed or skipped.

The six KUnit cases cover bounded length scanning, `strscpy` count 0/1/exact-fit/truncation/
embedded-NUL behaviour, `strncmp` ordering and NUL semantics, UTF-8 1/2/3-byte encodings,
whole-character truncation boundaries, surrogate-encoding behaviour, and a differential comparison
against an independent reference encoder for every `maxlength` in 0..23.

## Export matrix

- `nm vmlinux`: exactly one `T` symbol for each of the seven `ucs2_*` functions.
- `nm vmlinux`: `__ksymtab_` entries for all seven symbols.
- `export_c_symbol!` emits the plain (non-GPL) export form; GPL status is unchanged from the C file.
- `modules.builtin.modinfo`: `ucs2_string.description=UCS2 string handling`,
  `ucs2_string.license=GPL v2`, `ucs2_string.file=lib/ucs2_string_rust`.
- No `ucs2_string.o` C object exists in the build; only `ucs2_string_rust.o`.

## Independent audit

- `deepseek-v4.1-flash` adversarial verification: see `audit/verify-deepseek.md` once appended.
  Source-level findings, if any, are resolved before this migration is marked verified.

## Not claimed

- No 32-bit or non-x86 build of this object.
- No native EFI consumer test and no performance benchmark.
- The Kconfig selection path (`CONFIG_UCS2_STRING=y/m`) was not exercised by the forced-link harness.
- No claim is made about the rest of the kernel or about unrelated subsystems.

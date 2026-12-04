# parser Rust migration evidence (patch 0028)

## Scope

`lib/parser.c` is replaced by pure Rust `lib/parser_rust.rs` (canonical copy `kernel-rust/lib/parser.c.rs`). There is no C fallback implementation or export shim, and the original C implementation file is removed. The Rust object directly occupies the original built-in `obj-y` position.

## Fidelity

The implementation preserves upstream Linux 7.3.7 parser behavior, including:

- literal matching, `%%` escapes, NULL-pattern fallback tokens, and capture-limit behavior;
- eager capture side effects left behind by failed candidate patterns;
- exact `%s` width behavior, including signed/unsigned width conversion semantics;
- legacy `simple_strto*` partial-consumption behavior for `%d`, `%u`, `%o`, and `%x`;
- strict `kstrto*` behavior only where upstream uses it (`match_uint` and `match_u64`);
- exact `match_strlcpy` truncation/return behavior;
- exact `match_strdup` delegation to `kmemdup_nul(..., GFP_KERNEL)`;
- upstream single-level `*`/`?` wildcard backtracking behavior.

External kernel numeric/allocation services are used exactly where upstream used them; they are not C implementations of the migrated parser logic.

## Export validation

All nine upstream parser exports are present as ordinary non-GPL `EXPORT_SYMBOL` entries: `match_token`, `match_int`, `match_uint`, `match_u64`, `match_octal`, `match_hex`, `match_wildcard`, `match_strlcpy`, and `match_strdup`.

## Validation

- Artifact differential validation before integration: **1893 checks, 0 failures** against exact userspace transcriptions of upstream control logic. This was supporting evidence only, not counted as kernel validation.
- Warning-free kernel/module build with genuine `CONFIG_RUST=y`; final `bzImage` build `#48`.
- Embedded `parser_rust` KUnit: **8/8 pass**.
- Regression boot reached `INITRAMFS_TESTS_COMPLETE`.
- Final scanned QEMU log contains zero `WARNING`, `BUG:`, `Oops`, panic, or failing KUnit reports.
- UUID/packing/bust_spinlocks and prior regression suites remained passing in the same boot.

## Reconstruction

Applying `0028-parser-rust.patch` to the exact post-0027 reconstruction tree reproduces the tested integrated tree with **zero differences** (`reconstruction.diff` is empty).

## Limitations

- x86-64 tiny-config QEMU/KUnit evidence only.
- No production workload, non-x86, broad distro configuration, sanitizer, fuzzing, allocation-failure injection, or concurrent-input-mutation validation is claimed.
- No separate upstream parser KUnit suite exists in the baseline; confidence comes from the embedded semantic suite, artifact differential testing, export validation, and full regression boot.

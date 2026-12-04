# cmdline migration evidence

Scope: Linux 7.3.7, tiny x86-64 QEMU/KUnit configuration only.

This checkpoint integrates the independently reviewed pure-Rust migration of `lib/cmdline.c` (`lib/cmdline_rust.rs`). No C fallback implementation, no C export shim. Rust object at the original `lib-y` position in `lib/Makefile`; original `lib/cmdline.c` deleted only after the replacement build-validated warning-free.

Independent review of the candidate artifact before integration:

- Verified `get_option` against upstream: early return before writing `pint` on empty input, leading-hyphen consumption even without an integer, unsigned wrapping negation then truncation to C `int`, exact comma/hyphen return codes, cursor advancement through the existing `simple_strtoull` ABI.
- Verified `get_range`/`get_options`: half-open range expansion with reparsing of the upper endpoint, exact signed subtraction-overflow fallback (`-1`/`INT_MAX` sign preservation), validation-mode (`nints == 0`) scratch/count behavior, saturation break, `ints[0] = i - 1`.
- Verified `memparse`: K/M/G/T/P/E suffix shift values in both cases, suffix consumption only when a number was parsed, exact shift-overflow saturation semantics (`checked_mul` by the same power of two is equivalent to upstream `check_shl_overflow`).
- Verified `parse_option_str`: the subtle observable cursor advancement when a prefix matches but is not an exact token (including options containing commas), exact NUL/comma terminator rule.
- Verified `next_arg`: destructive separators, first-equals-only detection independent of quote state (matching upstream exactly), opening-value quote removal, trailing quote removal ordering (including the no-double-effect interaction), bare-quote regression behavior, trailing-space skipping with exact Linux `_ctype` whitespace set (0x20, 0x09..0x0d, 0xa0).
- The `bindings::simple_strtol`/`simple_strtoull` calls are upstream's own external parser dependencies, not a C fallback of cmdline logic; those parsers remain unmigrated vsprintf/string subsystem code outside this file's scope.
- No bindings_helper.h change was required: `<linux/string.h>` was already included, so no header diff exists in this patch.
- No defects were found in the artifact; it compiled warning-free unmodified.

Validation recorded here:

- warning-free kernel/module build (zero compiler warnings/errors in final build log)
- upstream `cmdline` KUnit suite enabled builtin (`CONFIG_CMDLINE_KUNIT_TEST=y`): pass 9/9 — noint, lead-int, tail-int, range, range-overflow, next_arg quoted value, bare-quote regression, mixed tokens, memparse
- embedded `cmdline_rust` KUnit: pass 12/12
- full QEMU regression boot reached `INITRAMFS_TESTS_COMPLETE`; final log contains zero WARNING/BUG/Oops/panic reports and zero failing tests; upstream `test_hexdump` still passes all 1184 tests
- exact export surface in Module.symvers: `get_option`, `get_options`, `memparse`, `next_arg` as non-GPL EXPORT_SYMBOL; `parse_option_str` correctly absent from exports while remaining a globally visible vmlinux text symbol (`T parse_option_str` in System.map), exactly matching upstream
- patch `0023` applies to the validated twenty-two-patch reconstruction and reconstructs the tested tree with zero `diff -qr --no-dereference` differences (reconstruction.diff is empty — exact full-tree reconstruction)

Limitations: x86-64-only tiny configuration. No broad-config, non-x86, production, sanitizer, fuzzing, or subsystem migration claim is made.

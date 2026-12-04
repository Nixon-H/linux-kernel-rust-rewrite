# hexdump migration evidence

Scope: Linux 7.3.7, tiny x86-64 QEMU/KUnit configuration only.

This checkpoint integrates the independently reviewed pure-Rust migration of `lib/hexdump.c` (`lib/hexdump_rust.rs`). No C fallback implementation, no C export shim. Rust object at the original `obj-y` position in `lib/Makefile`; original `lib/hexdump.c` deleted only after the replacement build-validated warning-free.

Independent review of the candidate artifact before integration:

- Verified `hex_to_bin` branchless sign-mask arithmetic against the upstream C precedence model and a plain reference implementation for all 256 inputs (both matched exactly).
- Verified `hex2bin`/`bin2hex` contracts against upstream source: partial-write preservation, end-pointer return, no NUL termination.
- Verified `hex_dump_to_buffer` line-by-line against upstream: geometry validation order (rowsize clamp before divisibility fallback), group sizes 1/2/4/8, native-endian unaligned group loads, u8 manual-byte capacity checks (`linebuflen < lx + 2` before each byte, overflow NUL plus increment), per-group snprintf truncation emulation (payload `remaining - 1` then NUL), trailing-space removal, ASCII padding column and isprint escaping, snprintf-style would-have-been-length returns including the zero-length/zero-capacity edges.
- Verified `print_hex_dump` row splitting, per-row independent formatting, exact three-way prefix dispatch with dynamic level passthrough; `_printk` used only as output transport.
- Verified export surface: exactly `hex_asc`, `hex_asc_upper` (data) plus `hex_to_bin`, `hex2bin`, `bin2hex`, `hex_dump_to_buffer`, `print_hex_dump` as non-GPL EXPORT_SYMBOL, matching upstream; no `print_hex_dump_bytes` symbol (upstream header macro, correctly absent).
- One defect found in the artifact's embedded test oracle, not the implementation: `grouped_truncation_matches_snprintf_semantics` expected `"7db\0"` where the correct truncation of group `"7bdb32be"` is `"7bd\0"` (transposed digits). Fixed before final validation; confirmed by upstream exhaustive test passing both before and after.

Validation recorded here:

- warning-free kernel/module build; `bzImage` build produced (zero compiler warnings/errors in final build log)
- upstream `test_hexdump` module (`CONFIG_TEST_HEXDUMP=m`, loaded in initramfs): `all 1184 tests passed` — independent expected-output construction over full 131-byte fill-buffer comparison, randomized rowsize/groupsize/ascii combinations, and exhaustive output capacities 0..TEST_HEXDUMP_BUF_SIZE
- embedded `hexdump_rust` KUnit: pass 10/10 — export tables, all-256 hex_to_bin inputs, hex2bin/bin2hex contracts, endian-aware group references, validation fallback order, ASCII escaping, byte-exact u8/snprintf truncation, padding/zero-length edges, print prefix smoke
- full QEMU regression boot reached `INITRAMFS_TESTS_COMPLETE`; final log contains zero WARNING/BUG/Oops/panic reports and zero failing tests (only `panic` matches are the kernel command-line parameter)
- patch `0021` applies to the validated twenty-patch reconstruction and reconstructs the tested tree with zero `diff -qr --no-dereference` differences (reconstruction.diff is empty — exact full-tree reconstruction)

Limitations: x86-64-only tiny configuration; grouped endian-dependent output validated for little-endian only (big-endian paths implemented but not runtime-exercised). `print_hex_dump` validated by embedded smoke test, not byte-exact printk ring comparison. No broad-config, production, sanitizer, fuzzing, or subsystem migration claim is made.

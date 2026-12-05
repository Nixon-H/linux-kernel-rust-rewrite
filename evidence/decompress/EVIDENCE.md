# Evidence: lib/decompress.c pure-Rust migration

## Verdict

`lib/decompress.c` is verified as a pure-Rust migration in the recorded narrow x86-64 Linux 7.3.7 validation scope. The original C implementation is removed. There is no C fallback implementation and no C export shim.

## Implementation fidelity

The Rust implementation preserves:

- upstream compressed-format table order;
- exact two-byte magic matching for both gzip magics, bzip2, lzma, xz, lzo, lz4, and zstd;
- short-input behavior for `len < 2`;
- optional `name` output, including acceptance of a null `name` pointer;
- null name/decompressor behavior for unknown input through the sentinel;
- config-dependent absent decompressors as null function pointers;
- `__init` placement of `decompress_method` and init read-only placement of the format table;
- no upstream export metadata (upstream does not export this init-only function).

The format names are stored as fixed NUL-terminated byte arrays inside the Rust table rather than separate C string literals. That is an internal representation detail only; the externally observable returned pointer contents, lifetime, table order, size class, and semantics are preserved.

## Primitive-only helper boundary

`rust/helpers/decompress_diag.c` exposes only the upstream config-sensitive `pr_debug` primitive for the compressed-data magic diagnostic. It does not implement detection, selection, table traversal, exports, or a fallback algorithm. All implementation logic is Rust.

## Init-only validation design

Upstream marks `decompress_method` as `__init`; ordinary runtime KUnit text cannot legally call it after init memory is freed. The migration therefore validates the real function through a boot-time selftest while init memory is live. The boot selftest is registered with the same 32-bit self-relative initcall encoding required by `CONFIG_HAVE_ARCH_PREL32_RELOCATIONS`; an initial absolute-pointer experiment was incorrect, caused a boot fault, and was corrected rather than counted. Runtime KUnit attests that the real init-time validation completed successfully and that the expected symbols/table remain linked.

## Validation evidence

- final warning-free kernel/module build produced `bzImage` build `#62` after the sentinel correction;
- embedded `decompress_rust`: 2 passed, 0 failed;
- boot reached `INITRAMFS_TESTS_COMPLETE`;
- scanned final QEMU log contained no `WARNING`, `BUG:`, `Oops`, kernel panic, or failing-KUnit reports apart from the literal `panic=-1` text in the kernel command line;
- object inspection placed `decompress_method` in `.init.text` and the compressed-format table in `.init.rodata`;
- no `decompress_method` entry appears in `Module.symvers`, matching upstream's non-exported init-only status;
- applying patch `0035-decompress-rust.patch` to the patch-0034 reconstruction produced a tree exactly matching the tested integration tree (`reconstruction.diff` is empty);
- canonical source `kernel-rust/lib/decompress.c.rs` is byte-identical to the tested integrated source.

## Regression artifacts

The known `MODULE_LOAD_FAIL` messages for `test-kstrtox` and `rbtree_test`, when present, are the previously documented intentional upstream test-module artifacts and are not migration failures.

## Scope limitations

Validation is narrow: Linux 7.3.7, x86-64, the repository's tiny QEMU/KUnit configuration. All seven decompressor configs are enabled in this configuration. This evidence does not claim broad-config, non-x86, sanitizer, fuzzing, production, or full-subsystem validation.

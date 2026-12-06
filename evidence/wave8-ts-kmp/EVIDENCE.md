# Wave-8 KMP text search migration evidence

## Scope

- Deleted `lib/ts_kmp.c` and replaced it with `lib/ts_kmp_rust.rs`.
- The Rust textsearch core now calls `ts_kmp_init()` lazily on the first
  `textsearch_prepare`, registering the Rust `kmp` ops. This avoids a second
  built-in `module!` object.
- Preserved algorithm behavior: prefix-table construction, forward search with
  `state->offset`, `TS_IGNORECASE`, pattern/length accessors and the empty-pattern
  rejection.
- `ts_bm.c` and `ts_fsm.c` remain C consumers in this wave.

## Artifact identity

| Artifact | SHA256 |
| --- | --- |
| `kernel-rust/lib/ts_kmp.c.rs` | `f21eb20b635b20c2f19955f33716bcf9ba3220afad9d75cd1e1c1f7801496ed6` |
| tested `lib/ts_kmp_rust.rs` (byte-identical) | `f21eb20b635b20c2f19955f33716bcf9ba3220afad9d75cd1e1c1f7801496ed6` |
| updated `kernel-rust/lib/textsearch.c.rs` | `b9f08af48d651293aaab7164b47ff5e4a106b6fe0be6270ef800d95294aec1a0` |
| tested `lib/textsearch_rust.rs` (byte-identical) | `b9f08af48d651293aaab7164b47ff5e4a106b6fe0be6270ef800d95294aec1a0` |
| `kernel-integration/linux-7.3.7/0122-ts-kmp-rust.patch` | `dbb9cd6197cd868b7e567065889d53c6621a22a79b6e77a28234ffbc6a3d96d0` |

`reconstruction.diff` is zero bytes: patch 0122 reproduces both Rust files and the
Makefile exactly and removes `lib/ts_kmp.c`.

## Build

- Kernel 7.3.7, x86_64, ClangBuiltLinux clang 23.1.7, rustc 1.100.1.
- Final build: `BUILD_EXIT=0`, `grep -c "warning:"` = 0; `bzImage` #111.
- `CONFIG_TEXTSEARCH_KMP` is unset in the minimal config, so the object was
  force-linked `obj-y`; the production patch keeps the real Kconfig wiring.
- `lib/built-in.a` contains `ts_kmp_rust.o`; no C KMP symbols (`kmp_find`,
  `init_kmp`, `kmp_ops`) are present in `vmlinux`. The stale build-dir `ts_kmp.o`
  file is not linked.

## Runtime / KUnit

QEMU boot at `-smp 2`, KVM, `kunit.enable=1`, `kunit.filter_glob=ts_kmp_rust`:

```
ok 1 icase_match
ok 2 pattern_round_trip
# ts_kmp_rust: pass:2 fail:0 skip:0 total:2
ok 1 ts_kmp_rust
INITRAMFS_TESTS_COMPLETE
```

- Case-insensitive match of `Chicken` in `"the CHICKEN crossed"` returns 4.
- Pattern round-trip through `kmp_get_pattern`/`kmp_get_pattern_len` is byte-exact.
- The core's existing `textsearch_rust` suite (kmp/bm lookup, second occurrence,
  empty pattern, duplicate/unknown registration) remains the cross-module check.
- No Oops/BUG in the boot log.

## Not claimed

- `ts_bm.c` and `ts_fsm.c` are still C.
- `toupper`/`tolower` are implemented as ASCII case folding. Kernel `_ctype` leaves
  bytes >= 0x80 unchanged, so the observable mapping matches, but no locale/table
  equivalence is claimed.
- No 32-bit/non-x86 build; no netfilter consumer stress.

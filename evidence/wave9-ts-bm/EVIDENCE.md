# Wave-9 BM text search migration evidence

## Scope

- Deleted `lib/ts_bm.c` and replaced it with `lib/ts_bm_rust.rs`.
- The Rust textsearch core now also registers `ts_bm_init()` lazily on first prepare.
- Preserved BM behavior: bad-shift and good-shift tables, right-to-left
  `matchpat`, signed shift arithmetic, block-local search (the upstream limitation
  that matches spanning get_next_block boundaries are not found is retained),
  `TS_IGNORECASE`, pattern accessors and empty-pattern rejection.
- `ts_fsm.c` remains a C consumer in this wave.

## Artifact identity

| Artifact | SHA256 |
| --- | --- |
| `kernel-rust/lib/ts_bm.c.rs` | `66508729642b357d03ad3e64e3f7176bbce67e3d3c17548ca9bf4b07800298d7` |
| tested `lib/ts_bm_rust.rs` (byte-identical) | `66508729642b357d03ad3e64e3f7176bbce67e3d3c17548ca9bf4b07800298d7` |
| updated `kernel-rust/lib/textsearch.c.rs` | `91660d2ef858ce88d5ed104eb50a60314c17f017083484738e7e69bd3a6e6c04` |
| tested `lib/textsearch_rust.rs` (byte-identical) | `91660d2ef858ce88d5ed104eb50a60314c17f017083484738e7e69bd3a6e6c04` |
| `kernel-integration/linux-7.3.7/0123-ts-bm-rust.patch` | `1afcb78bfaa82a4d26a8f78d06feadbb153d23efc722515ae4a83eb7e84d3afc` |

`reconstruction.diff` is zero bytes: patch 0123 reproduces both Rust files and the
Makefile exactly and removes `lib/ts_bm.c`.

## Build

- Kernel 7.3.7, x86_64, ClangBuiltLinux clang 23.1.7, rustc 1.100.1.
- Final build: `BUILD_EXIT=0`, `grep -c "warning:"` = 0; `bzImage` #112.
- `CONFIG_TEXTSEARCH_BM` is unset in the minimal config, so the object was
  force-linked `obj-y`; the production patch keeps the real Kconfig wiring.
- No C BM symbols (`bm_find`, `init_bm`, `bm_ops`) are present in `vmlinux`;
  `ts_bm_init` is the Rust registration entry point.

## Runtime / KUnit

QEMU boot at `-smp 2`, KVM, `kunit.enable=1`, `kunit.filter_glob=ts_bm_rust`:

```
ok 1 find_in_text
ok 2 icase_find
# ts_bm_rust: pass:2 fail:0 skip:0 total:2
ok 1 ts_bm_rust
INITRAMFS_TESTS_COMPLETE
```

- `chicken` in `"We dance the funky chicken"` returns 19.
- `Chicken` matches `THE CHICKEN` at 4 with `TS_IGNORECASE`.
- The `textsearch_rust` cross-module suite (kmp/bm lookup, second occurrence,
  empty pattern, duplicate/unknown registration) is re-run as a regression gate.
- No Oops/BUG.

## Not claimed

- `ts_fsm.c` is still C.
- Case folding is ASCII; kernel `_ctype` leaves bytes >= 0x80 unchanged, so the
  observable mapping matches, but no table equivalence is claimed.
- No 32-bit/non-x86 build; no netfilter consumer stress or benchmark.

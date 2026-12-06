# Wave-10 FSM text search migration evidence

## Scope

- Deleted `lib/ts_fsm.c` and replaced it with `lib/ts_fsm_rust.rs`.
- The Rust textsearch core registers `ts_fsm_init()` lazily with `kmp` and `bm`.
- Preserved the FSM contract: token validation, type-to-ctype mapping, strict mode,
  `TS_FSM_HEAD_IGNORE`, SINGLE/PERHAPS/ANY/MULTI recurrences, block fetching and
  `match_start`/`state->offset` behavior. `TS_IGNORECASE` is rejected exactly as in C.
- The 256-entry ctype lookup table is built by a `const fn`; it was compared against the
  C initializer and matches all 256 entries with 0 mismatches.

## Artifact identity

| Artifact | SHA256 |
| --- | --- |
| `kernel-rust/lib/ts_fsm.c.rs` | `526e4265352ecf0513673075c5ed273c432542ddf031de2807d17b69b1c112be` |
| tested `lib/ts_fsm_rust.rs` (byte-identical) | `526e4265352ecf0513673075c5ed273c432542ddf031de2807d17b69b1c112be` |
| updated `kernel-rust/lib/textsearch.c.rs` | `ca4ba020b598e9561061e0cb006a7d4130da8f4b2dc76eb8dce0658767a43908` |
| tested `lib/textsearch_rust.rs` (byte-identical) | `ca4ba020b598e9561061e0cb006a7d4130da8f4b2dc76eb8dce0658767a43908` |
| `kernel-integration/linux-7.3.7/0124-ts-fsm-rust.patch` | `27855d2e9059bb660bd838e6aededa006bdd2c2849e7d735092f7e241a3d6dcf` |

`reconstruction.diff` is zero bytes: patch 0124 reproduces both Rust files and the
Makefile exactly and removes `lib/ts_fsm.c`.

## Build

- Kernel 7.3.7, x86_64, ClangBuiltLinux clang 23.1.7, rustc 1.100.1.
- Final build: `BUILD_EXIT=0`, `grep -c "warning:"` = 0; `bzImage` #113.
- `CONFIG_TEXTSEARCH_FSM` is unset in the minimal config, so the object was
  force-linked `obj-y`; the production patch keeps the real Kconfig wiring.
- No C FSM symbols (`fsm_find`, `init_fsm`, `fsm_ops`) are present in `vmlinux`;
  `ts_fsm_init` is the Rust registration entry point.

## Runtime / KUnit

QEMU boot at `-smp 2`, KVM, `kunit.enable=1`, `kunit.filter_glob=ts_fsm_rust`:

```
ok 1 strict_specific_match
ok 2 wildcard_match
# ts_fsm_rust: pass:2 fail:0 skip:0 total:2
ok 1 ts_fsm_rust
INITRAMFS_TESTS_COMPLETE
```

- Strict mode rejects `abc` in `"xxabc"` with `UINT_MAX`.
- A WILDCARD middle token matches `axc` at offset 0.
- The full `textsearch_rust` cross-module suite passes 4/4 with `kmp`, `bm` and `fsm`
  all resolved through the lazy Rust registrations, with `INITRAMFS_TESTS_COMPLETE`
  and no Oops.

## Ctype-table equivalence

The C `token_lookup_tbl[256]` initializer was parsed and compared against the Rust
`const fn build_lookup()` simulation: 256/256 entries equal, 0 mismatches, including
the Latin-1 ranges, digits (no `_X`), `_SP` for space and punctuation classes.

## Not claimed

- No exhaustive FSM pattern matrix or fuzzing; the two KUnit vectors plus the core
  cross-module suite are the runtime evidence.
- No 32-bit/non-x86 build; no netfilter consumer stress or benchmark.

# Wave-7 textsearch core migration evidence

## Scope

- Deleted `lib/textsearch.c` and replaced it with `lib/textsearch_rust.rs`.
- Makefile wiring: `obj-$(CONFIG_TEXTSEARCH) += textsearch_rust.o`.
- Preserved the five non-GPL exports: `textsearch_register`,
  `textsearch_unregister`, `textsearch_find_continuous`, `textsearch_prepare`,
  `textsearch_destroy`.
- No C fallback or shim. The three algorithm modules (`ts_kmp.c`, `ts_bm.c`,
  `ts_fsm.c`) are **not migrated in this wave**; they remain C consumers and were
  force-built for the gate so the Rust registry/lookup path is exercised by real
  algorithms. They register through the exported Rust functions.

## Foundation details

- The C RCU list is replaced by a fixed 16-slot pointer registry protected by a raw
  `spinlock_t`; registration, unregistration and lookup are serialized, while the
  algorithm `init`/`find`/`destroy` callbacks run outside the lock.
- `CONFIG_MODULE_UNLOAD` is disabled in this build, so the C `try_module_get`/
  `module_put` operations are compile-time no-ops and are not reproduced. Module-unload
  lifetime safety is therefore not claimed for configurations with unload enabled.
- `TS_AUTOLOAD` is implemented through `__request_module` with a `"ts_<algo>"` name.
- `ts_ops`/`ts_config`/`ts_state` are local `#[repr(C)]` layouts mirroring
  `include/linux/textsearch.h`; no `bindings_helper.h` change is required, so patch 0121
  is self-contained.

## Artifact identity

| Artifact | SHA256 |
| --- | --- |
| `kernel-rust/lib/textsearch.c.rs` | `4968c6c2e3cbef36350ca5852d136e5e868ac83b8b1528569f1c115ca7a50150` |
| tested `lib/textsearch_rust.rs` (byte-identical) | `4968c6c2e3cbef36350ca5852d136e5e868ac83b8b1528569f1c115ca7a50150` |
| `kernel-integration/linux-7.3.7/0121-textsearch-core-rust.patch` | `fec12c5fcc34a7ae6c5c24b0ea3de90e7c6e433d832de69c46ade8c6ec609396` |

`reconstruction.diff` is zero bytes: patch 0121 reproduces the Rust source and the
Makefile exactly and removes the C file.

## Build

- Kernel 7.3.7, x86_64, ClangBuiltLinux clang 23.1.7, rustc 1.100.1.
- Final build: `BUILD_EXIT=0`, `grep -c "warning:"` = 0; `bzImage` #110.
- `CONFIG_TEXTSEARCH` is unset in the minimal config, so the core and the three C
  algorithm objects were force-linked `obj-y` for the gate; the production patch keeps
  the real `obj-$(CONFIG_TEXTSEARCH)` wiring.

## Runtime / KUnit

QEMU boot at `-smp 2`, KVM, `kunit.enable=1`,
`kunit.filter_glob=textsearch_rust`:

```
ok 1 find_kmp_and_bm
ok 2 next_occurrence
ok 3 empty_pattern_rejected
ok 4 register_duplicate_and_unknown
# textsearch_rust: pass:4 fail:0 skip:0 total:4
ok 1 textsearch_rust
INITRAMFS_TESTS_COMPLETE
```

- `kmp` and `bm` are found through the new registry, `textsearch_prepare` calls their
  C `init`, and `textsearch_find_continuous` finds "chicken" at offset 19.
- The second occurrence of "chicken" is found at offset 8 through the private
  `ts_next`, exercising the `find` + `finish` path.
- A zero-length pattern returns `-EINVAL`; duplicate registration returns `-EEXIST`;
  unregistering an unknown ops returns `-ENOENT`.
- No Oops/BUG in the boot log.

## Export matrix

`nm vmlinux` shows `__ksymtab_` and `T` entries for all five symbols; no
`textsearch.o` C object is linked.

## Independent audit

Tinsel reviewed the final source. One real Rust UB was found and fixed: `ts_state.cb` is
only 4-byte aligned, so it is now accessed with `read_unaligned`/`write_unaligned` at
explicit offsets instead of an 8-byte-aligned struct cast. The duplicate-registration scan
now checks for a NULL name, the context layouts have compile-time size/offset asserts, and
the test error helper no longer treats NULL as success. The source refuses to compile with
lockdep/debug spinlock enabled. Missing module pinning, the 16-slot cap and RCU-reader
serialization are documented limitations. The audit's GPL-export claim was rejected: this
tree's C file uses plain `EXPORT_SYMBOL`. Raw output and adjudication are in `audit/`.

## Not claimed

- `ts_kmp.c`, `ts_bm.c` and `ts_fsm.c` are still C; this wave migrates the core only.
- The RCU-reader semantics are replaced by a spinlock; readers are serialized and no
  RCU grace-period/performance parity is claimed.
- Module-unload safety (`CONFIG_MODULE_UNLOAD=y`) is not preserved/tested.
- The registry is capped at 16 algorithms (the upstream list is unbounded).
- No 32-bit/non-x86 build and no netfilter consumer stress.

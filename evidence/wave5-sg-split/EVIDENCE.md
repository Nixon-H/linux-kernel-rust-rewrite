# Wave-5 scatterlist split migration evidence

## Scope

- Deleted `lib/sg_split.c` and replaced it with `lib/sg_split_rust.rs`.
- Makefile wiring: `obj-$(CONFIG_SG_SPLIT) += sg_split_rust.o`.
- Export preserved: `sg_split` (`EXPORT_SYMBOL`, non-GPL).
- No C fallback or shim. The scatterlist walker, physical/mapped split tables,
  error paths, partial-allocation cleanup and `sg_mark_end` handling are Rust.
- `kzalloc` is a static inline in the C headers and has no symbol/binding, so the
  Rust port allocates with `__kmalloc_noprof` and zeroes the block explicitly.
  `struct scatterlist` is taken from `bindings::scatterlist` so the layout follows
  the kernel configuration.

## Artifact identity

| Artifact | SHA256 |
| --- | --- |
| `kernel-rust/lib/sg_split.c.rs` | `fee1fd74ed21d582741efd1790cbffb9c720bf3612d57842dbeb466ce55bb645` |
| tested `lib/sg_split_rust.rs` (byte-identical) | `fee1fd74ed21d582741efd1790cbffb9c720bf3612d57842dbeb466ce55bb645` |
| `kernel-integration/linux-7.3.7/0119-sg-split-rust.patch` | `fa6c8f643539a917e3356672ee3d6fe15165e56a9461bd30b425b45f6dd77086` |

`reconstruction.diff` is zero bytes: patch 0119 reproduces the Rust source and the
Makefile exactly and removes the C file.

## Build

- Kernel 7.3.7, x86_64, ClangBuiltLinux clang 23.1.7, rustc 1.100.1.
- Final build: `BUILD_EXIT=0`, `grep -c "warning:"` = 0; `bzImage` #99.
- `CONFIG_SG_SPLIT` is unset in this minimal config, so the object was force-linked
  `obj-y` for the gate; the production patch keeps the real
  `obj-$(CONFIG_SG_SPLIT)` wiring.

## Runtime / KUnit

QEMU boot at `-smp 2`, KVM, `kunit.enable=1`, `kunit.filter_glob=sg_split`:

```
    # Subtest: sg_split
    1..1
    # split_two_entries_with_skip.speed: normal
    ok 1 split_two_entries_with_skip
ok 1 sg_split
INITRAMFS_TESTS_COMPLETE
```

The KUnit case builds a two-entry input list (lengths 100 and 200), skips 50 bytes and
splits into 100 + 150 bytes. It verifies the output entry count, offsets (50, 10, 60),
lengths (50, 50, 150), end marking, DMA address/length clearing to zero, and frees the
allocated output lists. The boot log has no Oops/BUG and reaches
`INITRAMFS_TESTS_COMPLETE`.

## Export matrix

`nm vmlinux` shows `__ksymtab_sg_split` and `T sg_split`; no `sg_split.o` C object is
linked.

## Not claimed

- No 32-bit/non-x86 build.
- No mapped-input (`in_mapped_nents != 0`) KUnit case; the mapped table path is
  compile- and symbol-verified only.
- No real block/IPsec/crypto consumer stress.
- The `CONFIG_SG_SPLIT=y/m` composite path was not exercised (forced builtin).
- Invalid `nb_splits == 0` returns `-ENOMEM` instead of reproducing the C
  `ZERO_SIZE_PTR` dereference; valid-input behavior is unchanged.

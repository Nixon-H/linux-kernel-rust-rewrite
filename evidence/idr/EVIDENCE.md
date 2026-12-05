# Evidence: `lib/idr.c` / IDA pure-Rust migration

## Status

Validated candidate for verification. This file is evidence for the final candidate only after the independent final-verification report referenced below is included and adjudicated.

## Canonical and integrated identity

- Canonical: `kernel-rust/lib/idr.c.rs`
- Integrated/tested: `.cache/xarray-multi-rust-src/lib/idr_rust.rs`
- Canonical SHA256: `dc4fb6f24b8742f5372836e7b87a9faf81243182f1f64d1da2b0aa8e5950aa55`
- Integrated SHA256: `dc4fb6f24b8742f5372836e7b87a9faf81243182f1f64d1da2b0aa8e5950aa55`
- The files are byte-identical.

## Patch and reconstruction

- Patch: `kernel-integration/linux-7.3.7/0096-idr-rust.patch`
- Patch SHA256: `9912922f8aaf7f92bac097fafd14a1ff849f0e6bcb77a372ed92d2161d691727`
- Patch length: 1554 lines
- Reconstruction diff: `reconstruction.diff`, zero bytes
- Reconstruction used the exact upstream 668-line `lib/idr.c` preimage (SHA256 `1a173b7c0c4a0526073337d9e564f42126fe9809563389f47de1911e285763c4`, matching the deletion preimage in the foreign patch), the post-radix `lib/Makefile` preimage, and the pre-idr `rust/helpers/radix_tree.c` preimage. Applying the patch reproduced the tested files exactly with no rejects.

## Build

- Final full kernel/module build log: `build.log`
- Final build: `#32`
- Toolchain/config: `CONFIG_CC_IS_CLANG=y`, `CONFIG_LD_IS_LLD=y`, `CONFIG_RUST=y`
- Compiler warning lines matching `warning:`: 0
- Compiler/build error lines matching `error:`: 0
- The build completed both the built-in kernel and enabled modules.

## Runtime validation

Runtime log: `qemu.log`.

Required positive evidence:

- `INITRAMFS_ALIVE` present
- `INITRAMFS_TESTS_COMPLETE` present
- Unchanged upstream `lib/test_ida.c` oracle, built in with `CONFIG_TEST_IDA=y`: `IDA: 147403 of 147403 tests passed`
- Embedded `idr_rust` KUnit: `pass:4 fail:0 skip:0 total:4`

Negative scan:

- `BUG:`: 0
- `Oops`: 0
- `Kernel panic`: 0
- `not ok`: 0
- `WARNING:`: 0

The upstream IDA oracle intentionally exercises invalid `ida_free` calls. In this kernel configuration `CONFIG_BUG` is not set, so the upstream `WARN` macro compiles to the no-output form. The Rust migration invokes the exact upstream WARN macro through the primitive helper `rust_helper_rt_warn_ida_free`; consequently the absence of runtime warning text is the expected upstream behaviour under this configuration, not a missing check.

## Export matrix

Final `Module.symvers` contains exactly the upstream kernel exports for this target:

GPL exports:

- `idr_alloc_u32`
- `idr_alloc`
- `idr_remove`
- `idr_find`
Plain exports:

- `idr_alloc_cyclic`
- `idr_replace`
- `idr_for_each`
- `idr_get_next_ul`
- `idr_get_next`
- `ida_alloc_range`
- `ida_find_first_range`
- `ida_free`
- `ida_destroy`

`module-symvers.txt` is the complete final matrix. No missing or extra target exports were accepted.

## Independent audit and adjudication

Reports are preserved in `audit/`.

Substantiated defects corrected before this final candidate included:

- missing `*nextid` publication in `idr_alloc_u32`;
- incorrect retry-entry encoding and incorrect local radix iterator initialization;
- ad hoc rather than exact radix iteration in `idr_for_each`/`idr_get_next_ul`;
- signed rather than upstream unsigned retry comparison in `idr_alloc_cyclic`;
- hard-coded rather than `BITS_PER_LONG`-relative bitmap word indexing;
- incorrect `xas_not_node` transcription;
- incorrect assignment timing in the IDA value-to-bitmap upgrade path;
- invented module metadata/init artifact;
- unsigned rather than exact signed `int base` conversion in `idr_for_each`;
- Rust references to shared xarray storage replaced by raw pointer formation;
- approximate once-only warning behaviour replaced by a primitive helper invoking the exact upstream `WARN(1, ...)` macro;
- width and `CONFIG_BASE_SMALL` portability corrections.

Refuted audit allegations included:

- `XAS_RESTART` is not 1 in this tree; upstream `include/linux/xarray.h` defines it as `(struct xa_node *)3UL`, matching the Rust transcription.
- `xas_error()` in this tree is exactly `xa_err(xas->xa_node)`, not a special-case wrapper.
- `XA_PRESENT` is exactly 8 in this tree.
- The upstream-present mark/filter value and chunk constants were checked against the actual headers rather than reviewer assumptions.

The final independent verification report found one concrete remaining mismatch: upstream `idr_replace` is plain `EXPORT_SYMBOL`, not GPL. That mismatch was corrected in the final candidate and the final `Module.symvers` verifies `EXPORT_SYMBOL` for `idr_replace`. The report found no other concrete valid-input semantic, memory-safety, locking/RCU, integer-width/sign, or iterator/xas transcription divergence. Known minor limitation: upstream's userspace-only `#ifndef __KERNEL__` IDA dump helper is not part of the kernel Rust implementation; kernel behaviour and the in-kernel upstream IDA oracle are fully covered by this evidence.

## Foreign artifact handling

The original foreign evidence files were preserved as:

- `foreign-EVIDENCE.md.preserved`
- `foreign-build.log.preserved`
- `foreign-qemu.log.preserved`

They were not trusted as validation evidence.

# xarray migration evidence

`lib/xarray.c` is implemented in pure Rust by canonical `kernel-rust/lib/xarray.c.rs` plus `xarray_xas.rs`, `xarray_api.rs`, and `xarray_encoding.rs`. The original C implementation is removed and `lib-y` builds `xarray_rust.o`. There is no C fallback implementation and no C export shim. `rust/helpers/xarray.c` contains primitive-only wrappers for RCU accessors, exact lock flavors, bitmap bit operations, slab-cache access, warning predicates, and radix-tree-node cache/free primitives; it contains no XArray traversal, allocation accounting, state-machine, mark-propagation, or export logic.

Independent validation of the initially generated draft found real defects before acceptance: the multi-index configuration did not compile because of a sibling type mismatch, the integration emitted warnings, and the embedded multi-index test used an incorrect hand-written order encoding. These were corrected. The final embedded test now uses the upstream `xas_set_order()` encoding for an order-2 entry (`xa_shift=0`, `xa_sibs=3`).

## Validation

- Final `CONFIG_XARRAY_MULTI=y` build: warning-free; bzImage build #4.
- Final non-`CONFIG_XARRAY_MULTI` build: warning-free; bzImage build #3.
- Final multi-index QEMU boot: `INITRAMFS_TESTS_COMPLETE`; zero kernel `WARNING`, `BUG`, `Oops`, panic, or failing-KUnit reports in the scan.
- Final non-multi QEMU boot: `INITRAMFS_TESTS_COMPLETE`; zero kernel `WARNING`, `BUG`, `Oops`, panic, or failing-KUnit reports in the scan.
- Embedded `xarray_rust` KUnit: 5/5 in both configurations.
- Unchanged upstream `test_xarray`: `6782383 of 6782383 tests passed` in both configurations, matching the independently built C baseline under `CONFIG_XARRAY_MULTI=y`.
- Export matrix exact in both configurations: all 41 upstream exports present with exact plain/GPL metadata when multi-index support is enabled; exactly the 34 non-multi exports present and all seven multi-only exports absent when disabled.
- Canonical Rust sources are byte-identical to the tested integration sources.
- Patch `0057-xarray-rust.patch` applies to the post-0056 reconstruction baseline and reconstructs every touched file with zero differences (`reconstruction.diff` empty).

## Scope limitations

Validation is x86-64 Linux 7.3.7 QEMU/KUnit only. Lockdep/KCSAN, allocation-failure injection, true multi-core stress, radix-tree/IDR consumer stress, non-x86 validation, production readiness, and performance parity are not claimed. The nested KVM environment exposed only one boot CPU. `test_xarray` passing 6,782,383 checks in both configurations is strong narrow-scope evidence but not a complete concurrency proof.

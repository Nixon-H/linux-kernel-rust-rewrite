# union_find migration evidence

`lib/union_find.c` is implemented by canonical pure-Rust source `kernel-rust/lib/union_find.c.rs`; the original C implementation was removed and `obj-$(CONFIG_UNION_FIND)` now builds `union_find_rust.o`. There is no C fallback implementation and no C export shim. `rust/bindings/bindings_helper.h` includes the upstream union-find header solely so bindgen exposes the existing ABI type/prototypes to Rust.

Rust implements exact upstream union-by-rank and path-halving behavior, including branch/tie direction, parent-before-rank store ordering, wrapping unsigned rank arithmetic, module metadata, and ABI. `uf_find` and `uf_union` intentionally remain non-exported because upstream exports neither symbol.

## Validation

- Warning-free final kernel/module build; `bzImage` build `#108`; no objtool warning.
- QEMU reached `INITRAMFS_TESTS_COMPLETE`.
- Embedded `union_find_rust` KUnit passed, including a structural oracle proving upstream path-halving order rather than accidental full-compression behavior.
- `nm` confirms global text symbols `uf_find` and `uf_union` in the Rust object, while `Module.symvers` correctly contains no exports for them.
- Canonical/tested source sha256 `0c5d355bfc61cc61ce7e51ca33a76761cdd79ee052568c28f3ec31decb7e39c3`.
- Patch `0056-union-find-rust.patch` reconstructs the tested integration tree with zero differences (`reconstruction.diff` is empty).
- Final log scan found zero kernel `WARNING`, `BUG:`, `Oops`, panic, or positive failing-KUnit counts.

## Configuration and scope limitations

Validation is the recorded x86-64 Linux 7.3.7 QEMU/KUnit configuration with `CONFIG_UNION_FIND=y` enabled through cpuset/cgroup configuration. The nested KVM environment does not establish reliable multi-CPU execution, so true concurrent cpuset-consumer behavior and production SMP stress are not claimed. Allocation-failure injection, lockdep/KCSAN validation, non-x86 validation, production readiness, and performance parity are not claimed.

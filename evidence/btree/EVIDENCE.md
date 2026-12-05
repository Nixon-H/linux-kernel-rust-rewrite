# btree Rust migration evidence

## Artifact identity

- Canonical: `kernel-rust/lib/btree.c.rs`
- Canonical SHA256: `47c568db9e0185bed90a7858cc9dbe80fa4261821203ac2930dd9c8e5bf8b35c`
- Integrated SHA256: `47c568db9e0185bed90a7858cc9dbe80fa4261821203ac2930dd9c8e5bf8b35c`
- The canonical and tested files are byte-identical.

## Patch and reconstruction

- Patch: `kernel-integration/linux-7.3.7/0097-btree-rust.patch`
- Patch SHA256: `379919318e1b326d6362058faf2163716425bf7ee17f15bf3a54856f777524ab`
- Patch length: 1769 lines
- Reconstruction diff: `reconstruction.diff`, zero bytes
- The patch intentionally does not alter upstream `lib/Kconfig`; the foreign draft's cosmetic prompt change was rejected. `CONFIG_BTREE=y` was enabled in the validation configuration so the conditional library and its in-kernel tests were actually compiled and executed.

## Build

- Final full kernel/module build log: `build.log`
- Final build: `#34`
- `CONFIG_RUST=y` and `CONFIG_BTREE=y` are present in `config`.
- Compiler warning lines matching `warning:`: 0
- Compiler/build error lines matching `error:`: 0
- The build completed the built-in kernel and enabled modules.

## Runtime validation

Runtime log: `qemu.log`.

Positive evidence:

- `INITRAMFS_ALIVE` present
- `INITRAMFS_TESTS_COMPLETE` present
- Embedded `btree_rust` KUnit: `pass:3 fail:0 skip:0 total:3`

Negative scan counts:

- `WARNING:`: 0
- `BUG:`: 0
- `Oops`: 0
- `Kernel panic`: 0
- `not ok`: 0

The embedded tests exercise 32/64/128-bit insertion, lookup, update, removal, predecessor lookup, merge, visitor order/counts, grim-visitor destruction, and 500-key stress behaviour. Broad consumer stress, fault injection, non-x86 runtime validation, and performance parity are not claimed.

## Export matrix

`module-symvers.txt` is the complete final matrix. Exactly the 21 upstream target exports are present and all are GPL exports: `btree_geo32`, `btree_geo64`, `btree_geo128`, `btree_alloc`, `btree_free`, `btree_init_mempool`, `btree_init`, `btree_destroy`, `btree_last`, `btree_lookup`, `btree_update`, `btree_get_prev`, `btree_insert`, `btree_remove`, `btree_merge`, `visitorl`, `visitor32`, `visitor64`, `visitor128`, `btree_visitor`, and `btree_grim_visitor`.

## Independent verification

Independent swarm verification reports are preserved in `audit/`. The initial foreign draft was not trusted. Corrections made before acceptance included exact geometry/word-size handling, warning-free public documentation, upstream module authorship, private cache state, exact error constants, rejection of the foreign Kconfig prompt mutation, and exact reconstruction packaging.

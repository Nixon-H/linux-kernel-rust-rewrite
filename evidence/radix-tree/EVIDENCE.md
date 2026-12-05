# radix-tree migration evidence

## Scope and implementation boundary

`lib/radix-tree.c` is migrated to `kernel-rust/lib/radix-tree.c.rs` / `lib/radix_tree_rust.rs`. All radix-tree/IDR-free-list algorithms are Rust: node allocation policy, preload accounting, tree extension/shrinkage, creation, insertion, lookup, replacement, tags, iterators, gang lookup, deletion, IDR free-slot search, destruction, node RCU teardown, CPU-hotplug preload cleanup, and initialization sequencing. There is no C implementation of a radix-tree algorithm and no C export shim.

`rust/helpers/radix_tree.c` is primitive-only interoperability for kernel macros and services that do not expose Rust bindings directly: per-cpu/local-lock access, slab allocation/free, RCU callback registration, kmemleak, list-head primitives, cache creation, cpuhp registration, and diagnostic primitives. `lib/radix_tree_support.c` contains only upstream data instantiation for the shared `radix_tree_node_cachep` pointer and `radix_tree_preloads` per-cpu object plus the upstream-required GPL per-cpu export. Moving that data out of `rust/helpers` is deliberate: the kernel Rust build automatically exports all globally defined helper symbols, which would otherwise incorrectly export upstream-internal `radix_tree_node_cachep`. Neither file contains radix-tree algorithmic logic.

## Independent review and disposition

Chunked independent Tinsel audits and final focused verification reports are preserved in `audit/`. The foreign draft was not trusted. Review and follow-up line comparison substantiated and corrected these defects before acceptance:

- `radix_tree_next_chunk` discarded the final descend/hole-search offset and recomputed it incorrectly from the index.
- Gang lookup loops did not faithfully implement `radix_tree_iter_init`, `radix_tree_next_slot`, or retry/update behavior; they were rewritten to the upstream macro semantics.
- RCU dereferences/assignments used insufficiently precise plain accesses; final code uses the exact volatile/release helper bindings.
- `XA_RETRY_ENTRY` encoding, RCU-free slot/tag clearing width, kmemleak update placement, and preload fallback behavior were corrected.
- Width/config assumptions were hardened: `BITS_PER_LONG` is architecture-derived, `XA_CHUNK_SHIFT` is 4 under `CONFIG_BASE_SMALL` and 6 otherwise, tag-word count derives from `XA_CHUNK_SIZE`, arr indexing uses all tag words, and error pointers use `c_long`.
- Internal-entry discrimination was corrected to exact upstream `(entry & 3) == 2`; a regression KUnit case covers valid low-bit value entry `3`.
- `idr_get_free` now preserves exact `offset` state across the upstream `goto grow` path.
- Compile-time assertions corresponding to the upstream `BUILD_BUG_ON` checks are present.
- The export surface was corrected: all 20 upstream plain exports are present, `radix_tree_preloads` is the sole radix-related GPL export, and internal globals including `radix_tree_node_cachep`, `idr_get_free`, `radix_tree_node_rcu_free`, iterator-internal replace/clear functions, and `__radix_tree_lookup`/`__radix_tree_replace` are not exported.

Final focused independent verification of the corrected iterator, gang-loop, IDR grow/climb, tag-word, and primitive regions returned no BLOCKER, MAJOR, or MINOR findings. The primitive review's claim that `entry_to_node` should mask `~3` was objectively refuted: upstream explicitly masks `~RADIX_TREE_INTERNAL_NODE` (`~2`), while the separate internal-entry test uses mask 3. Its `ffs` naming observation is non-semantic because the helper implements upstream zero-based `__ffs` behavior at its only use. Its `all_tag_set` uncertainty is resolved by upstream `bitmap_fill(..., RADIX_TREE_MAP_SIZE)`, which masks tail bits exactly as implemented. Earlier gang/IDR audit outputs that reported the pre-fix iterator and grow defects are retained as evidence history; those defects are fixed in the final source. The audit claim that `radix_tree_tagged` should be `bool` was refuted by the upstream prototype and definition returning `int`.

DeepSeek Flash verification remains unavailable because the shared OpenRouter account previously rejected the verification completion budget with HTTP 402. This is disclosed rather than misrepresented; completed independent verification is Tinsel static review plus runtime oracle validation.

## Validation performed

- Correct LLVM/Clang full kernel build: zero errors and zero warning lines; `bzImage` build `#27` completed.
- QEMU reached `INITRAMFS_ALIVE` and `INITRAMFS_TESTS_COMPLETE` under the final source.
- Embedded `radix_tree_rust` KUnit passed 4/4, including exact insert/lookup/delete, multi-level indices, tag semantics, gang order, duplicate insertion, and the valid low-bit value-entry regression.
- Unchanged upstream `test_xarray` oracle passed 6782383/6782383 tests. This exercises the shared radix-tree node slab cache and node RCU-free path used by the already migrated XArray.
- Unchanged upstream `test_bitmap` also passed 391544/391544 in the same boot, confirming no regression to the adjacent verified bitmap migration.
- Failure scan found no `WARNING:`, `BUG:`, `Oops`, `Kernel panic`, or `not ok` patterns.
- Exact x86-64 export matrix verified in `module-symvers.txt`: 20 upstream plain exports present; `radix_tree_preloads` is GPL; no forbidden internal radix/IDR symbols are exported.
- Canonical/tested Rust byte identity: `c6faf94b670581fbfb96ea1812538303b8c22aa06a0317a8cc5ce09f905d88e3` / `c6faf94b670581fbfb96ea1812538303b8c22aa06a0317a8cc5ce09f905d88e3`.
- Patch SHA256 `a2568b8401b7a4a1f7747325fe4b24992738a873eb72624e54dd11debd13fecf`; `kernel-integration/linux-7.3.7/0095-radix-tree-rust.patch` reconstructs the tested integration with zero differences (`reconstruction.diff` is empty).

## Explicit limitations

x86-64 QEMU/KUnit evidence only. `CONFIG_BASE_SMALL`, 32-bit, NUMA interactions, true multi-core stress, lockdep/KCSAN/KASAN fault injection, broad page-cache/IDR consumer stress, non-x86 validation, production readiness, and performance parity are not claimed. The primitive helper/data boundary is documented above and is not an algorithmic C fallback.

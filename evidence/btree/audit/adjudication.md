# btree independent audit adjudication

Independent Tinsel core audit: `btree-final-core.md`.

Disposition of findings:

- F-01 geometry objects immutable: valid ABI concern. Corrected before acceptance; `btree_geo32/64/128` are now mutable static objects matching the upstream non-const exported data ABI.
- F-02 extra global `btree_cachep`: valid. Corrected before acceptance; cache state is private Rust static state and is not an exported/global C symbol.
- F-03 module exit/name: upstream `CONFIG_BTREE` is `bool`, so the upstream `__exit` path is dead in the validated built-in configuration. The final patch deliberately does not apply the foreign Kconfig prompt mutation. The Rust init performs the same slab-cache creation; upstream authorship metadata is preserved.
- F-04 null-function invalid-input difference: invalid input only; not a valid-input divergence.
- F-05 node zeroing: informational only; `NODESIZE` is divisible by the word size in supported configurations.
- U-01 Kconfig/Makefile: closed. Final patch leaves upstream Kconfig unchanged and switches `lib/btree.o` to `lib/btree_rust.o` under the same `CONFIG_BTREE` expression.
- U-02 initcall level: accepted for the built-in bool configuration. Rust module initialization performs the required cache creation before ordinary btree users in the validated boot.
- U-03 wrappers: manually inspected. Helpers are primitive-only forwarding wrappers for slab/mempool/BUG_ON and create the exact `"btree_node"` cache with upstream size/alignment arguments. No algorithmic C fallback exists.
- U-04 data export mechanism: closed by final `Module.symvers`; all 21 upstream target exports are present as GPL exports.
- Shared upstream zero-key/invalid-empty-tree UB observations are upstream semantic hazards preserved for 1:1 compatibility, not introduced migration regressions.

The audit otherwise explicitly found no valid-input divergence in lookup, update, predecessor iteration, insertion, removal, rebalancing, tree merge, visitors, mempool ownership, key widths, split/merge ordering, or retry logic.

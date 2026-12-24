# Batch 0208 — mm/interval_tree.c — Evidence

## Scope
Both INTERVAL_TREE_DEFINE instantiations (file-backed vm_area_struct and
anonymous anon_vma_chain) plus the nine public rmap wrappers — the
reverse-mapping interval lookup machinery. Largest macro-expansion
transcription to date (~830 lines).

## Composition resolutions (all upstream-verified)
- rb_erase_augmented/__rb_erase_augmented are header-inlines every consumer
  compiles itself — transcribed textually-exact in this crate (the same
  object-code shape upstream produces). WRITE_ONCE sites volatile.
- The case-3 successor do-while ordering transcribed statement-exact
  (parent=successor; successor=tmp; tmp=tmp->rb_left).
- rb_insert_augmented/rb_insert_augmented_cached/rb_erase_augmented_cached
  wrapper compositions exact over the real exported __rb_insert_augmented
  and __rb_erase_color (consumed cross-Rust from migrated lib/rbtree).
- anon_vma_chain/anon_vma bindgen-opaque: manual layout reconstruction
  composing layout-tested bindgen types (rw_semaphore/rb_root_cached/
  rb_node/list_head). repr(C) field-order-exact; soundness by construction
  (C layout rules over kernel-verified member sizes).
- DEBUG_VM_RB unset: cached fields absent; verify function absent exact.
- vma pgoff accessor chain complete: vma_pages/end/last + anon hi/lo split.

## Self-review catches this batch
1. Case-3 loop initially written with a scaffolding error — caught in
   review before compile, restructured to exact do-while ordering.
2. rb_erase_augmented dispatch shape corrected to struct-member reads
   matching upstream exactly.
3. Internal-linkage exactness: augment statics are static upstream —
   no_mangle removed; uppercase naming per crate lint with documented
   name mapping.

## Validation
- compile: zero errors, zero warnings
- build: PASS (first attempt)
- boot: 1231 passed / 0 failed across 225 suite rows
- closure: byte-exact both directions

## Exactness properties
- Both instantiations transcribed from the macro expansion verbatim —
  insert descent's subtree_last update is strictly-less-than exact;
  iter_first's three fast-path rejections exact; iter_next's do-while
  ascent inversion exact (continue while coming from right child).
- insert_after's unusual composition preserved exactly: manual link
  discovery then plain rb_insert_augmented over the NON-cached root
  (deliberately not the cached variant — upstream asymmetry documented).
- Augment callback ordering exact: propagate/copy/rotate in struct order;
  rotate does copy-then-recompute-old with exit=false.
- All unsigned comparisons are c_ulong width exact (pgoff_t).

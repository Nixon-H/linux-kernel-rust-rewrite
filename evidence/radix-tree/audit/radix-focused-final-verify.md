**Static audit of supplied excerpts only — no execution/full-file validation claimed.**

### Concrete divergences in supplied code
- **BLOCKER:** none found.
- **MAJOR:** none found.
- **MINOR:** none found.

### Checked, matching upstream
- **Tag/bit words:** `tag_set/clear/get` use word `offset/BITS_PER_LONG`, bit `offset%BITS_PER_LONG`; `any_tag_set` ORs all tag words; `all_tag_set` writes `~0` per full word and `(1<<remaining)-1` on the tail word, matching `bitmap_fill(...,RADIX_TREE_MAP_SIZE)`. Root-tag set/clear/get/clear-all and `root_gfp_mask` shifts/masks match for valid tags.
- **Iterator primitives:** `iter_add` wrapping, `iter_retry` (`next_index=index,tags=0,NULL`), `iter_init` (`index=0,next_index=start`), `iter_resume`, and `set_iter_tags` (null-node `tags=1`; word/bit extraction; next-word OR only if `tag_bit!=0`; `next_index` clipped by `BITS_PER_LONG` only when `tag_long<TAG_LONGS-1`) match. `chunk_size` is bit-identical via wrapping subtraction; valid chunk sizes and `next_slot`'s signed count behave as upstream.
- **`radix_tree_next_slot`:** tagged shift-by-1, zero-exit, immediate-bit, and non-contig `ffs` jump match; contig tagged fall-through returns `NULL`. Untagged `--count>0` scan, slot/index advance before null check, and contig `next_index=0` on hole match.
- **`radix_tree_next_chunk`:** tagged-root early exit, `next_index==0 && index!=0` exit, restart/load-root/maxindex checks, single-slot case, hole handling (tagged `find_next_bit(offset+1)`; untagged pre-increment scan to `MAP_SIZE`), `index&=~node_maxindex; index+=offset<<shift`, zero-overflow exit before `MAP_SIZE` restart, null-child restart, retry break, do-while shift/internal condition, and final `index/next_index/node` update plus tagged `set_iter_tags` match.
- **`idr_get_free` grow/climb:** `load_root`, untagged `start=max(start,maxindex+1)` with wrapping, `ENOSPC` checks, `extend` handling, `start==0&&shift==0` shift bump, alloc/`all_tag_set`/publish/count-increment, descend, free-bit miss via `find_next_bit`+`next_index`, and climb (`offset=parent_node.offset+1`, `shift=parent.shift`, null-parent goto-grow with Rust explicitly preserving `offset=off`) match. Final `index/next_index/node` and `set_iter_tags(...,IDR_FREE)` match.
- **`radix_tree_tag_get` excerpt:** root-tag, maxindex, descend, per-level tag check, and retry-break returning `1` match.

### Not verifiable from supplied excerpts (uncertainty, not counted as divergences)
- **Gang lookup Rust loop:** not supplied; only upstream shown. The `iter_retry` primitive matches, but loop-level retry handling in `gang_lookup/gang_lookup_tag/gang_lookup_tag_slot` cannot be verified.
- **`rt_find_next_bit` tail:** truncated after `a=a.add(1)`; subsequent loop/return unverified. Visible prefix matches upstream.
- **Helpers/constants not supplied:** `next_index`, `node_maxindex`, `load_root`, `extend`, `descend`, and concrete `BITS_PER_LONG/MAP_SIZE/TAG_LONGS` values assumed upstream; no independent claim made.
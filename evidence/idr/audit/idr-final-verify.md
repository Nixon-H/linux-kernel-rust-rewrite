Static review only. No execution or validation performed.
Upstream snippet is ground truth for this tree.

## Concrete finding

### 1. `idr_replace` export/license mismatch

Upstream in this tree:

```c
void *idr_replace(struct idr *idr, void *ptr, unsigned long id)
{
    ...
    __radix_tree_replace(&idr->idr_rt, node, slot, ptr);
    return entry;
}
EXPORT_SYMBOL(idr_replace);
```

Rust:

```rust
kernel::export_c_symbol_gpl!(idr_replace);
```

Counterexample: a valid non-GPL module calling `idr_replace()`.
With the C kernel the symbol is in the non-GPL `__ksymtab` and
the module links/loads.  With the Rust kernel the symbol is
GPL-only; modpost rejects it for a non-GPL module
(`GPL-only symbol 'idr_replace' used by ...`).

This is still present, despite the prior-audit list claiming
“`idr_replace` GPL export” was corrected.  Against this tree's
snippet, GPL is the incorrect correction.

Fix: `kernel::export_c_symbol!(idr_replace);`

All other exports match the snippet:
`idr_alloc_u32`, `idr_alloc`, `idr_remove`, `idr_find` GPL;
`idr_alloc_cyclic`, `idr_for_each`, `idr_get_next_ul`,
`idr_get_next`, `ida_alloc_range`, `ida_find_first_range`,
`ida_free`, `ida_destroy` non-GPL.

## Verified, no concrete valid-input divergence found

Checked function-by-function against the snippet, including
the previously corrected items, which are in fact present:

* `idr_alloc_u32`: `ROOT_IS_IDR` test/marker, `max<base`,
  `id<base?0:id-base`, `idr_get_free` error propagation,
  `*nextid = iter.index+base` before
  `radix_tree_iter_replace`/`tag_clear(IDR_FREE)`.
* `idr_alloc`/`idr_alloc_cyclic`: `end>0?end-1:INT_MAX`,
  signed `(int)id<start`, unsigned `id>start` retry on
  `-ENOSPC`, `idr_next=id+1` wrapping.
* `idr_remove`/`idr_find`/`idr_replace`: `id-idr_base`
  wrapping subtraction, `__radix_tree_lookup` + `IDR_FREE`
  tag test with short-circuit, `ERR_PTR(-ENOENT)`.
* `idr_for_each`: signed `int base` via `as c_int as c_ulong`,
  `id>INT_MAX` break, RCU dereference of slot.
* `idr_get_next_ul`/`idr_get_next`: `(id<base)?0:id-base`,
  `xa_is_internal`, `slot!=&xa_head && !xa_is_retry`,
  exact `XA_RETRY_ENTRY=(256<<2)|2`, retry via
  `next_index=index,tags=0`, `*nextid` only on success,
  signed-to-`unsigned long` conversion of `*nextid` in
  `idr_get_next`.
* IDA `ida_alloc_range`: `xas_find_marked` scan, `bit=0`
  when `xa_index>min/BITS`, value-entry
  `find_next_zero_bit`/`tmp|=1<<bit`/`xas_store` path,
  value-to-bitmap upgrade with `bitmap[0]=tmp` before
  `xas_store`, clearing on `xas_error`, fall-through to
  bitmap `find_next_zero_bit` with `BITS_PER_LONG` word
  indexing, `goto next` on full bitmap, `goto alloc`
  unlock-then-`kzalloc(gfp)`-then-`xas_set` path,
  `goto out` unlock-then-`xas_nomem` path, `bitmap!=alloc`
  free, `nospc` free of `alloc`.  Lock is dropped before
  sleeping allocations in `alloc`/`out`, held across `next`.
* `ida_find_first_range`: `xa_find(...,XA_PRESENT)`,
  offset reset, value vs bitmap `find_next_bit`, unlock
  before final `-ENOENT` checks.
* `ida_free`: value clear/delete, bitmap
  `test_bit`/`clear_bit`/`xas_set_mark`/empty-free-store-NULL,
  unlock before `WARN`.
* `ida_destroy`: `xas_find` + `xas_next_entry` expansion.
  Transcription matches the standard inline:
  `xas_not_node` (`null || node&3`), `shift!=0`,
  `xa_offset != xa_index&XA_CHUNK_MASK`, `xa_index>=max`,
  `xa_offset==XA_CHUNK_MASK`, internal-entry fallback to
  `xas_find`, `slots[xa_offset+1]` RCU dereference,
  offset/index increment.  `XA_CHUNK_SHIFT` is
  `CONFIG_BASE_SMALL?4:6`.

Synthetic this-tree xarray semantics are correctly used
and are **not** findings: `XAS_RESTART=(struct xa_node*)3`
in `xas_set`/`XA_STATE` init, `xas_error=xa_err(xa_node)`
with internal/`-MAX_ERRNO` bound and arithmetic shift,
`XA_PRESENT=8` passed to `xa_find`.

No other concrete valid-input semantic, memory-safety,
locking/RCU, integer-width/sign, or iterator/`xas`
transcription divergence was provable from the provided
C and Rust.

## Minor / uncertainty notes (not counted as valid-input findings)

* `idr_for_each` with a NULL callback: C dereferences NULL;
  Rust returns 0.  NULL callback is invalid input per the
  C contract.
* Bindings not provided (`rt_warn_on_once`,
  `rt_warn_ida_free`, `xas_*`/`xa_*` externs,
  `___GFP_LAST_BIT` value,
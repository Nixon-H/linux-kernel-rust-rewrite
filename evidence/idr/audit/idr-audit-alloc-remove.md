# Adversarial 1:1 Audit — `lib/idr.c` allocation / cyclic / removal

**Scope:** `idr_alloc_u32`, `idr_alloc`, `idr_alloc_cyclic`, `idr_remove` only.  
**Method:** Static review only. No build, run, or validation performed. Upstream C is ground truth. Headers/bindings not provided are marked unverified, not assumed.

**Verdict: FAIL 1:1.** Tree insertion in `idr_alloc_u32` is largely faithful, but the out-parameter contract is broken, corrupting every caller-visible ID returned by the allocation APIs on valid 64-bit inputs.

---

## BLOCKER-1 — `idr_alloc_u32` never writes `*nextid`; ordering contract lost

**Upstream:**
```c
*nextid = iter.index + base;
/* there is a memory barrier inside radix_tree_iter_replace() */
radix_tree_iter_replace(&idr->idr_rt, &iter, slot, ptr);
radix_tree_iter_tag_clear(&idr->idr_rt, &iter, IDR_FREE);
```
Doc: new ID assigned to `@nextid` *before* insertion, so a concurrent lookup via an object containing `@nextid` does not see an uninitialised ID. On error `@nextid` is unchanged.

**Rust:** reads `let mut id = *nextid;`, clamps it, calls `idr_get_free`, `radix_tree_iter_replace`, `radix_tree_iter_tag_clear` — and never writes through `nextid` at any point. No other call in the function receives `nextid`.

**Counterexamples (valid inputs, base=0 unless stated):**

1. `*nextid=5`, ID 5 occupied, 6 free, `max>=6`: upstream inserts at 6 and sets `*nextid=6`; Rust inserts at 6 (iter logic is correct) but `*nextid` stays 5 — an occupied ID is reported to the caller.
2. `idr_base=10`, `*nextid=5`, 10 free: upstream clamps index to 0, allocates ID 10, sets `*nextid=10`; Rust allocates ID 10 but `*nextid` stays 5.
3. Ordering: even the documented before-`replace` visibility guarantee is absent, not merely delayed.

Error path coincidentally matches (unchanged on `-ENOSPC`/`-ENOMEM`), which masks the bug in failure-only tests. Success path is always wrong unless input happened to equal the allocated ID.

### BLOCKER-1B — `idr_alloc` returns `start`, not the allocated ID
Upstream `return id;` relies on `idr_alloc_u32(&id)` updating `id`. Rust returns its unchanged local `id`.

Counterexample: ID 0 occupied, `idr_alloc(start=0,end=10)` → upstream `1`, Rust `0`. With 0,1 occupied → upstream `2`, Rust `0`. The tree contains the correct entry; the caller is told a different (occupied) ID, so subsequent lookup/free by the caller acts on the wrong ID.

### BLOCKER-1C — `idr_alloc_cyclic` returns wrong ID and sets wrong `idr_next`
Upstream: `idr->idr_next = id + 1; return id;` with `id` updated by `idr_alloc_u32`, including on the wrap-retry path.

Counterexamples:
- `idr_next=0`, 0 occupied, 1 free, `start=0`: upstream returns `1`, `idr_next=2`; Rust allocates 1 but returns `0`, `idr_next=1`. Next call re-scans from 1, allocates 2, returns `1` — returned IDs lag/duplicate.
- Wrap: `idr_next=2`, range 0–2, 2 and 0 occupied, 1 free: upstream first try `-ENOSPC`, retries from 0, allocates 1, returns `1`, `idr_next=2`; Rust allocates 1 but returns `0`, `idr_next=1`.
- Edge: `idr_next=INT_MAX-1` occupied, `INT_MAX` free, `end<=0`: upstream returns `INT_MAX`, `idr_next=INT_MAX+1`; Rust returns `INT_MAX-1`, `idr_next=INT_MAX`.

When the input ID is itself free, return/`idr_next` coincidentally match — explaining false-negative simple tests.

---

## MAJOR-1 (conditional, 32-bit) — `is_err_idr` hardcodes `i64`, not width-relative `IS_ERR`

```rust
(p as i64) < 0 && (p as i64) >= -4095
```
Upstream `IS_ERR` is `(unsigned long)ptr >= (unsigned long)-MAX_ERRNO`, width-relative.

On 64-bit this is equivalent — **not a finding on 64-bit**. On 32-bit, a pointer cast to `i64` zero-extends: `ERR_PTR(-ENOMEM)` = `0xFFFFFFF4` becomes positive `4294967284`, `is_err_idr` is false, and `idr_alloc_u32` passes the error pointer as `slot` to `radix_tree_iter_replace` instead of returning `-ENOMEM`. Severity is MAJOR if a 32-bit Rust config is claimed, latent/MINOR if the port is 64-bit-only. Fix by using `isize`/`c_ulong` semantics matching upstream.

## MINOR-1 — `idr_alloc_cyclic` retry condition: signed vs unsigned, negative `start` only

Upstream: `(err == -ENOSPC) && (id > start)` — `id` is `u32`, so `start` is converted to `u32`.  
Rust: `(id as c_int) > start` — signed comparison.

**False positive for valid `start >= 0`:** after the clamp `if ((int)id < start) id = start;` (which Rust matches exactly), either `id == start` (both comparisons false) or `(int)id >= start >= 0`, hence `id <= INT_MAX` and signed/unsigned comparisons coincide. On `-ENOSPC`, `*nextid` is unchanged in both, so the compared `id` is the post-clamp value in both. No divergence for documented-range inputs.

**Concrete divergence for `start < 0`** (upstream cyclic does not reject negative start, unlike `idr_alloc`): `start=-1`, `idr_next=0`, range full → first allocation `-ENOSPC`. Upstream: `0 > (u32)-1` false, no retry. Rust: `0 > -1` true, spurious retry with `id = 0xFFFFFFFF` and a second `idr_alloc_u32`/`idr_get_free` call. Final return is usually still `-ENOSPC` (second index > `max`), so impact is an extra call with possible allocation side-effects, not a wrong successful ID. MINOR/latent.

---

## Correct areas — explicitly not findings

- **`idr_remove` is faithful:** `id.wrapping_sub(idr_base as c_ulong)` matches C unsigned wrap when `id < base` (huge index → `NULL` from `radix_tree_delete_item`), zero-extension of `unsigned int idr_base` to `unsigned long`, `NULL` item argument, GPL export. No locking taken — matches caller-locking contract.
- **`idr_alloc_u32` otherwise faithful:** `ROOT_IS_IDR` check/marker set before the `max < base` check; `max < base → -ENOSPC`; `id < base → index 0` clamp; `max - base` guarded against underflow; `gfp` passed unchanged to C `idr_get_free` (preload contract preserved via C implementation); `replace` then `tag_clear(IDR_FREE)` order; `-ENOSPC`/`-EINVAL` values and `ptr_err` truncation correct on 64-bit.
- **`idr_alloc`:** `start<0 → -EINVAL` before calling `idr_alloc_u32` (marker not set, matching upstream); `end>0 ? end-1 : INT_MAX` conversion to `unsigned long` correct.
- **`idr_alloc_cyclic`:** `(int)id < start` clamp matches; `max` computation matches; failure leaves `idr_next` unchanged; `wrapping_add(1)` matches C `u32` wrap; non-GPL export matches `EXPORT_SYMBOL(idr_alloc_cyclic)`. Exports for `idr_alloc_u32`/`idr_alloc`/`idr_remove` correctly GPL.
- **Widths on 64-bit Linux ABI:** `u32*`, `c_ulong max/id`, `c_int start/end/return`, `c_uint base/tag` all match upstream. Guarded subtractions/`wrapping_*` introduce no Rust debug-overflow panics on valid inputs. No locks taken in any allocation/removal path — matches upstream caller-provided locking / RCU-read contract.

## Unverified — not counted as findings

Cannot be confirmed from the provided snippet alone (headers/bindings not included): `rt_warn_on_once()` once-per-site semantics; `ROOT_IS_IDR=4` / `ROOT_TAG_SHIFT=___GFP_LAST_BIT` / `IDR_RT_MARKER` bit vs upstream headers; completeness of the Rust `radix_tree_iter_init` (3 fields) vs upstream init body/struct layout in 7.3.7; `*const` vs `*mut` iter in FFI declarations for `radix_tree_iter_replace`/`tag_clear`; `export_c_symbol*` macro `__ksymtab` semantics; `idr_get_free` internal `-ENOSPC` vs `-ENOMEM` ordering for the MINOR-1 spurious retry.
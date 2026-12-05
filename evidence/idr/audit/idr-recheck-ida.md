Static review only. No execution/validation performed.
Upstream `lib/idr.c` is ground truth. IDR `nextid` not re-raised:
not in the IDA snippet shown.

Verdict: **FAIL - not 1:1**. 64-bit alloc with `GFP_KERNEL`
can appear to work by accident, masking the sentinel bug below.
Free/destroy and `GFP_NOWAIT` alloc are broken on valid inputs.

## BLOCKER - 64-bit current

### B1. `XAS_RESTART` hardcoded to 3 - actually `XAS_ERROR`
`xas_init_state()` and `xas_set()`:
```rust
xa_node = 3 as *mut xa_node // XAS_RESTART
```
Upstream `include/linux/xarray.h`:
```c
#define XAS_RESTART ((struct xa_node *)1)
#define XAS_BOUNDS  ((struct xa_node *)2)
#define XAS_ERROR   ((struct xa_node *)3)
```
3 is the error sentinel, not restart. C `xas_find*`/`xas_load`/
`xas_store`/`xas_nomem` interpret it as error/no-entry.

Counterexamples, valid inputs:

* `ida_free`: `DEFINE_IDA`; `ida_alloc_range(0,100,GFP_KERNEL)==0`;
  `ida_free(0)` -> `xas_load()` with `xa_node==3` returns `NULL`,
  Rust warns and returns, bit 0 remains set. Next alloc returns 1,
  not 0. Upstream: restart descends to root value, clears bit,
  stores `NULL`.
* `ida_destroy`: alloc 0 and 1024; `ida_destroy()` ->
  `xas_find(ULONG_MAX)` with `xa_node==3` returns `NULL`
  immediately, loop never runs, bitmaps leaked, tree non-empty.
  Upstream frees both entries.
* `ida_alloc_range(...,GFP_NOWAIT)` on empty IDA:
  `xas_find_marked` returns `NULL` (error), empty-branch
  `xas_store(value)` is a no-op in error state,
  C `xas_nomem(GFP_NOWAIT)` resets node to restart but returns
  `false` (no `xa_alloc`), Rust `xas_error(restart)==0`,
  returns 0 without storing. Next alloc also returns 0 - duplicate IDs.
  Upstream stores root value with no node allocation, next alloc is 1.
* `ida_alloc_range(...,GFP_KERNEL)`, bit>=62 e.g. id 100 on empty IDA:
  first iteration allocates fresh bitmap `GFP_NOWAIT`, `xas_store`
  fails (error state), `xas_nomem` allocates a node and retries.
  `alloc` is still `NULL`, fresh bitmap in `bitmap` is abandoned/leaked
  (128 B per such alloc, kmemleak). Second iteration succeeds.
  Upstream first store succeeds, no leak. Same leak on value->bitmap
  upgrade path. `xas_set()` alloc-goto path re-creates the error state.

### B2. `xas_error()` omits `XAS_ERROR -> -ENOMEM`
Rust `xa_err_pure()` is a correct transcription of `xa_err()`
(`xa_is_err` bound `-4095`, arithmetic `>>2`), but upstream
`xas_error()` is not just `xa_err(xa_node)`:
```c
if (xas->xa_node == XAS_ERROR) return -ENOMEM;
return xa_err(xas->xa_node);
```
Rust returns 0 for node==3.

Counterexample: fault-inject `xa_node` allocation failure in
`xas_store` for a new leaf, e.g. alloc id 65536 with `GFP_NOWAIT`.
C sets `xa_node=XAS_ERROR`, `xas_nomem(GFP_NOWAIT)==false` leaving it,
upstream `ida_alloc_range` returns `-ENOMEM` and frees `alloc`.
Rust: `xas_error()==0`, returns 65536 as success, nothing stored.
Same on upgrade path: ids 0..61 value-full, alloc 62 with injected
failure - Rust falls through to bitmap branch, allocates bit 62 in
the unstored bitmap, returns success; upstream clears `bitmap[0]`,
goes to `out`, returns `-ENOMEM` if nomem fails.
With blocking GFP and successful `xas_nomem` this is masked by retry,
except for the B1 leak.

Locking/unlock-before-sleep, `alloc`/`nospc` free timing, and
`min/max/id` sign casts `(int)min<0`, `max=INT_MAX` clamp,
`wrapping_mul/add` vs C unsigned wrap, and return casts were
checked and match for valid inputs apart from B1/B2.

## BLOCKER - 32-bit / `CONFIG_BASE_SMALL` portability only

### B3. `XA_CHUNK_SHIFT` hardcoded 6, ignores 32-bit 5
```rust
const
## Scope

Reviewed the final Rust fragment against the upstream C for:
- `extract_user_to_sg`
- `extract_bvec_to_sg`
- `extract_kvec_to_sg`
- `extract_folioq_to_sg`
- `extract_xarray_to_sg`
- `extract_iter_to_sg` dispatcher
- Embedded KUnit tests (assertion semantics only)

No validation was executed; this is a source-level semantic review only.

## Findings

NO FINDINGS

## Evidence-backed checks (no defect found)

- **`extract_user_to_sg` control/arithmetic/error path:** `array_size` overflow saturation is preserved (`checked_mul(...).unwrap_or(usize::MAX)` matches upstream `SIZE_MAX` saturation behavior). `DIV_ROUND_UP(off + len, PAGE_SIZE)` is preserved as `div_round_up(off.wrapping_add(len), page_size)`. Failure path matches upstream ordering exactly: on `res <= 0`, unpin only entries added by this call (`while nents > orig_nents { nents--; unpin_user_page(sg_page(...nents...)) }`) and return `res`.
- **`extract_bvec_to_sg` / `extract_kvec_to_sg`:** Segment skip/offset math, `maxsize/ret` signed accumulation, `sg_max` depletion, and final `iov_iter_advance(iter, ret)` only on `ret > 0` match the C control flow. KVEC inner-loop partial-consumption adjustment (`ret -= len`) on `sg_max` exhaustion matches upstream.
- **`extract_folioq_to_sg`:** The `part = umin(maxsize - ret, fsize - offset)` computation is preserved under the loop invariant (`ret < maxsize`), slot/queue rollover matches, end-of-chain `WARN_ON_ONCE(ret < iter->count)` is evaluated before count/offset/slot writeback (same as C), and iterator state is updated in-place (no `iov_iter_advance`) as in upstream.
- **`extract_xarray_to_sg`:** `xas_for_each` manual expansion (`xas_find` then `xas_next_entry`) preserves the C macro’s traversal shape, including `xas_retry` continue behavior. `WARN_ON` break conditions (`xa_is_value`, hugetlb folio) and final `iov_iter_advance` on positive `ret` match upstream.
- **Dispatcher:** `maxsize == 0 || sg_max == 0` early return, type dispatch to the same five handlers, and default `pr_err` + `WARN_ON_ONCE` + `-EIO` match upstream.
- **KUnit tests:** Reviewed assertions encode the intended upstream-observable contracts for the exercised cases (chain/last encoding walk, `sg_set_page` field/low-bit-masked link presence, `sg_alloc_table` small/chained walk counts, copy/zero roundtrip, skip-offset placement, miter total-length consumption, `sg_nents_for_len` boundary/overflow cases). No wrong-assertion defect found in the shown tests.
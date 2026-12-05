# Adversarial 1:1 re-review — Linux 7.3.7 `lib/idr.c` IDR part

Static review only. No build, run, or test validation was performed.
Upstream C in the prompt is ground truth. `radix-tree.h`,
`xarray.h`, `idr.h`, and all `bindings::*` implementations were not
provided; statements depending on them are marked uncertain below.

Checked and found present, no finding: `idr_alloc_u32` updates
`*nextid` before `radix_tree_iter_replace`, `idr_get_next_ul`
updates `*nextid` only on break/success, `idr_get_next` updates
`*nextid` only after the `>INT_MAX` check, `idr_alloc_cyclic`
updates `idr_next` only on success. The previously fixed
missing-nextid issue is not present in the provided code.

## Summary

| # | Severity | Finding | 64-bit current | 32-bit | `CONFIG_BASE_SMALL` |
|---|----------|---------|----------------|--------|---------------------|
| 1 | BLOCKER | `idr_replace` exported non-GPL, C is GPL-only | yes | yes | yes |
| 2 | MAJOR | `idr_for_each`: signed `int base` in C vs unsigned zero-extension in Rust | **yes, 64-bit only** | no, bits match | no effect |
| 3 | MAJOR | Rust `&`/`&mut` references to `xarray` under RCU/concurrent writers | yes, soundness | yes | yes |
| 4 | MINOR | `idr_for_each`: added `NULL` callback guard | invalid input only | invalid only | invalid only |
| 5 | MINOR | Local `radix_tree_iter_init` incomplete in isolation, relies on zeroed caller | no current divergence at call sites | same | same |
| 6 | MINOR | `IDR_RT_MARKER` shift literal is signed `1`, not `1UL` | no divergence at assumed shift 27 | same | same |

No other proven valid-input divergence was found in the provided
IDR code. In particular, allocation order, error values, wrapping
arithmetic, retry logic, and short-circuit behaviour match, as
detailed under “Verified matching” below.

---

## BLOCKER

### 1. `idr_replace` export license mismatch — all configs

C:

```c
EXPORT_SYMBOL_GPL(idr_replace);
```

Rust:

```rust
kernel::export_c_symbol!(idr_replace);
```

All other exports match: `idr_alloc_u32`, `idr_alloc`,
`idr_remove`, `idr_find` GPL; `idr_alloc_cyclic`, `idr_for_each`,
`idr_get_next_ul`, `idr_get_next` non-GPL.

Counterexample: a non-GPL module referencing `idr_replace`.
C build: `modpost` rejects GPL-only symbol use.
Rust build: symbol is exported non-GPL, module links, `Module.symvers`
license marking differs. This is an ABI/build-contract break, not
merely style. Fix: `export_c_symbol_gpl!(idr_replace)`.

## MAJOR

### 2. `idr_for_each` base signedness — 64-bit-current only

C:

```c
int base = idr->idr_base;
unsigned long id = iter.index + base;
if (WARN_ON_ONCE(id > INT_MAX)) break;
```

`idr_base` is `unsigned int`. Conversion to `int` wraps for
`>=0x80000000`; conversion of that negative `int` to
`unsigned long` sign-extends on 64-bit.

Rust:

```rust
let base = (*idr).idr_base as c_ulong; // u32 zero-extended
let id = iter.index.wrapping_add(base);
```

For normal bases `<0x80000000` both match. For large bases they
diverge on 64-bit. On 32-bit, `int -> unsigned long` preserves the
32 bits and Rust `u32 -> u32` preserves the bits, so 32-bit matches.

Concrete counterexample, 64-bit:

1. `idr_init_base(&idr, 0xFFFFFFFF)`
2. `idr_alloc_u32(ptrA, nextid=0xFFFFFFFF)` → index 0, `nextid=0xFFFFFFFF`
3. `idr_alloc_u32(ptrB, nextid=0xFFFFFFFF)` → index 1, `nextid=0` (u32 wrap)
4. `idr_remove(0xFFFFFFFF)` → removes index 0; only index 1 remains
5. `idr_for_each(fn)`

C: `base=-1`, `id = 0xFFFFFFFFFFFFFFFFUL + 1 = 0`, `id <= INT_MAX`,
calls `fn(0, ptrB, data)`.

Rust: `base=0xFFFFFFFFUL`, `id=0x100000000UL > INT_MAX`, warns,
breaks, `fn` never called, returns 0.

Callback side-effects/count differ on valid API input
(`idr_init_base` takes `unsigned int`). Rust behaviour is arguably
safer, but it is not 1:1. Fix for strict equivalence: replicate C
conversion exactly, e.g. `let base = (*idr).idr_base as c_int as c_ulong;`
with the same wrapping addition, or explicitly document intentional
deviation. `CONFIG_BASE_SMALL` does not change `idr_base` type and
does not affect this finding.

### 3. References to `xarray` under RCU — Rust soundness, all configs

Rust creates references from raw pointers, e.g.:

- `idr_find`: `&(*idr).idr_rt`
- `idr_for_each`: `&(*idr).idr_rt` passed to `radix_tree_next_chunk`
- `idr_get_next_ul`: `&(*idr).idr_rt`
- `idr_replace`: `&(*idr).idr_rt` to lookup, `&mut (*idr).idr_rt` to replace
- `idr_alloc_u32`/`idr_remove`: `&mut (*idr).idr_rt`

C uses raw pointers throughout. Valid C usage explicitly allows
RCU readers concurrent with writers: `idr_find`/`idr_for_each`/
`idr_get_next_ul` under `rcu_read_lock`, and `idr_replace` under
RCU concurrent with alloc/remove of other IDs.

Counterexample scenario: thread A in `idr_find` under RCU creates
`&xarray`; thread B in `idr_alloc` under the IDR lock mutates
`xa_head`/nodes through `&mut xarray`. Overlapping `&` and `&mut`
to the same object is UB in the Rust abstract machine, regardless
of the C contract. The same applies to `&mut` in `idr_replace`
concurrent with a writer.

Practical miscompilation impact is uncertain: references are
short-lived and immediately converted to raw pointers for opaque
extern calls, so current codegen will likely behave as C. But
strict Rust soundness is not established, and the compiler is
entitled to assume `&xarray` is not mutated through other pointers
while the reference is live. Fix direction: pass raw pointers
derived via `addr_of_mut!`/`addr_of!` (as already done for the
head-slot comparison in `idr_get_next_ul`) instead of creating
`&`/`&mut` to the whole `xarray` on RCU paths. For alloc/remove,
exclusive locking is caller contract, so `&mut` is justified only
under that contract, which the raw-pointer signature does not prove.

## MINOR

### 4. `idr_for_each` NULL callback guard — invalid input only

Rust: `None => return 0` before any iteration.

C: no check. Empty IDR: returns 0. Non-empty with `id<=INT_MAX`:
calls through null pointer, crash. Entry with `id>INT_MAX`: warns,
breaks, returns 0 without calling.

Counterexamples: `fn=NULL`, one entry id 5 → C crashes, Rust
silently returns 0. Entry id `>INT_MAX` → C warns, Rust returns 0
without warn. Valid non-NULL callbacks are unaffected. MINOR,
invalid-input divergence, all configs.

### 5. Local `radix_tree_iter_init` incomplete in isolation

Rust helper sets only `index=0`, `next_index=start`. It does not
clear `node`/`tags` and returns `()` instead of C’s `NULL` slot.
All provided call sites first `core::mem::zeroed()` the iterator,
so `node=NULL, tags=0` in practice and no divergence was proven
at those sites.

Uncertainty: upstream `radix-tree.h` for 7.3.7 was not provided.
If upstream `radix_tree_iter_init` sets `node`/`tags` or returns a
slot in some cases, the helper diverges when reused without
zeroing. Fragile, MINOR, all configs. Make the helper set the
full upstream state explicitly rather than relying on callers.

### 6. `IDR_RT_MARKER` shift literal type — portability only

```rust
const IDR_RT_MARKER: c_ulong =
    ROOT_IS_IDR | (1 << (ROOT_TAG_SHIFT + IDR_FREE)) as c_ulong;
```

Literal `1` defaults to `i32`. At the assumed current
`___GFP_LAST_BIT=27` this is fine on 32- and 64-bit. If GFP bits
ever reach shift ≥31, Rust const evaluation overflows whereas
C `BIT()`/`1UL` would still work on `unsigned long`. No current
divergence proven; binding value and exact C macro definition
were not provided. MINOR future-portability. Prefer `1c_ulong`.

## Verified matching on difficult cases

Static comparison found these equivalent for valid inputs:

- `idr_alloc_u32`: marker warn/set before `max<base` ENOSPC check;
  `id<base ? 0 : id-base` clamp; `idr_get_free(max-base)`;
  `IS_ERR`/`PTR_ERR` range `-4095` correct on 32/64-bit;
  `*nextid` updated before replace; replace before tag-clear;
  no `*nextid` update on error.
- `idr_alloc`: `start<0` → `-EINVAL` before allocation;
  `end<=0 → INT_MAX`, else `end-1`.
- `idr_alloc_cyclic`: `(int)idr_next < start` conversion;
  retry only on `-ENOSPC && id>start`; `idr_next=id+1` with
  wrapping, matching u32 wrap; no update on error.
- `idr_remove`/`idr_find`/`idr_replace`: `id-base` wrapping
  subtraction matches C unsigned wrap for `id<base`.
- `idr_replace`: short-circuit `!slot || tag_get(...)` preserved;
  `ERR_PTR(-ENOENT)` sign-extension correct 32/64-bit.
- `idr_get_next_ul`: macro equivalence — `continue` on NULL entry,
  internal/retry/head logic (`slot!=&xa_head && !xa_is_retry`
  breaks, otherwise retry with `next_index=index, tags=0`), and
  `*nextid` unchanged on exhaustion all match. Encodings:
  internal `(v&3)==2`, retry `(256<<2)|2`, correct.
- `idr_get_next`: negative `int *nextid` conversion to
  `unsigned long` sign-extends on 64-bit in both C and Rust;
  `>INT_MAX` warns and returns NULL without updating `*nextid`.
- `idr_for_each` (except finding 2): warn check before slot
  dereference and callback; callback return value propagated
  immediately; `next_chunk` per iteration matches
  `radix_tree_for_each_slot` macro.
- No extra locking, RCU lock acquisition, allocation, or free
  added in the Rust layer; allocation/free timing is delegated
  to the same FFI calls in the same order. No debug-overflow
  panics found: subtractions are guarded or `wrapping_*`, casts
  are Rust-defined modulo conversions matching gcc C behaviour.

## Portability summary

- **64-bit current:** findings 1, 2, 3 proven/argued above;
  finding 2 is the only 64-bit-only semantic divergence found.
- **32-bit:** finding 2 does not manifest (bit-preserving);
  findings 1, 3, 4 do. No other 32-bit divergence proven in the
  snippet: error-pointer range, retry encoding, marker shift 27,
  wrapping arithmetic, and `int->unsigned long` conversions all
  match assuming per-arch bindings.
- **`CONFIG_BASE_SMALL`:** no proven IDR divergence in the
  snippet. Chunk size is delegated to FFI `radix_tree_next_chunk`/
  `idr_get_free`; retry constant 256 is config-independent;
  `tags=0` assignment is size-agnostic. Uncertainty: bindings
  must be regenerated for `MAP_SHIFT=4`; a hardcoded 64-entry
  `xa_node`/`radix_tree_iter` layout in bindings would break,
  but that is not visible in the provided code.

## Uncertainties — not proven findings

- `bindings::rt_warn_on_once()`: if it is one shared helper with a
  single static, per-callsite `WARN_ON_ONCE` semantics are lost
  (first site suppresses later sites). Binding implementation not
  provided; cannot prove or refute from the snippet.
- `bindings::xa_rcu_dereference_raw`, errno constants, `gfp_t`,
  and struct layouts for `idr`/`xarray`/`radix_tree_iter`:
  assumed correct bindgen output per arch/config; not shown.
- Upstream `radix_tree_iter_init`/`radix_tree_iter_retry`
  definitions for 7.3.7: not provided; Rust versions match the
  recalled upstream forms, with the fragility noted in finding 5.
- Provided Rust snippet ends at `idr_replace`; no IDA functions
  are present to review. Per the stated IDR focus this is treated
  as out of scope. If the snippet is the complete file, missing
  `ida_alloc_range`/`ida_free`/`ida_destroy`/`ida_find_first_range`
  and exports would be a separate BLOCKER for full-file 1:1.
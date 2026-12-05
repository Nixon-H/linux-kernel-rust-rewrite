# Audit Verdict: NOT CLEAN

Static audit only; no compilation or execution performed.
One confirmed BLOCKER prevents a CLEAN verdict.  Other functions
were checked line-by-line for widths, signedness, indexing,
loop emulation, tail masking, aliasing order, and exports.

## BLOCKER

### B1. `__bitmap_subset` has no implementation

Upstream:

```c
bool __bitmap_subset(const unsigned long *bitmap1,
                     const unsigned long *bitmap2, unsigned int bits)
{
    unsigned int k, lim = bits/BITS_PER_LONG;
    for (k = 0; k < lim; ++k)
        if (bitmap1[k] & ~bitmap2[k])
            return false;
    if (bits % BITS_PER_LONG)
        if ((bitmap1[k] & ~bitmap2[k]) & BITMAP_LAST_WORD_MASK(bits))
            return false;
    return true;
}
EXPORT_SYMBOL(__bitmap_subset);
```

Rust region contains only:

```rust
kernel::export_c_symbol!(__bitmap_subset);
```

No `#[export] pub unsafe extern "C" fn __bitmap_subset(...) -> bool`
exists anywhere in the provided Rust.  Every other exported
function follows the define-then-`export_c_symbol!` pattern;
this one does not.  The export macro therefore references an
undefined identifier/symbol: the crate cannot build/link as
provided, and no caller can use the function.

Concrete valid-input examples that C handles and Rust cannot:

* `bits=64, bitmap1[0]=1, bitmap2[0]=0` → C `false`.
* `bits=65`, word 0 equal, `bitmap1[1]=1` (bit 64), `bitmap2[1]=0`
  → C `false` via the tail-word mask.
* `bits=0` → C `true` without dereferencing either pointer.

## MAJOR — evidence gaps / unverified gating

### M1. `bitmap_onto` / `bitmap_fold` cannot be fully verified from the provided text

The upstream text ends inside the `bitmap_onto` documentation
comment, before its implementation, and does not include
`bitmap_fold` at all.  The Rust text ends mid-loop inside
`bitmap_fold`, with no closing braces or export shown.

If the Rust truncation is literal, that is an additional compile
BLOCKER.  If it is a prompt truncation artifact, equivalence is
simply unproven — I do not claim it.

What can be checked: the Rust `bitmap_onto` logic matches the
documented example in the provided comment
(relmap bits 30–39, orig bits 1,3,5,7,9,11 → dst 31,33,35,37,39),
and the visible `bitmap_fold` fragment (`set_bit(oldbit % sz)`)
matches the documented fold semantics.  Line-by-line equivalence
to the upstream implementations is **not established** from the
provided region.

### M2. `CONFIG_NUMA` gating — uncertain, not confirmed

Upstream: `#ifdef CONFIG_NUMA` around `bitmap_onto`/`bitmap_fold`.
Rust: `#[cfg(CONFIG_NUMA = "y")] mod numa_impl`.

This is correct **iff** the kernel Rust build passes
`--cfg CONFIG_NUMA="y"` for `CONFIG_NUMA=y` (the usual
tristate convention).  If it instead passes a bare
`--cfg CONFIG_NUMA`, the Rust functions would be omitted even
with NUMA enabled and callers would fail to link.  The snippet
contains no build-system evidence either way; marked uncertain,
not counted as a confirmed divergence.

## MINOR — edge/invalid-input divergences only

### m1. Plain `+` overflow panics vs C unsigned wrap in `bitmap_find_next_zero_area_off`

Rust uses `wrapping_add`/`wrapping_sub` for the align steps but
plain `start + align_offset`, `start + nr`, `_find_last_bit(...) + off`,
and `i + 1`.  C `unsigned long` arithmetic wraps modulo 2⁶⁴.
Example (invalid per contract): `align_offset = ULONG_MAX`,
`start = 1` — C wraps, Rust panics with overflow checks on.
Under documented contracts (`align_offset ≤ align_mask`,
`nr ≤ size`, allocatable `size`) no valid input reaches overflow.

### m2. `bits_to_longs` vs C `BITS_TO_LONGS` overflow

Rust `bits.div_ceil(64)` is mathematically correct; C
`((bits) + 63) / 64` wraps in `unsigned int` for
`bits > UINT_MAX-63`.  Example: `bits = 4294967295` — C macro
yields 0 longs (zeroes nothing), Rust yields 67108864 longs.
Only reachable with a ~512 MiB bitmap; strict-exactness
divergence, arguably a C bug being fixed.

### m3. `bitmap_fold` modulo-by-zero

Rust `oldbit % sz` panics if `sz == 0` and `orig` has a set bit;
C unsigned `% 0` is UB/trap.  Both crash; `sz == 0` with a
non-empty `orig` is outside the valid contract (`sz` is a
weight/period, must be > 0).  With empty `orig` neither evaluates
the modulo.

### m4. `__bitmap_set`/`__bitmap_clear` signed overflow on invalid `len`

`len - bits_to_set` in `c_int` panics on overflow for e.g.
`len = INT_MIN`; C signed overflow is UB.  For valid `len ≥ 0`
the subtraction is ≥ −64 and cannot overflow.  (The `size`
computation `(start as i64 + len as i64) as c_uint` was verified
equivalent to C's `start + len` modulo 2³² for all inputs.)

## Verified clean (no divergence found)

* **Primitives:** `BITS_PER_LONG = usize::BITS` (64/32);
  `bitmap_last_word_mask` (shift `(64 − bits%64) % 64`, all-ones
  when `bits%64==0`); `bitmap_first_word_mask`;
  `test_bit_pure`/`set_bit_pure` LSB-first within word
  (`bit_word`, `bit % BITS_PER_LONG`) matching C `test_bit`/`set_bit`
  and the external `find_*_bit` functions on the same
  `unsigned long` array — endian-neutral as in C;
  `hweight_long` via `count_ones`; `bitmap_zero_pure` byte count
  `BITS_TO_LONGS(bits) * sizeof(c_ulong)` (except m2).
* **Weight family** (`__bitmap_weight`, `_and`, `_andnot`,
  `__bitmap_weighted_or`, `__bitmap_weighted_xor`): full-word loop
  `bits/BITS_PER_LONG`, tail masked only for the count;
  `weighted_or/xor` store the **unmasked** word to `dst` exactly
  as C, count the masked value; `bits=0` dereferences nothing.
  Signatures `c_uint`/`*const c_ulong`/`*mut c_ulong` match C.
* **`__bitmap_set`/`__bitmap_clear`:** first-word mask, loop
  `while len - bits_to_set >= 0`, tail `mask & LAST_WORD_MASK(start+len)`.
  E.g. 64-bit `start=60, len=5` sets bits 60–64 and nothing else.
* **`bitmap_find_next_zero_area_off` core loop:** `_find_next_zero_bit`
  entry, `__ALIGN_MASK(start+align_offset, align_mask) − align_offset`,
  `end > size` break, `round_down`, `_find_last_bit(map + start/64, end−off) + off`,
  return on `i ≥ end || i < start`, else continue from `i+1` —
  equivalent to `for_each_clear_bit_from` increment
  `find_next_zero_bit(..., i+1)`.  (Except m1.)
* **`bitmap_pos_to_ord`:** short-circuit `pos ≥ nbits`, else
  `__bitmap_weight(buf, pos)`; correctly avoids OOB `test_bit`.
* **`bitmap_remap`:** `dst == src` early return, zero-then-weight
  order (aliasing behaviour preserved), `for_each_set_bit`
  emulation via `_find_next_bit` + `oldbit+1`, identity map when
  `n < 0 || w == 0`, else `find_nth_bit(new, nbits, n % w)`.
  E.g. old=4–7, new=12–15, src={1,5,7} → dst={1,13,15}. ✓
* **`bitmap_bitremap`:** mixed casts match C parameter conversions
  exactly — `bits as c_uint` for weight/`pos_to_ord`,
  `bits as c_ulong` (sign-extending) for `__find_nth_bit`;
  negative `oldbit` with positive `bits` returns `oldbit`. ✓
* **Exports/signatures** for all present functions match C names
  and ABI types; `bitmap_pos_to_ord` correctly private/static.

## Summary

| Severity | Count |
|---|---|
| BLOCKER | 1 — `__bitmap_subset` missing entirely |
| MAJOR | 2 — onto/fold evidence truncated; NUMA cfg unverified |
| MINOR | 4 — overflow/panic edges on invalid or absurd inputs |

**Verdict: NOT CLEAN.**
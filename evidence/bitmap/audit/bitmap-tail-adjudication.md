## Adjudication re-review — visible tail

Scope: `bitmap_pos_to_ord` through the truncated `bitmap_free`.
No validation is claimed for code not supplied — see §5.

### Finding A — `gfp_zero` shift overflow: NOT GENUINE

Upstream evidence supplied:

```c
___GFP_DMA_BIT=0, ___GFP_HIGHMEM_BIT=1, ___GFP_DMA32_BIT=2,
___GFP_MOVABLE_BIT=3, ___GFP_RECLAIMABLE_BIT=4, ___GFP_HIGH_BIT=5,
___GFP_IO_BIT=6, ___GFP_FS_BIT=7, ___GFP_ZERO_BIT=8;
#define ___GFP_ZERO BIT(___GFP_ZERO_BIT)
```

Binding evidence supplied: `___GFP_ZERO_BIT = 8`.

Rust:

```rust
(1u32 << (bindings::___GFP_ZERO_BIT as u32)) as bindings::gfp_t
// = 1u32 << 8 = 256 decimal
```

256 is the *value* `BIT(8)`, not a shift by 256. Shift amount
8 < 32, no overflow/panic. Result matches `__GFP_ZERO` after
conversion to `gfp_t`. Uses in `bitmap_zalloc` /
`bitmap_zalloc_node` (`flags | gfp_zero()`) match upstream
`flags | __GFP_ZERO`.

Adversarial counterexample attempted: `bitmap_zalloc(nbits,0)`
must set `__GFP_ZERO` so `kmalloc_array_node` zeroes. It does.
No valid-input divergence.

### Finding B — `bitmap_remap` weight before zeroing: NOT GENUINE

Upstream supplied:

```c
if (dst == src) return;
bitmap_zero(dst, nbits);
w = bitmap_weight(new, nbits);
for_each_set_bit(oldbit, src, nbits) { ... }
```

Rust:

```rust
if dst == src as *mut c_ulong { return; }
bitmap_zero_pure(dst, nbits);
let w = __bitmap_weight(new, nbits) as c_ulong;
loop { oldbit = _find_next_bit(src, nbits, oldbit); ... }
```

Order is identical: early-return, zero, weight, iterate.

Adversarial aliasing checks, where order matters:

- `dst == src`: both return before zeroing — preserved.
- `dst == new` or `dst == old` (outside normal contract):
  both zero `dst` before reading weight/ordinal, so both
  destroy the source and compute `w==0`/`n<0` behaviour
  the same way. Rust does not “fix” this differently.
- `dst` distinct (valid contract): zeroing cannot affect
  `new`/`old`/`src` reads in either version.

Loop equivalence: `_find_next_bit` from 0, then `oldbit+=1`
after each set bit, break at `>= nbits`, is
`for_each_set_bit`. In the else branch `n>=0 && w>0`, so
`(n as c_ulong) % w` cannot divide by zero and matches
C `n % w`. `__find_nth_bit(new,nbits,n%w)` must succeed
because `n%w < w == weight(new)`.

No valid-input divergence.

### Other visible functions

**`bitmap_pos_to_ord`** — `pos>=nbits || !test_bit` short-circuit
before `__bitmap_weight(buf,pos)`, exactly upstream.
Cast to `c_int` matches upstream `int` return; overflow
only for `weight > INT_MAX`, outside the `int`-ordinal contract.

**`bitmap_bitremap`** — weight then ordinal, both read-only;
`n<0 || w==0` returns original `oldbit`, else
`find_nth_bit(new,bits,n%w)`. Negative `oldbit`/`bits`
convert to unsigned exactly as in C (`-1 -> UINT_MAX`,
`>= bits` → `-1` → return `oldbit`); those are invalid
inputs in any case. For valid `0<=oldbit<bits`, `bits>0`,
no counterexample found.

**NUMA `bitmap_onto` / `bitmap_fold`** — bodies match upstream:

- `onto`: `dst==orig` return, zero, iterate set bits of
  `relmap` in order, test `orig[m]` with `m` incremented
  unconditionally per set bit, set `dst[n]`.
  Example: `relmap={2,5}, orig={1}` → `dst={5}` in both.
- `fold`: `dst==orig` return, zero, set `oldbit % sz`.
  Example: `orig={0,3,6}, sz=3` → `dst={0}` in both.
  `sz==0` is upstream UB / Rust panic — invalid-only, minor.
- `#[cfg(CONFIG_NUMA = "y")]` matches `#ifdef CONFIG_NUMA`
  for a bool option.
- Non-export: `#[export]` symbols are emitted, but there is
  deliberately no `kernel::export_c_symbol!(bitmap_onto/fold)`
  unlike `bitmap_remap`/`bitmap_bitremap`. That matches the
  stated upstream non-export (no `EXPORT_SYMBOL`/ksymtab)
  status to be validated. No upstream `EXPORT_SYMBOL` line
  for these was included in the supplied evidence, so this
  rests on that stated status plus the Rust absence — no
  concrete evidence of an extra/missing export in the material.

**Alloc family** — call-site width/order/error handling match
`kmalloc_array_node(BITS_TO_LONGS(nbits), sizeof(unsigned long), flags, node)`:

- Width: `bits_to_longs(nbits) as usize`,
  `size_of::<c_ulong>()`. E.g. `nbits=65` → count 2, size 8.
- Order: `(count, size, flags, node)`; `bitmap_alloc` passes
  `-1` (`NUMA_NO_NODE`), `bitmap_alloc_node` passes through.
- Error: pointer returned as-is; overflow/OOM `NULL` from
  `kmalloc_array_node` propagates, no unwrap/panic in tail.
- `zalloc`/`zalloc_node`: `flags | gfp_zero()` before call.
- `bitmap_free`: `kfree(bitmap as *const c_void)`, `NULL`-safe
  via `kfree`, matching upstream.

Uncertainty marked: the binding name
`kfifo_kmalloc_array_node` and its exact semantics are not
evidenced in the supplied material. The call site itself
matches the `kmalloc_array_node` contract in width/order/
error handling, and no concrete counterexample in the
evidence shows different semantics; I do not elevate an
unverified binding-name suspicion to a genuine BLOCKER/MAJOR.

### §5 — Not validated (evidence limit, not a found divergence)

The supplied region ends mid-`bitmap_free`. The
`devm_bitmap_*` and `bitmap_to/from_arr32/arr64` Rust bodies
are not present in the material provided to this review, so
no validation of their cfg/tails is claimed here. Minor
invalid-only notes above (`sz==0`, negative `bits`,
`>INT_MAX` ordinal casts) do not block per instructions.

No other genuine BLOCKER/MAJOR valid-input counterexample
was found in the visible tail.

FINAL VERDICT: CLEAN
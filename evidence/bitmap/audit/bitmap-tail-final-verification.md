VERDICT: BLOCKER

Static review only; no build/run performed. Packet truncation not reported per instruction.

### BLOCKER: `gfp_zero()` shift overflow / wrong flag

Upstream:
```c
bitmap_zalloc:      bitmap_alloc(nbits, flags|__GFP_ZERO)
bitmap_zalloc_node: bitmap_alloc_node(nbits, flags|__GFP_ZERO, node)
devm_bitmap_zalloc: devm_bitmap_alloc(dev,nbits,flags|__GFP_ZERO)
```
In `include/linux/gfp_types.h`, `__GFP_ZERO` is the mask
`___GFP_ZERO_BIT = 0x100u`.  The bit-number macro is the
two-underscore `__GFP_ZERO_BIT = 8`.

Rust:
```rust
fn gfp_zero() -> bindings::gfp_t {
    (1u32 << (bindings::___GFP_ZERO_BIT as u32)) as bindings::gfp_t
}
```
i.e. `1u32 << 256` for every valid `nbits/flags`.

* overflow-checks on: shift-overflow panic/abort in
  `bitmap_zalloc`, `bitmap_zalloc_node`, `devm_bitmap_zalloc`;
* overflow-checks off: shift masked `256%32=0`, flag `0x1`
  (`__GFP_DMA`) instead of `0x100`, `kmalloc_array_node`
  returns uninitialised memory from a `*_zalloc` API.

Fix is mask directly, e.g. `bindings::__GFP_ZERO` /
`bindings::___GFP_ZERO_BIT as gfp_t`, no shift. This alone
is BLOCKER for valid inputs.

### MAJOR (strict C observable): `bitmap_remap` weight order

Upstream computes `w=bitmap_weight(new,nbits)` before
`bitmap_zero(dst,nbits)`. Rust zeroes first, then computes
`w=__bitmap_weight(new,nbits)`.

Concrete non-UB divergence, `dst==new`, `bits=10`,
`old={0}`, `new={0,1}`, `src={0}`:
upstream `w=2`, zero, `find_nth_bit(zeroed,10,0)=10`,
`set_bit(10)` => `0x400` (within the one allocated word);
Rust `w=0` after zero, `set_bit(0)` => `0x1`.

Uncertainty: if `dst==new` is contractually excluded as
unsupported in-place aliasing, downgrade to MINOR. Under
strict transcription / C observable behaviour it is a
valid-input divergence. No other aliasing order differs:
`dst==src` early-return, `dst==old` zero-before-loop in both.

### Checked clean

* `bitmap_bitremap`: `w`, `pos_to_ord`, `n<0||w==0`,
  `find_nth_bit(new,bits,n%w)` match. Negative `oldbit`
  cast to `c_uint` gives `pos>=bits` for all valid
  `bits>=0`, returning `oldbit` as upstream.
* `bitmap_onto`/`bitmap_fold` (`CONFIG_NUMA` only):
  `dst==orig` return, zero, `_find_next_bit` loop,
  `m` ordinal/`test_bit(m,orig)`, `oldbit%sz` match.
  `sz==0` is upstream UB div-by-zero vs Rust panic: invalid input.
* Allocation: `bits_to_longs` word-width `wrapping_add`
  division matches `BITS_TO_LONGS`; element size
  `size_of::<c_ulong>()`; `alloc` node `-1`,
  `alloc_node` node passthrough; `bitmap_free=kfree`.
  Existence of tree binding `kfifo_kmalloc_array_node`
  not in packet and not verified here.
* `devm_*`: `bitmap_alloc` null check,
  `devm_add_action_or_reset(dev,devm_bitmap_free,bitmap)`,
  failure returns NULL without double-free (action resets),
  matches upstream. Except `gfp_zero` above.
* `arr32` (64-bit only): `div_ceil(32)` loop,
  low/high `i/2` packing, `BITMAP_LAST_WORD_MASK`,
  `to_arr32` mask `UINT_MAX>>((-nbits)&31)` via
  `wrapping_sub` all match for `0,1,32,33,63,64,65`.
  `div_ceil` overflow at `nbits>UINT_MAX-31` differs from
  upstream wrap+OOB UB: invalid/UB edge, not MAJOR.
* `arr64` (32-bit only): signed `n` loop, `n>32` high word,
  `bitmap[-1]` mask; `to_arr64` `BITS_TO_LONGS` end,
  `GENMASK_ULL((nbits-1)%64,0)` == `(1<<(((nbits-1)%64)+1))-1`
  for `nbits%64!=0`, match for `0,32,33,64,65`.

### Export / gating matrix

Matches upstream: `bitmap_remap`, `bitmap_bitremap`,
`bitmap_alloc/zalloc/alloc_node/zalloc_node/free`,
`from/to_arr32` EXPORT; `devm_bitmap_alloc/zalloc`
EXPORT_SYMBOL_GPL; `from/to_arr64` EXPORT.
`bitmap_onto/fold`: `#[export]` link-visible inside
`#[cfg(CONFIG_NUMA="y")]`, no `export_c_symbol!` — correct,
upstream global but not exported.
`arr32` gated `target_pointer_width="64"`,
`arr64` gated `"32"`, matching `BITS_PER_LONG==64/32`.

Remaining BLOCKER is `gfp_zero()`; strict MAJOR is
`bitmap_remap` weight-after-zero.
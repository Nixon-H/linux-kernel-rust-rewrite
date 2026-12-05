**Verdict: No BLOCKER/MAJOR valid-input logic divergence in the evidenced code. CONFIG_NUMA gating for `bitmap_onto/fold` is UNVERIFIED from the text provided — potential MAJOR symbol-presence divergence if the enclosing module is not cfg-gated. No compile/run validation performed; binding signatures assumed as named.**

### Evidence

**`bitmap_onto`/`bitmap_fold` — body and export**
- Upstream: under `CONFIG_NUMA`, no `EXPORT_SYMBOL`; `dst==orig` early return, `bitmap_zero`, then `for_each_set_bit` loop (`m` ordinal for onto, `oldbit%sz` for fold).
- Rust: identical early-return, `bitmap_zero_pure`, `_find_next_bit` loop with `n>=bits` break, `m+=1`/`n+=1` only on set bits, `set_bit_pure(oldbit%sz)`.
- Rust has `#[export]` only, **no `kernel::export_c_symbol!`** after either function — unlike alloc/devm/arr below. Correctly emits no ksymtab `EXPORT_SYMBOL` metadata.
- **Uncertainty:** no `#[cfg(CONFIG_NUMA...)]` is visible on the functions, and the opening of the enclosing indented module (`use super::*; … }`) is not in the provided text. If that module is `#[cfg(CONFIG_NUMA="y")]`, this is correct; if not, symbols exist under `CONFIG_NUMA=n` where upstream has none — MAJOR strict-1:1 divergence. Cannot confirm from evidence shown.

**Allocation / NUMA-node / free / devm**
- `bitmap_alloc`: `kmalloc_array_node(bits_to_longs(nbits), size_of::<c_ulong>(), flags, -1)` — element width is `sizeof(unsigned long)`, `-1`=`NUMA_NO_NODE` equivalent of `kmalloc_array(BITS_TO_LONGS(nbits), sizeof(unsigned long), flags)`. `export_c_symbol!` matches upstream `EXPORT_SYMBOL`.
- `bitmap_alloc_node`: same with caller `node`. `bitmap_zalloc{,_node}`: `flags|gfp_zero()` where `gfp_zero()=1<<___GFP_ZERO_BIT`, delegating to alloc variants. All with `export_c_symbol!`.
- `bitmap_free`: `kfree(bitmap as *const c_void)`, exported.
- `devm_bitmap_free`: forwards to `bitmap_free`. `devm_bitmap_alloc`: alloc, NULL check, `devm_add_action_or_reset(dev, Some(devm_bitmap_free), bitmap)`, NULL on `ret!=0`. `devm_bitmap_zalloc`: `flags|gfp_zero()`. Both `export_c_symbol_gpl!`, matching `EXPORT_SYMBOL_GPL`.

**`arr32` — `#[cfg(target_pointer_width="64")]` = `BITS_PER_LONG==64`**
- `from_arr32`: `halfwords=div_ceil(nbits,32)`; loop writes `bitmap[i/2]=buf[i]`, `i+=1`, conditionally `|=buf[i]<<32`, `i+=1` — exact upstream `i/2`, `++i` pairing. Tail only if `nbits%BITS_PER_LONG!=0`: `bitmap[(halfwords-1)/2] &= bitmap_last_word_mask(nbits)`. `nbits=0`: loop skipped, tail skipped, no underflow.
- `to_arr32`: low `&u32::MAX`, high `>>32`, same pairing. Tail: `buf[halfwords-1] &= u32::MAX>>((0-nbits)&31)` via `wrapping_sub` — exact upstream `UINT_MAX>>((-nbits)&31)`.
- Both `export_c_symbol!` under the 64-bit cfg.

**`arr64` — `#[cfg(target_pointer_width="32")]` = `BITS_PER_LONG==32`**
- `from_arr64`: `n=nbits as c_int; while n>0 { val=*buf++; *bitmap++=val; if(n>32) *bitmap++=val>>32; n-=64; }`, tail `bitmap[-1]&=last_word_mask` only if `nbits%32!=0`. `nbits=0` safe.
- `to_arr64`: `end=bitmap+bits_to_longs(nbits)`; while `bitmap<end`, low word, conditional high `<<32`, `buf++`. Tail if `nbits%64!=0`: `(1u64<<(((nbits-1)%64)+1))-1` = `GENMASK_ULL((nbits-1)%64,0)` (shift ≤63 under the guard). `nbits=0` safe.
- Both `export_c_symbol!` under the 32-bit cfg.

Theoretical overflow edges (e.g. `bits_to_longs` on 64-bit for `nbits>UINT_MAX-63`, `sz==0` in fold) differ from C wrap/UB only for inputs with no valid buffer; not counted as valid-input BLOCKER/MAJOR.
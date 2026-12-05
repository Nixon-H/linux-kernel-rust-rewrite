# Adversarial audit — `lib/bitmap.c` region: `bitmap_onto/fold`, alloc/devm, `arr32/64`

**Method:** static audit only, on the text supplied. No build, run, or
validation was performed.  `c_uint=u32`, `c_ulong=usize`,
`c_int=i32` match Linux `unsigned int/unsigned long/int` widths.

**Verdict: NOT CLEAN.**  Divergences/unverifiable items below.
`CLEAN` would require no divergence.

## BLOCKER

### B1. `bitmap_onto` / `bitmap_fold` bodies are absent from the Rust packet — unverifiable, and if absent in tree, missing symbols
Upstream (under `#ifdef CONFIG_NUMA`, `#endif /*CONFIG_NUMA*/` after
`bitmap_fold`):
```c
void bitmap_onto(dst,orig,relmap,bits){
  if(dst==orig) return; bitmap_zero(dst,bits);
  m=0; for_each_set_bit(n,relmap,bits){
         if(test_bit(m,orig)) set_bit(n,dst); m++; } }
void bitmap_fold(dst,orig,sz,nbits){
  if(dst==orig) return; bitmap_zero(dst,nbits);
  for_each_set_bit(oldbit,orig,nbits) set_bit(oldbit%sz,dst); }
```
Rust packet contains only the tail fragment
`... } } } kernel::export_c_symbol!(bitmap_fold); }`.
No `dst==orig` early-return, zeroing, `m` increment order,
`test_bit(m,orig)` vs `test_bit(n,orig)`, `oldbit%sz` (`sz==0`),
parameter types, or `CONFIG_NUMA` guard can be checked.
E.g. the documented table `orig={10}, relmap weight=10 -> dst={}`
vs `orig={1,3,5,7} -> dst={41,43,48,61}` cannot be verified.
If truly missing: `CONFIG_NUMA=y` link failure for callers.
If merely omitted from packet: audit cannot pass.

### B2. `bitmap_fold` export/config mismatch (visible tail)
Upstream: no `EXPORT_SYMBOL(bitmap_fold)` (nor `bitmap_onto`) in the
region, and both are `CONFIG_NUMA`-only.
Rust visible tail: unconditional `kernel::export_c_symbol!(bitmap_fold);`
with no `#[cfg(CONFIG_NUMA)]` on that line.
Concrete: `CONFIG_NUMA=n` — C: no `bitmap_fold` symbol; Rust: exported
symbol (or, if the function is cfg-gated in the omitted part, export of a
cfg-out symbol). `CONFIG_NUMA=y` — C: built-in, unexported; Rust: added
`__ksymtab` entry, module-visible. Exact export contract violated.

## MAJOR

### M1. Hard-coded allocation element size `8` — wrong on 32-bit
```rust
// bitmap_alloc and bitmap_alloc_node (hence zalloc variants)
bindings::kfifo_kmalloc_array_node(bits_to_longs(nbits) as usize, 8, flags, -1/node)
```
C: `kmalloc_array(BITS_TO_LONGS(nbits), sizeof(unsigned long), flags)`
— `8` on 64-bit, `4` on 32-bit. These Rust functions are *not*
`target_pointer_width`-gated.
Concrete 32-bit: `nbits=33,554,432` → `BITS_TO_LONGS=1,048,576`.
C requests `1,048,576*4=4,194,304` B; Rust requests `8,388,608` B.
Near `KMALLOC_MAX_SIZE` C succeeds, Rust returns `NULL`; overflow
check in `__kmalloc_array_node` also triggers earlier. For small
sizes contents are usable (over-allocation, `kfree`-able), so this is
an allocation-contract/failure-threshold divergence, not a bit-content
divergence on typical sizes.

### M2. Allocation binding unverifiable from packet
`bindings::kfifo_kmalloc_array_node` is not defined in the supplied
primitives; its signature/semantics vs `kmalloc_array_node(n,size,flags,node)`
cannot be confirmed here. If the name, argument order, or node type
(`-1` for `NUMA_NO_NODE`) differs, this is a compile/link BLOCKER;
if it is an exact wrapper, only M1 applies. Marked uncertain — not
claimed validated.

## MINOR

### m1. `div_ceil` vs C wrap for extreme `nbits`
`bits_to_longs`, `halfwords=nbits.div_ceil(32)` in Rust vs
`DIV_ROUND_UP`/`BITS_TO_LONGS` wrapping `unsigned int` arithmetic in C.
E.g. 64-bit `nbits=0xFFFFFFFF`: C `(nbits+63)/64` wraps to `0` →
`kmalloc_array(0,8)` = `ZERO_SIZE_PTR`; Rust `div_ceil` = `67,108,864`
→ huge request/`NULL`, or panic under overflow-checks (build-dependent,
uncertain). Arguably outside valid allocation sizes; still an edge
divergence in `bitmap_alloc*`, `bitmap_zero_pure`, `arr32/64`.

### m2. KUnit test not cfg-gated for 32-bit
`arr32_roundtrip` test calls `bitmap_from_arr32` unconditionally;
that function is `#[cfg(target_pointer_width="64")]`.
`CONFIG_KUNIT=y` on 32-bit → compile failure of the test module.
Production symbols unaffected.

### m3. `gfp_zero()` semantics unverifiable from packet
`(1u32 << (bindings::___GFP_ZERO_BIT as u32))` is correct iff
`___GFP_ZERO_BIT` is a bit *index* (~9). If it were already a mask,
shift ≥32 would panic/wrap and `zalloc` would not zero. Binding
definition not supplied; treated as uncertain, not proven divergence.
Subject to that, `flags|gfp_zero()` matches `flags|__GFP_ZERO`.

### m4. `bitmap_from_arr64` signed conversion — noted, equivalent for valid inputs
`n=nbits as c_int` matches C `int n=nbits` implementation-defined wrap
on gcc/clang. For `nbits>INT_MAX` both skip the loop and then do
`bitmap[-1]` UB under the tail-mask guard. Valid contract implicitly
requires `nbits<=INT_MAX`; no divergence within it.

## Verified clean (static, valid inputs)

* **`bitmap_from_arr32`/`to_arr32` (64-bit):** loop step-2 emulation
  (`i+=1` inside + `i+=1` end) matches C `for(...i++){ if(++i<...) }`;
  `i/2` indexing, `<<32`/`>>32`, host-order integer copies (no endian
  conversion, correct for both LE/BE). Tail masks: `from` uses
  `bitmap_last_word_mask` = `(~0UL >> ((64-(nbits%64))%64))`;
  `to` uses `UINT_MAX >> ((-nbits)&31)` via `wrapping_sub` — identical.
  `nbits=0,32,33,64,65` all match; guards prevent `halfwords-1` underflow.
* **`bitmap_from_arr64`/`to_arr64` (32-bit):** `n>0;n-=64`, low-word then
  `val>>32` iff `n>32`; `to` uses `BITS_TO_LONGS` end pointer and
  `GENMASK_ULL((nbits-1)%64,0)` ≡ `(1u64<<(((nbits-1)%64)+1))-1`
  (shift ≤63 under `nbits%64!=0` guard). `nbits=0,32,33,64,65` match.
  Cfg `target_pointer_width=64/32` ≡ `BITS_PER_LONG==64/32` on Linux;
  exports match (`EXPORT_SYMBOL` ↔ `export_c_symbol!`).
* **Alloc/devm logic (modulo M1/M2/m3):** `zalloc`/`zalloc_node` OR
  `__GFP_ZERO`; `alloc_node` passes `node` through, `alloc` passes `-1`;
  `bitmap_free`→`kfree`; `devm_bitmap_alloc` NULL-check,
  `devm_add_action_or_reset` failure → `NULL` (reset frees, no double-free),
  `devm_bitmap_free`→`bitmap_free`; GPL exports for `devm_*`, non-GPL
  for others — all match upstream.
* **Primitives used by onto/fold:** `bit_word`, `test_bit_pure`
  (`>> (bit%BPL) &1`), `set_bit_pure` (`|=1<<(bit%BPL)`),
  `bitmap_zero_pure` (byte count `BITS_TO_LONGS*sizeof(c_ulong)`),
  `bitmap_last_word_mask` — bit indexing/widths correct for valid inputs.

**Summary:** `arr32/64` and devm/alloc logic are faithful, but B1/B2,
M1, and the unverifiable binding/gating prevent a `CLEAN` verdict.
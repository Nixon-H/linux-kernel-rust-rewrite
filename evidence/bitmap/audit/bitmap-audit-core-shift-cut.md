# Adversarial static audit — Linux 7.3.7 `lib/bitmap.c` region

Static audit only. No compilation, execution, or validation was performed.
Uncertainty is marked where the provided region does not contain the
definition (e.g. `BITS_TO_LONGS`, build gating, Rust std implementation).

## 1. Valid-input domain used

Upstream region alone does not define wrappers.  I use the contract
implied by the C code and `bitmap.h` usage:

* `bits/nbits` is an `unsigned int` (`c_uint`/u32) for which
  `BITS_TO_LONGS(bits)` does not overflow and a buffer of that many
  `unsigned long` words exists, suitably aligned, non-null if
  `BITS_TO_LONGS(bits)>0`.
* For shifts, the defined C cases are essentially `off <= lim`
  (`off=shift/BITS_PER_LONG`, `lim=BITS_TO_LONGS(nbits)`); wrappers
  normally guarantee `shift < nbits` or handle `shift>=nbits` themselves.
* For `bitmap_cut`, `first` is a bit index in the bitmap and the
  final `dst[first/BITS_PER_LONG]` access is in-bounds.
* `dst` may alias `src`/inputs exactly (`dst==src`); arbitrary partial
  overlap is not a documented contract, although the sequential
  read-before-write order is preserved in Rust in any case.

Out-of-domain cases where C is already UB are listed separately in §7;
they are not counted as valid-input divergences.

## 2. Shared primitives

| Primitive | C | Rust | Result |
|---|---|---|---|
| `BITS_PER_LONG` | 64 on LP64, 32 on ILP32 | `usize::BITS` as `c_uint` | Match on Linux LP64/ILP32. `c_ulong`=`unsigned long` (u64/u32), `usize` same width. |
| `BITS_TO_LONGS(n)` | `DIV_ROUND_UP(n,BITS_PER_LONG)` = `(n+BPL-1)/BPL` (macro not in snippet; standard `bitmap.h`/`math.h` definition — uncertainty noted) | `bits.div_ceil(BITS_PER_LONG)` | Match for `bits <= UINT_MAX-(BPL-1)`. Theoretical overflow divergence at extreme bits: §7.1. |
| `BITMAP_LAST_WORD_MASK(bits)` | `bits%BPL ? ~0UL>>(BPL-bits%BPL) : ~0UL` | `!0usize >> ((BPL.wrapping_sub(bits%BPL))%BPL)` | Match all `bits`: `r=0`→shift 0→all-ones; `r!=0`→shift `BPL-r`→low `r` bits set. |
| `BITMAP_FIRST_WORD_MASK` | `~0UL << (start%BPL)` | `!0usize << (start%BPL)` | Match; unused in this region. |

Endianness/bit indexing: both operate on native `unsigned long`
loads/stores and word shifts. Bit 0 is LSB of word 0 in both.
`memmove`/`ptr::copy` and `memset`/`write_bytes` are bytewise
copy/zero of the native word representation. No byte-swap anywhere.
Identical on little- and big-endian.

## 3. Per-function evidence

All functions: `bool`↔Rust `bool` (1 byte), `unsigned int`↔`c_uint`,
`unsigned long*`↔`*const/mut c_ulong`. Loop bounds, order, masking,
and read-before-write per word are preserved.

* **`__bitmap_equal`** — `lim=bits/BPL`, full-word loop, tail
  `(b1[k]^b2[k])&MASK`. Rust identical. `bits=0`: no deref, `true`.
  `bits=65`: word0 full, word1 masked to bit0. Match.

* **`__bitmap_or_equal`** — full-word `(b1|b2)!=b3`, tail
  `((b1|b2)^b3)&MASK)==0`, early `true` if `bits%BPL==0`. Rust identical.
  `bits=0`→`true`, no deref. Match.

* **`__bitmap_complement`** — `BITS_TO_LONGS` words, `dst=~src`
  (including don't-care bits in last word). Rust `!*src`. Match.

* **`__bitmap_shift_right`** — `off=shift/BPL, rem=shift%BPL`,
  `while off+k<lim`, upper from `src[off+k+1]` masked iff
  `off+k+1==lim-1`, shifted `<<(BPL-rem)` only if `rem!=0`;
  lower `src[off+k]` masked iff `off+k==lim-1`, `>>rem`;
  tail `memset(&dst[lim-off],0,off*8)`. Rust identical, including
  `write_bytes(dst.add(lim-off),0,off*sizeof(c_ulong))`.
  Shift amounts are 1..63/31 when used, 0..63 for lower. No u32
  overflow possible: `off<=134217727`, `k<lim<=134217728` (32-bit
  worst case), sum `<2^28`. `lim-1` is only evaluated inside the
  loop/else-branch where `lim>=1` resp. `off+k+1<lim`. `dst==src`
  safe: reads `src[k],src[k+1]` before writing `dst[k]`, ascending.
  Example `nbits=65,shift=1`: `dst[0]` bit63 gets `src` bit64 via
  masked upper; `dst[1]=0`. Match.

* **`__bitmap_shift_left`** — C: `int k=lim-off-1` (unsigned
  computation converted to `int`), descending, `lower=src[k-1]>>(BPL-rem)`
  iff `rem&&k>0`, `upper=src[k]<<rem`, `dst[k+off]=lower|upper`,
  then `memset(dst,0,off*size)`. Rust: `lim as i32`, signed
  `lim-off as i32-1`, descending `while k>=0`, same body and memset.
  Equivalence proof: `lim<=134217728`, `off<=134217727` for all u32
  inputs (BPL=32 worst case; half for 64), so `lim-off-1` ∈
  `[-134217728,134217727]`, fits `i32` with no overflow, and the C
  unsigned-wrap→`int` conversion on gcc/clang two's-complement
  yields the same negative value when `off>=lim`. E.g.
  `nbits=64,shift=64`: `lim=1,off=1,k=-1`, loop skipped, 1 word
  zeroed — both. `dst==src` safe descending. Match (see §7.2 for
  the abstract implementation-defined-conversion note).

* **`bitmap_cut`** — `keep` from `src[first/BPL]` masked to low
  `first%BPL` bits iff `first%BPL!=0`; `memmove`→`ptr::copy`
  (both overlap-safe); `cut` times: for `i=first/BPL..len-1`,
  `carry=dst[i+1]&1` iff `i<len-1`, `dst[i]=(dst[i]>>1)|(carry<<(BPL-1))`;
  finally `dst[first/BPL]&=~0UL<<(first%BPL); |=keep`. Rust identical.
  Rust `len as usize-1` is only evaluated inside `while i<len`, so
  `len>=1` there; C likewise does not enter the body for `len=0`.
  `keep` is read before the copy in both. Match.

* **`__bitmap_and` / `__bitmap_andnot`** — full words, tail masked
  with `BITMAP_LAST_WORD_MASK`, `result!=0`. Rust computes `v`,
  stores, accumulates — same per-word read-before-write if
  `dst` aliases an input. `bits=0`→`false`, no deref. Match.

* **`__bitmap_or` / `__bitmap_xor` / `__bitmap_replace`** —
  `BITS_TO_LONGS` words, no last-word masking (don't-care bits
  propagate). Rust identical formulas:
  `(old&~mask)|(new&mask)` for replace. Match.

* **`__bitmap_intersects`** — full-word `b1&b2`, tail masked.
  Rust identical. `bits=0`→`false`. Match.

Concrete edge parity (both implementations): `bits=0,1,63,64,65,128`;
`shift=0,1,63,64,65,nbits`; `cut=0`; `first%BPL=0,1,63`;
difference only in don't-care bits above `bits` in the last word is
ignored by equal/or_equal/and/andnot/intersects and propagated by
or/xor/complement/replace/shift_left/cut — in both.

## 4. Exports / config gating

C `EXPORT_SYMBOL` present for every region function.
Rust: every region function has `#[export] pub unsafe extern "C"`
plus `kernel::export_c_symbol!(name)` with the exact name
(`bitmap_cut` without `__`, others with `__`). No `#[cfg]` appears
in the region snippet; Makefile/Kconfig gating is not in the
provided region — uncertainty: build-level replacement of
`bitmap.o` by the Rust object cannot be verified from the snippet,
and the prompt states there is no C fallback/shim. No in-region
export divergence found.

Out-of-region note: the Rust snippet ends with an extra
`__bitmap_subset` (not in the upstream region) whose
`export_c_symbol!` line is not visible — possibly snippet
truncation. Its logic matches the known upstream function.
Not counted against this region; flagged as uncertainty only.

## 5. Findings (valid-input domain)

* **BLOCKER:** none.
* **MAJOR:** none.
* **MINOR:** none.

## 6. Difficult cases explicitly checked

Signedness in `__bitmap_shift_left` (proof in §3); `lim-1`/`len-1`
underflow reachability in shift_right/cut; `off+k` overflow
impossibility; shift-by-`BPL` avoidance (`rem==0` guards,
`%BPL` in mask); `memset` byte counts (`off*sizeof(unsigned long)`
vs `off*size_of::<c_ulong>()`); aliasing `dst==src` for shifts,
cut, and elementwise ops; `bits=0` no-deref cases except `cut`
(final `dst[first/BPL]` access exists in both).

## 7. Out-of-domain / theoretical notes (not valid-input findings)

1. **`BITS_TO_LONGS` overflow.** For `bits > UINT_MAX-(BPL-1)`
   (e.g. BPL=64, `bits=0xFFFFFFFF`): C `(bits+63) mod 2^32 = 62`,
   `/64 = 0` words; Rust `div_ceil` (current std divide-first
   implementation — toolchain-dependent, uncertainty) = 67108864
   words. Affects complement, shifts, cut, or, xor, replace.
   Requires a >512 MiB bitmap allocation to be a valid buffer;
   no realistic in-kernel caller. If that strict u32 domain were
   counted valid, this would be a MINOR divergence.
2. **`shift_left` conversion.** Abstract C conversion of
   out-of-range unsigned to `int` is implementation-defined;
   on Linux gcc/clang two's-complement it matches Rust for all
   u32 inputs per the bounds proof above.
3. **UB inputs.** `shift_right` with `off>lim` (`lim-off` wraps),
   `shift_left` with `off>lim` (memset overruns), `bitmap_cut`
   with `first/BPL>=len` or `nbits=0`: C is UB (wrap/OOB);
   Rust is panic-with-overflow-checks or UB. Failure mode may
   differ; behaviour is undefined in both, excluded from valid domain.

## 8. Verdict

**CLEAN** — no BLOCKER, MAJOR, or MINOR divergence in exact
behaviour for valid inputs as defined in §1, across integer
widths/signedness, bit indexing, endianness, loops, edge cases,
and exports in this region. The §7 items are out-of-domain or
implementation-dependent theoretical notes, explicitly marked
as uncertainty; no validation beyond static analysis was performed.
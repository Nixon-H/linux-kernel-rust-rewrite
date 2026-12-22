## Scope

Audited the provided Rust draft against the provided upstream C (`curve25519-hacl64.c`) line by line by function. No tools were used. No build, tests, or runtime validation were performed.

## Function-by-function audit

### Constants / alignment / helpers
- `CURVE25519_KEY_SIZE = 32` matches `CURVE25519_KEY_SIZE` use in C signature (`Rust: const CURVE25519_KEY_SIZE: usize = 32;` / C: `u8 mypublic[CURVE25519_KEY_SIZE]...`).
- Alignment wrappers match C `__aligned(32)`:
  - Rust: `#[repr(align(32))] struct AlignedU64x10([u64; 10]);` / C: `u64 buf[10] __aligned(32) = { 0 };`
  - Rust: `#[repr(align(32))] struct AlignedU8x32([u8; 32]);` / C: `u8 e[32] __aligned(32) = { 0 };`
- `copy_u64` / `memcpy_u8` use `copy_nonoverlapping`, matching C `memcpy` on non-overlapping regions (e.g. Rust `copy_u64(output, input, 5)` / C `memcpy(output, input, 5 * sizeof(*input))`).
- Endianness helpers match C unaligned LE access:
  - Rust: `u64::from_le_bytes(tmp)` / C: `get_unaligned_le64(...)`
  - Rust: `val.to_le_bytes()` + copy / C: `put_unaligned_le64(...)`
- Scalar clamping matches the standard clamp used by `curve25519_clamp_secret`:
  - Rust: `*secret.add(0) &= 248u8; *secret.add(31) = (*secret.add(31) & 127u8) | 64u8;`
  - C: calls `curve25519_clamp_secret(e);` (same canonical bit operations). No arithmetic/output difference.

### Field/mask primitives
- `u64_eq_mask`: identical formula (`x ^ b`, `!x + 1` / `~x + 1`, `>> 63`, `- 1`) with Rust `wrapping_add/sub` preserving C unsigned semantics.
  - Rust: `let minus_x: u64 = (!x).wrapping_add(1u64); ... let c: u64 = xnx.wrapping_sub(1u64);`
  - C: `u64 minus_x = ~x + (u64)1U; ... u64 c = xnx - (u64)1U;`
- `u64_gte_mask`: identical expression sequence and final mask.
  - Rust: `let q: u64 = x_xor_y | x_sub_y_xor_y; let x_xor_q_: u64 = (x ^ q) >> 63u32;`
  - C: `u64 q = x_xor_y | x_sub_y_xor_y; u64 x_xor_q_ = x_xor_q >> (u32)63U;`
- `modulo_carry_top`: identical.
  - Rust: `let b4_: u64 = b4 & 0x7ffffffffffffu64; let b0_: u64 = b0.wrapping_add(19u64.wrapping_mul(b4 >> 51));`
  - C: `u64 b4_ = b4 & 0x7ffffffffffffLLU; u64 b0_ = b0 + 19 * (b4 >> 51);`

### Wide multiply/carry/squaring core
- `fproduct_copy_from_wide_`: 5 limbs, truncating `u128` to `u64` as in C. Matches.
- `fproduct_sum_scalar_multiplication_`: 5 limbs, `output[i] += input[i] * s` in 128-bit width. Matches.
  - Rust: `(*output.add(n)).wrapping_add((*input.add(n) as u128).wrapping_mul(s as u128))`
  - C: `output[n] += (u128)input[n] * s;`
- `fproduct_carry_wide_`: four carry steps for ctr 0..3 only, same mask `0x7ffffffffffff`, shift `51`, carry into `ctr+1`. Matches exactly.
- `fmul_shift_reduce`: same rotate/shift sequence (ctr=4,3,2,1 copying `ctr-1` to `ctr`), then `output[0]=tmp; output[0]=19*b0`. Matches.
- `fmul_mul_shift_reduce_`: same 4 unrolled steps plus 5th step using `i=4`; same call order (`sum_scalar_multiplication_` then `fmul_shift_reduce`) and same final no-shift-after-last-mul behavior. Rust naming differs for shadowed temporaries but semantics are identical.
- `fmul_fmul`: copies 5 input limbs, zeroes 5-limb `u128` accumulator, multiplies, carries, top-limb reduction (`b4 & mask`, `b0 + 19*(b4>>51)`), copies wide, then final limb0->limb1 carry. Matches C.
- `fsquare_fsquare__`: all expressions match C exactly:
  - `d0=r0*2, d1=r1*2, d2=r2*2*19, d419=r4*19, d4=d419*2`
  - `s0 = r0*r0 + d4*r1 + d2*r3`
  - `s1 = d0*r1 + d4*r2 + r3*19*r3`
  - `s2 = d0*r2 + r1*r1 + d4*r3`
  - `s3 = d0*r3 + d1*r2 + r4*d419`
  - `s4 = d0*r4 + d1*r3 + r2*r2`
- `fsquare_fsquare_`: same carry/reduction/final-carry sequence as C.
- `fsquare_fsquare_times_`: same control flow (`do one square, then while i < count1 square`) as C (`square once; for (i=1; i<count1; ++i) ...`). Edge case `count1==0` behaves the same as C (one squaring) but all upstream callers pass positive counts.
- `fsquare_fsquare_times` / `fsquare_fsquare_times_inplace`: same copy/init and temp `u128[5]` usage.

### Inversion / field ops
- `crecip_crecip`: exponentiation chain matches C step-for-step, including buffer aliasing.
  - Same sequence: `sq^1(a0,z); sq^2(t00,a0); mul(b0,t00,z); mul(a0,b0,a0); sq^1(t00,a0); mul(b0,t00,b0); sq^5(t00,b0); mul(b1,t01,b1); sq^10(t01,b1); mul(c0,t01,b1); sq^20(t01,c0); mul(t01,t01,c0); sq_inplace^10(t01); mul(b1,t01,b1); sq^50(t01,b1); mul(c,t0,b); sq^100(t0,c); mul(t0,t0,c); sq_inplace^50(t0); mul(t0,t0,b); sq_inplace^5(t0); mul(out,t0,a)`.
  - Same pointer aliases (`t01/b1/c0` reuse `buf+5/+10/+15`). No arithmetic/output difference.
- `fsum`: 5 limb-wise wrapping additions. Matches.
- `fdifference`: copies `b` into temp, adds bias constants, then stores `tmp - a` into `a`. Matches exactly.
  - Biases match: `0x3fffffffffff68, 0x3ffffffffffff8, 0x3ffffffffffff8, 0x3ffffffffffff8, 0x3ffffffffffff8`.
- `fscalar`: 5 wide products + same carry/reduction/copy. Matches.
- `fmul` / `crecip` wrappers: direct passthroughs. Match.

### Conditional swap / ladder
- `point_swap_conditional_step`: same `i = ctr-1`, same mask `swap1 & (ai ^ bi)`, same XOR swap. Constant-time shape preserved.
- `point_swap_conditional5`: same order 5,4,3,2,1.
- `point_swap_conditional`: same `swap1 = 0 - iswap` / `wrapping_sub`, swaps both 5-limb halves. Matches.
- `point_copy`: copies 10 limbs as two 5-limb copies. Matches.
- `addanddouble_fmonty`: structure, temporaries, buffer offsets, and operation order match C exactly (`buf[40]`, offsets 0/5/10/15/20/25/30/35, all `fsum/fdifference/fmul/fsquare_fsquare_times/fscalar` calls in same sequence). No divergence found.
- Ladder bit handling/order matches:
  - `ladder_smallloop_cmult_small_loop_step`: uses `bit = (byt >> 7) as u64` before and after add-and-double; swaps with that bit. Matches C.
  - `ladder_smallloop_cmult_small_loop_double_step`: processes `byt`, then `byt << 1`. Matches.
  - `ladder_smallloop_cmult_small_loop`: repeats 4 double-steps, shifting `byt <<= 2` each iteration. Matches.
  - `ladder_bigloop_cmult_big_loop`: iterates bytes from `i=31` down to `0`. Matches.
  - `ladder_cmult`: zeroed 40-limb point buffer, `nqpq` copied from `q`, `nq[0]=1` (infinity X/Z representative used by upstream), loops 32 bytes, copies result from `nq`. Matches.

### Formatting / contraction
- `format_fexpand`: same byte offsets (`+6,+12,+19,+24`), same LE loads, same shifts/masks:
  - `output0 = i0 & 0x7ffffffffffff`
  - `output1 = (i1 >> 3) & 0x7ffffffffffff`
  - `output2 = (i2 >> 6) & 0x7ffffffffffff`
  - `output3 = (i3 >> 1) & 0x7ffffffffffff`
  - `output4 = (i4 >> 12) & 0x7ffffffffffff`
- `format_fcontract_first_carry_pass/full`: same carry chain and `modulo_carry_top`. Matches.
- `format_fcontract_second_carry_pass/full`: same carry chain, `modulo_carry_top`, then final `i0/i1` carry. Matches.
- `format_fcontract_trim`: same mask constants and conditional subtraction.
  - `mask0 = u64_gte_mask(a0, 0x7ffffffffffedu64)`
  - `mask1..4 = u64_eq_mask(a1..a4, 0x7ffffffffffffu64)`
  - subtracts masked `p` limbs. Matches.
- `format_fcontract_store`: same pack expressions and LE stores.
  - `o0 = (t1 << 51) | t0`
  - `o1 = (t2 << 38) | (t1 >> 13)`
  - `o2 = (t3 << 25) | (t2 >> 26)`
  - `o3 = (t4 << 12) | (t3 >> 39)`
- `format_fcontract`: same call order. Matches.
- `format_scalar_of_point`: same aligned 10-limb temp, `crecip(zmone,z)`, `fmul(sc,x,zmone)`, `format_fcontract(scalar,sc)`. Matches.

### Top-level behavior / ABI
- Rust: `#[no_mangle] pub unsafe extern "C" fn curve25519_generic(mypublic: *mut u8, secret: *const u8, basepoint: *const u8)`
- C: `void curve25519_generic(u8 mypublic[CURVE25519_KEY_SIZE], const u8 secret[CURVE25519_KEY_SIZE], const u8 basepoint[CURVE25519_KEY_SIZE])`
- Externally visible symbol name and C ABI are compatible. Argument meaning/order is preserved.
- Execution sequence matches exactly: expand basepoint, set `z[0]=1`, copy/clamp secret into aligned local `e`, initialize `nq[0]=1`, `ladder_cmult`, `format_scalar_of_point`, zeroize `buf`, `e`, `buf0`.
- Zeroization covers the same sensitive temporaries as C (`buf[15]`, `e[32]`, `buf0[10]`).

## Arithmetic/output blockers

None found.

- No finite-field arithmetic expression mismatch was identified.
- `u128` carry/width handling matches the C `u128` operations.
- Mask generation, conditional swap, ladder bit order, inversion chain, endianness, scalar clamping, and output contraction match upstream.

## Minor/non-blocking issues

1. **Manual zeroization helper (minor/style/assurance):** Rust implements `memzero_explicit_u8` with volatile byte stores plus a `SeqCst` compiler fence (`Rust: core::ptr::write_volatile(...); core::sync::atomic::compiler_fence(SeqCst)`) instead of a kernel-provided explicit-zero primitive. This is semantically plausible and should prevent compiler elision, but it is not the canonical kernel helper used by C `memzero_explicit`.
2. **Potential unused import warning (minor compile risk):** `use kernel::prelude::*;` is not referenced by the shown code. Depending on kernel build settings (`-D warnings`), this may fail compilation, but it does not affect arithmetic/output behavior.
3. **Raw-pointer/unsafe style (non-blocking here):** The transcription uses pervasive raw pointer arithmetic (as expected for a 1:1 port). I found no aliasing pattern that differs from the C source, but this remains an unsafe-style maintenance risk, not an observed arithmetic mismatch.

## Verdict

**ACCEPT WITH MINOR ISSUES**
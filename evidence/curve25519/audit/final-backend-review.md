## Scope

Independent audit of the corrected Rust HACL64 backend against the provided upstream C only (no tools used, no recompilation/retest performed). The reported validation evidence is treated as reported, not independently reproduced:

- Reported: object compile 0 warnings/0 errors; full kernel build #20 0 warnings/0 errors.
- Reported: QEMU/KUnit upstream `curve25519` pass 2 fail 0 skip 1; embedded `curve25519_rust` pass 5 fail 0 skip 0; initramfs alive/complete; no panic/BUG/Oops/WARNING patterns.
- Reported: `Module.symvers` exports `curve25519` and `curve25519_generate_public` once each; `curve25519_generic` is vmlinux-local/not exported.

## Mechanical compile-correction check

The stated corrections are mechanical and do not alter arithmetic/control flow:

- **Explicit `unsafe` blocks / redundant inner `unsafe` in `unsafe fn`s** (e.g. `memcpy_u8`, `memzero_explicit_u8`, all field helpers): only satisfies Rust raw-pointer/unsafe requirements; no operand, branch, or memory-order change.
- **Crate doc** (`//! HACL64 Curve25519 scalar multiplication backend.`): documentation only.
- **Removed unused import/constant**: not present in corrected code; no runtime effect.
- **Immutable/loop temporaries**:
  - `ladder_smallloop_cmult_small_loop`: C `while (i--) { ... byt <<= 2; }` mutates local params. Rust `let mut byt_local = byt; while i != 0 { i -= 1; ...; byt_local = byt_local << 2; }` is equivalent (same pre-decrement count, same per-iteration byte value). (`ladder_smallloop_cmult_small_loop`)
  - `fmul_mul_shift_reduce_`: C block-shadowed `input2i` names; Rust uses `input2i_0.._3` then `i/input2i` for the 5th step. Same values/order; no control-flow change.

## Arithmetic / carry / endian parity

- **Masks/constants propagate unchanged**: `0x7ffffffffffffu64` (51-bit mask), `0x3fffffffffff68u64` / `0x3ffffffffffff8u64` bias in `fdifference`, `121665u64` scalar, `19` reduction factor, `0x7ffffffffffedu64` trim threshold. (`modulo_carry_top`, `fdifference`, `fscalar`/`addanddouble_fmonty`, `format_fcontract_trim`)
- **Carry/reduction sequence matches**:
  - `fproduct_carry_wide_` carries limbs 0->1,1->2,2->3,3->4 with `r0 = tctr as u64 & 0x7ffffffffffffu64`, `c = tctr >> 51`, `tmp[ctr+1] += c` (wrapping u128 add). Same as C.
  - `fmul_fmul` and `fsquare_fsquare_` both do wide carry, reduce top limb (`b4_ = b4 & mask; b0_ = b0 + 19*((b4>>51) as u64)`), copy from wide, then final `output[0]/output[1]` carry (`i1_ = i1 + (i0 >> 51)`). Matches C.
  - `fscalar` uses the same wide-carry + top-limb reduction path as C (no extra final output[0]/[1] carry, matching C).
  - `format_fcontract_first/second_carry_full` match C: pass + `modulo_carry_top`; second additionally folds `input[0]>>51` into `input[1]`.
- **Field ops match**: `fsum` is 5 wrapping adds; `fdifference` copies `b`, biases, then stores `yi - xi` (wrapping sub) into `a`; `fmul_shift_reduce` rotates and sets `output[0] = 19*tmp`. Same as C.
- **Endian/loading/storing match**: `get_unaligned_le64`/`put_unaligned_le64` use explicit little-endian byte conversion (`from_le_bytes`/`to_le_bytes`) via byte copies; `format_fexpand` reads offsets 0,6,12,19,24 and uses the same shifts/masks; `format_fcontract_store` packs `o0..o3` and stores 4 LE u64s. No endian widening/narrowing change.

## Aliasing / memory-safety observations

- Raw-pointer aliasing patterns mirror C: `fsquare_fsquare__` reads `output` and writes `tmp` only; `fsquare_fsquare_` then reduces/writes back to `output`; `fmul_fmul` multiplies from a local `tmp` copy of `input`, so `output` may alias `input/input21` as in C. No conflicting simultaneous read/write through distinct pointers beyond C's pattern.
- `copy_u64`/`memcpy_u8` use `copy_nonoverlapping`, which matches C `memcpy`'s non-overlap contract. All visible call sites use disjoint source/destination regions (`fdifference` copies `b` into local `tmp`; `fsquare_fsquare_times` copies input to output before in-place squaring; point/ladder buffers are distinct slices). No overlap observed.
- `point_swap_conditional` uses XOR mask with `swap1 = 0u64.wrapping_sub(iswap)` and `iswap` is only 0/1 from `byt >> 7`; matches C constant-time selection shape.

## Zeroization / ABI / test-surface notes

- **Zeroization**: `curve25519_generic` zeroizes the same three sensitive top-level buffers as C: `buf` (`[u64;15]`, 120 bytes), `e` (`[u8;32]`), `buf0` (`[u64;10]`, 80 bytes) via volatile byte writes + `SeqCst` compiler fence. This matches the C `memzero_explicit` points.
- **Zeroization parity (non-blocking)**: intermediate stack buffers inside `crecip` (`[u64;20]`), `addanddouble_fmonty` (`[u64;40]`), `ladder_cmult` (`[u64;40]`), and `format_scalar_of_point` (`[u64;10]`) are not zeroized, but this is identical to upstream C; not a Rust migration regression.
- **ABI**: `#[no_mangle] pub unsafe extern "C" fn curve25519_generic(mypublic: *mut u8, secret: *const u8, basepoint: *const u8)` matches the C pointer-parameter ABI. Reported symbol-surface evidence is consistent with intent (`curve25519_generic` local/non-exported; only `curve25519` / `curve25519_generate_public` exported).
- **Test limitation**: reported KUnit/QEMU/module-surface evidence is positive but limited (upstream 2 pass/0 fail/1 skip; embedded 5 pass/0 fail/0 skip). I did not run these tests; no additional test defect is evidenced by the code, but this remains external validation evidence, not proof.

## Remaining blocking defects

No remaining arithmetic, endian, carry, aliasing, zeroization, ABI, or test defect was identified in the corrected Rust that blocks counting this as the generic backend on the reported evidence.

**Verdict: ACCEPT WITH MINOR ISSUES** (non-blocking: redundant nested `unsafe` blocks are stylistic only; `copy_nonoverlapping` is stricter than necessary but matches C's non-overlap contract and current call graph; intermediate non-zeroized internal buffers match upstream C rather than being a migration regression; validation remains reported, not independently reproduced).
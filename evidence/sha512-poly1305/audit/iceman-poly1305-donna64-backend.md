# Stage 3 adversarial audit: `poly1305-donna64.c` -> Rust

## Scope / method
- Compared the Rust artifact line-by-line against the upstream C implementation (`poly1305_core_setkey`, `poly1305_core_blocks`, `poly1305_core_emit`) and the provided internal header.
- No tools, no file inspection, no code execution. No validation is claimed beyond static review of the inline source.
- Architecture acceleration and module/metadata integration are treated as documented out-of-scope integration limitations (not output-correctness defects), per instructions.

## Line-by-line semantic comparison

### 1) Key clamping / `poly1305_core_setkey`
- **Load semantics:** C uses `get_unaligned_le64(&raw_key[0/8])`; Rust uses `get_unaligned_le64(raw_key/raw_key.add(8))` implemented as byte-copy + `u64::from_le_bytes` (`unsafe fn get_unaligned_le64`). Same unaligned little-endian 64-bit load. ✅
- **Clamp masks:** C masks are `0xffc0fffffffULL`, `0xfffffc0ffffULL`, `0x00ffffffc0fULL`. Rust uses `0x0000_0ffc_0fff_ffff`, `0x0000_0fff_ffc0_ffff`, `0x0000_000f_ffff_fc0f`, which are the same 44-bit values (same bit patterns). ✅
- **Limb extraction:** C computes `r0=t0 & mask0`, `r1=((t0>>44)|(t1<<20)) & mask1`, `r2=(t1>>24) & mask2`. Rust matches exactly. ✅
- **Precomputed `s = 20*r`:** C computes `r1 * 20` and `r2 * 20` as `u64` multiplication (unsigned wrap semantics). Rust uses `wrapping_mul(20)`, which is equivalent and avoids Rust debug-overflow panic. Products are mathematically within ~46 bits anyway. ✅
- **Memory/layout contract:** Rust `Poly1305Key64 { r64: [u64; 3] }` is `repr(C, align(8))`, size 24; `Poly1305CoreKey64` contains `key` then `precomputed_s`, size 48; compile-time asserts enforce size/align. This matches the expected 64-bit backend layout/field offsets used by C (`key->key.r64[...]`, `key->precomputed_s.r64[...]`). ✅

### 2) Block processing / `poly1305_core_blocks`
- **Zero-block no-op:** C `if (!nblocks) return;` before any load/store. Rust `if nblocks == 0 { return; }`. No state/src/key dereference on zero. Matches the test `zero_blocks_is_a_noop`. ✅
- **Hibit handling:** C `hibit64 = ((u64)hibit) << 40;`. Rust `(hibit as u64) << 40`. Same. ✅
- **State/key load and writeback:** Both load `r0,r1,r2,h0,h1,h2,s1,s2` into locals, process, then store only `h0,h1,h2` back. `r/s` are not modified. ✅
- **Loop shape/count:** C `do { ... input += POLY1305_BLOCK_SIZE; } while (--nblocks);` (after nonzero guard). Rust `loop { ... input = input.add(16); remaining -= 1; if remaining == 0 { break; } }`. Same iteration count and order. ✅
- **Input block decode:** C reads `t0/t1` as LE64 and forms limbs `t0 & 0xfffffffffff`, `((t0>>44)|(t1<<20)) & 0xfffffffffff`, `(((t1>>24)) & 0x3ffffffffff) | hibit64`. Rust matches with `MASK44=0x0000_0fff_ffff_ffff` and `MASK42=0x0000_03ff_ffff_ffff` (same masks). ✅
- **Accumulator addition:** C uses `+=` on `u64` (defined unsigned wrap). Rust uses `wrapping_add`. Equivalent; values are within u64 range in normal operation. ✅

### 3) 64x64-to-128 multiplication / accumulation
- **Products and terms:** C computes:
  - `d0 = h0*r0 + h1*s2 + h2*s1`
  - `d1 = h0*r1 + h1*r0 + h2*s2`
  - `d2 = h0*r2 + h1*r1 + h2*r0`
  using `u128` temporaries. Rust computes the same nine terms in the same grouped order, directly accumulating into `u128`. Mathematically identical. ✅
- **Width semantics:** Rust `u128` corresponds to C `u128` (`__uint128_t`) for this 64-bit backend. Operand ranges (at most ~45-bit h limbs times 44/48-bit r/s limbs, three-term sums) are far below 128-bit overflow, so no carry loss is possible.

### 4) Carry propagation / lazy reduction
- **Partial reduction sequence:** C:
  - `c = d0>>44; h0=d0&MASK44; d1+=c;`
  - `c = d1>>44; h1=d1&MASK44; d2+=c;`
  - `c = d2>>42; h2=d2&MASK42; h0+=c*5; c=h0>>44; h0&=MASK44; h1+=c;`
  Rust matches exactly, including shift widths (44,44,42), masks, carry fold `c*5` from 2^130 to base field, and final h0->h1 carry. ✅
- **Lazy reduction property preserved:** No h1->h2 carry is performed at loop end in either version; this matches upstream donna64 and is safe because subsequent `u128` accumulation absorbs the temporary range. ✅

### 5) Final reduction / `poly1305_core_emit`
- **Full carry pass:** Rust reproduces C's two full carry chains plus final h0->h1 carry (`h1>>44 -> h2`, `h2>>42 -> h0*5`, `h0>>44 -> h1`, repeated, then `h1>>44 -> h2`, `h2>>42 -> h0*5`, `h0>>44 -> h1`). Same masks and wrapping behavior. ✅
- **`h + (-p)` computation:** C computes `g0=h0+5; carry; g1=h1+c; carry; g2=h2+c-(1ULL<<42)`. Rust matches with `wrapping_add`/`wrapping_sub`. The intentional borrow in `g2` is preserved. ✅
- **Constant-time-style selection:** C uses `c = (g2 >> 63) - 1` (unsigned wrap) to build mask, selects `g` when borrow clear (`h >= p`) else keeps `h`. Rust uses `(g2 >> 63).wrapping_sub(1)` and identical mask/select algebra. Same result. ✅

### 6) Nonce handling / output packing
- **Null nonce:** C `if (likely(nonce)) { ... }`. Rust `if !nonce.is_null() { ... }`. Same control-flow semantics (`likely` hint omission is not semantic). ✅
- **Nonce load:** C reads `nonce[0..3]` as u32 words into `t0=(nonce[1]<<32)|nonce[0]`, `t1=(nonce[3]<<32)|nonce[2]`. Rust reads the same u32 values with `add(0..3)`. Same endianness/word order. ✅
- **Nonce addition:** Both add nonce as 44/44/42-bit limbs with carries h0->h1->h2, then mask h2 to 42 bits. This matches C. The 128-bit MAC packing discards h2 bits above bit 39, so no extra bit leaks; behavior is identical. ✅
- **Packing:** C/Rust both do `h0 = h0 | (h1 << 44); h1 = (h1 >> 20) | (h2 << 24);` then write two LE64s. Order is correct (old h1 used for h0 before h1 overwrite). ✅

## Exports / ABI / hidden C dependencies
- **Exported symbols:** C exports `poly1305_core_setkey`, `poly1305_core_blocks`, `poly1305_core_emit` via `EXPORT_SYMBOL`. Rust exports the same three names via `kernel::export_c_symbol!`. ✅
- **Signatures:** `extern "C"` signatures are ABI-compatible (`*mut/*const` repr(C) structs, `*const c_void`, `c_uint`, `u32`, `*const u32`). ✅
- **No hidden C algorithm calls:** Load/store helpers are reimplemented locally; no C poly1305 core/helper calls remain. ✅
- **Header-only inlines not in `.c`:** The internal header's `poly1305_core_init` and generic wrappers are not implemented in Rust. This is not a defect for migrating `poly1305-donna64.c` (those are header inlines, not symbols defined in the C file). Callers using the C header still get the C inlines.

## KUnit oracle quality
- **Positive:** `rfc7539_core_vector_with_nonce` is a real RFC 7539 known-answer vector (key/message/final padded block/nonce split) and exercises setkey, two-block processing (nblocks=2, hibit=1), final partial block (nblocks=1, hibit=0), and nonce emit. This is strong for basic correctness.
- **Positive:** `core_emit_without_nonce_matches_independent_oracle` exercises the null-nonce path.
- **Positive:** `zero_blocks_is_a_noop` checks the early-return contract without mutating state (and passes null src).
- **Minor coverage gaps:** No direct assertion of clamped `r`/`s` limb values after `setkey`; no carry-boundary/adversarial vectors (e.g. values forcing multi-carry reduction edges); no-nonce "independent oracle" constant is not derivationally evidenced in the test; no multi-call accumulation beyond the one RFC sequence. These limit confidence but do not show an implementation mismatch.

## Findings (severity)

### MINOR-1: Limited test-oracle coverage for edge semantics
- **Evidence:** Tests cover RFC 7539 (`rfc7539_core_vector_with_nonce`), one fixed no-nonce hash (`core_emit_without_nonce_matches_independent_oracle`), and zero-block no-op (`zero_blocks_is_a_noop`).
- **Why minor:** Core happy path and key contracts are exercised, but there is no direct clamp-limb assertion and no carry-boundary vectors. This is an oracle-quality limitation, not observed incorrectness.

### MINOR-2: Header inline helpers not provided by Rust unit
- **Evidence:** C `.c` defines/exports only the three core functions; internal header additionally defines inline `poly1305_core_init` / `poly1305_*_generic` wrappers.
- **Why minor:** Not part of the migrated `.c` symbol surface; acceptable if C header remains the wrapper source. Worth tracking for integration completeness.

### MINOR-3: `u128` accumulation uses panicking operators in Rust debug (theoretically)
- **Evidence:** `d0/d1/d2` use `+=` on `u128` (`d0 += ...` etc.), while scalar `u64` paths use `wrapping_*`.
- **Why minor:** Given algorithm invariants, d0/d1/d2 are bounded to ~91 bits, so overflow is unreachable in valid operation. C unsigned `u128` arithmetic wraps by definition; Rust debug panic would differ only on invalid/unreachable states.

## Output-correctness assessment
- Key clamping: **matches C**.
- 64x64-to-128 multiplication and term placement: **matches C**.
- Carry propagation / lazy reduction: **matches C**.
- Final reduction / `h >= p` selection: **matches C**.
- Block loop / full-block handling / hibit: **matches C**.
- Nonce handling (null and non-null): **matches C**.
- Zero-block no-op: **matches C**.
- Wrapping arithmetic semantics: **equivalent (or safely stronger in Rust where overflow is unreachable)**.
- Exports / C symbol surface: **matches required `.c` exports**.
- Hidden C dependencies in algorithm path: **none found**.

**Verdict: ACCEPT** (no BLOCKER/MAJOR correctness defects found; minor test/integration notes only).
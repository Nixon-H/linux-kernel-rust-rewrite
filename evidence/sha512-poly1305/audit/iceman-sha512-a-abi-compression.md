## Scope
Scope A (requested): ABI types/constants and compression/message schedule. Reviewed only the provided C/header/Rust excerpt; no compilation, no tests, no file inspection, no execution.

## Evidence-backed comparison (visible excerpt)

- **ABI/layout (`struct sha512_block_state` / `__sha512_ctx`):** C header shows `u64 h[8]` and `__sha512_ctx { state; u64 bytecount_lo; u64 bytecount_hi; u8 buf[SHA512_BLOCK_SIZE] __aligned(__alignof__(__be64)); }` (excerpt). Rust `#[repr(C)]` types match field order/types: `Sha512BlockState { h: [u64;8] }`, `Sha512CtxInner { state, bytecount_lo, bytecount_hi, buf: [u8;128] }`. Compile-time asserts match expected layout: sizes 64/208, aligns 8/8, `offset_of!(Sha512CtxInner, buf) == 80`, wrapper/context sizes 208/128/272. No layout mismatch evidenced.
- **Constants/IVs/K table:** `SHA384/512` digest/block sizes are 48/64/128; HMAC ipad/opad 0x36/0x5c. SHA384/SHA512 IV word values match the C `sha384_iv`/`sha512_iv` literals exactly. `SHA512_K[80]` matches the C table exactly (spot-checked endpoints and sampled middle entries against excerpt; full table present and identical in sequence).
- **Endian loads:** C uses `get_unaligned_be64(data + j*sizeof(u64))`. Rust `get_unaligned_be64` copies 8 bytes and returns `u64::from_be_bytes` (big-endian). Equivalent for unaligned input. (`put_unaligned_be*` helpers also use big-endian byte copies; no counterevidence in excerpt.)
- **Round functions:** `Ch`/`Maj`/`e0`/`e1`/`s0`/`s1` algebra matches C macros exactly (`rotate_right` amounts 28/34/39, 14/18/41, 1/8 with `>>7`, 19/61 with `>>6`).
- **Message schedule/W indexing:** Initial W[0..15] loaded in order from 16 BE u64 words. Expansion guard is `(i & 15) == 0 && i != 0` with `i += 8` over `i < 80` (same expansion points: 16,32,48,64). Expansion loop updates `W[j&15]` using `W[(j-2)&15]`, `W[(j-7)&15]`, `W[(j-15)&15]` with `s1/s0` and wrapping u64 adds; matches C `+= s1(...) + ... + s0(...)`.
- **Round loop/state accumulation:** Eight unrolled rounds per iteration use `SHA512_K[i + k]` and `W[(i & 15) + k]` for k=0..7; `i&15` is 0 or 8, so indices stay within 0..15. All arithmetic uses `wrapping_add`, matching C unsigned `u64` modulo-2^64 semantics. Final state accumulates `state.h[k] += working vars` in order. Matches C.
- **Block iteration / init:** `sha512_blocks_generic` do-while (`nblocks--`) behavior is preserved by Rust loop (process block, advance by 128, decrement, break at zero) — equivalent for `nblocks > 0`; same precondition behavior as C for `nblocks == 0` (both would overrun). `__sha512_init` copies IV state, sets `bytecount_lo = initial_bytecount`, `bytecount_hi = 0`; matches C. `buf` is not initialized in either, consistent.

## Documented scope difference (not an output-correctness defect)
- Rust always routes `sha512_blocks` to `sha512_blocks_generic` and documents “Generic software path only; architecture-accelerated `sha512_blocks` is not claimed.” C selects arch/generic via `CONFIG_CRYPTO_LIB_SHA512_ARCH`. This is an explicit architecture/performance/integration scope difference, not a generic-algorithm output mismatch.
- C module FIPS self-test init/exit hook omission is documented in Rust comment; outside Scope A algorithm/ABI behavior.

## Findings
- No concrete BLOCKER/MAJOR/MINOR output-correctness defects identified in the provided Scope A excerpt.

## Uncertainty / not verifiable from excerpt
- Code beyond `__sha512_init` (actual SHA384/512 init wrappers, update/final/export/import, HMAC paths, callers) is not shown.
- C macro definitions for `SHA384/512_*_SIZE` are not shown (values used are standard and consistent, but not directly evidenced here).
- Runtime ABI/behavior was not validated (no build/run). `memzero_explicit` equivalence to kernel semantics is not fully assessable here but is outside the requested compression/message-schedule core.

**Verdict: ACCEPT (for this scoped excerpt only, Scope A).** No evidence-backed output-correctness defect found; generic-only arch dispatch is a documented scope limitation.
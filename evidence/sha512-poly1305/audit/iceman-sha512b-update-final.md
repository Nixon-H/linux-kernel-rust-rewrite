## Scope
SHA-384/SHA-512 init/update/final/one-shot logic (C lines 142-252 vs Rust lines 478-657). No tools used; no code executed; no validation claimed beyond source comparison.

## Findings

No concrete output-correctness defects evidenced in the scoped region.

### MINOR (non-output-correctness) — Redundant zero-initialization in one-shot helpers
- **Evidence:** C `sha384`/`sha512` declare `struct sha*_ctx ctx;` then call `*_init()` (C 227-235, 237-245). Rust uses `let mut ctx: Sha384Ctx = core::mem::zeroed();` before `sha384_init` (Rust 628-635; similarly 642-649).
- **Why minor:** `__sha512_init` writes all semantically relevant fields (`state`, `bytecount_lo`, `bytecount_hi`) (C 146-152 / Rust 478-483). `buf` is only read for bytes explicitly written by update/final. Zeroing is harmless but unnecessary work; not an output-correctness defect.

## Checked equivalences (no defect evidenced)
- **Init/state/bytecount:** `__sha512_init` copies IV, sets `bytecount_lo = initial_bytecount`, `bytecount_hi = 0` (C 146-152 / Rust 478-483). `sha384_init`/`sha512_init` pass correct IV and 0 and are exported (C 154-166 / Rust 486-505).
- **Bytecount carry:** C uses `check_add_overflow(ctx->bytecount_lo, len, &ctx->bytecount_lo)` then `ctx->bytecount_hi++` (C 172-173). Rust uses `overflowing_add` and `wrapping_add(1)` on `u64` (Rust 520-524). Equivalent carry semantics for unsigned 64-bit counters.
- **Partial buffering/block dispatch:** `partial = bytecount_lo % SHA512_BLOCK_SIZE`; when `partial + len >= BLOCK_SIZE` it completes a partial block if present, compresses buffer once, processes `nblocks = len / BLOCK_SIZE` whole blocks from input, updates `data/len`, resets `partial = 0`; remaining tail bytes copied into buffer (C 170-198 / Rust 516-545). Control flow and pointer advancement match.
- **Zero-length input:** Both paths add 0 with no carry, skip block processing when insufficient data, and skip tail copy when `len == 0` (C 172-198 / Rust 520-545).
- **Padding/length encoding/endian:** Final computes bit counts as `hi = (bytecount_hi << 3) | (bytecount_lo >> 61)`, `lo = bytecount_lo << 3`; appends `0x80`, pads to 112-byte boundary with conditional extra block, zero-fills, stores 16-byte big-endian bit length at offsets 112/120, compresses final block (C 203-221 / Rust 554-597). Rust uses `put_unaligned_be64` for length stores; C uses `cpu_to_be64` through a typed pointer. Same encoded bytes; Rust avoids alignment assumptions.
- **Digest truncation/output:** Final emits `digest_size/8` big-endian state words via `put_unaligned_be64` (C 223-224 / Rust 599-603). SHA-384 passes 48 bytes, SHA-512 passes 64 bytes (C 227-239 / Rust 607-625).
- **Zeroization:** `sha384_final`/`sha512_final` zeroize the full context with `memzero_explicit` after finalization (C 230, 237 / Rust 611, 621). `__sha512_final` itself does not zeroize in either version, consistent with C structure.
- **Exports/entry points:** Exported symbols match the C set: `sha384_init`, `sha512_init`, `__sha512_update`, `sha384_final`, `sha512_final`, `sha384`, `sha512` (C EXPORT_SYMBOL_GPL lines / Rust `export_c_symbol_gpl!` calls).

## Scope/uncertainty notes
- **Documented generic-only architecture/performance scope:** No such deviation is evidenced in this excerpt. No performance claim is made/verified.
- **Uncertainty (not a finding):** Cannot verify from this excerpt: type/layout definitions (`Sha512CtxInner`, `Sha384Ctx`, `Sha512Ctx`), constants (`SHA512_BLOCK_SIZE`, digest sizes), IV contents, `sha512_blocks` contract, `put_unaligned_be64`/`memzero_explicit` semantics, or C header inline wrappers for `sha384_update`/`sha512_update`. The Rust internal `sha384_update`/`sha512_update` helpers are private (not exported) but are only used by the in-module one-shot functions; no missing exported symbol is evidenced against the shown C.

**Verdict: ACCEPT (scoped region, source-level).**
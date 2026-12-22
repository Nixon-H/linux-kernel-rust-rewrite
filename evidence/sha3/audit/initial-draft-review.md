## Scope / method (static review only)
Compared Rust artifact line-by-line against the provided upstream `lib/crypto/sha3.c` and `include/crypto/sha3.h`. No compilation, execution, or KUnit runtime was performed. Architecture-acceleration hooks and module init/FIPS self-test omission are treated as documented generic-only scope limitations (not output-correctness defects), per instructions.

## ABI / layout / constants
- **PASS (no finding).** Sizes/constants match header/C: SHA3-224/256/384/512 digest/block sizes (28/144, 32/136, 48/104, 64/72), SHAKE128/256 blocks (168/136), state size 200, 24 rounds (Rust `const` block; C macros/`SHA3_KECCAK_ROUNDS`).
- **PASS.** `#[repr(C)]` layouts match C: `Sha3State` union (`words: [u64;25]`, `bytes: [u8;200]`, `native_words: [u64;25]`) mirrors `struct sha3_state`; `Sha3CtxInternal` field order/types (`state`, `digest_size`, `block_size`, `absorb_offset`, `squeeze_offset` as `u8`) mirror `struct __sha3_ctx`; wrappers `Sha3Ctx`/`ShakeCtx` match. LE/native union semantics are preserved by explicit `from_le/to_le` conversions.

## Keccak-f core (round constants / rotations / indexing / ordering)
- **PASS.** Round constants table `SHA3_KECCAKF_RNDC` matches C's 24 constants exactly.
- **PASS.** `sha3_keccakf_one_round_generic_body` matches C `sha3_keccakf_one_round_generic` line-for-line in effect:
  - Theta column parities and `t[0..4] = bc[(i+4)%5] ^ rol64(bc[(i+1)%5],1)` match.
  - Rho/Pi permutation indices and rotations match exactly (including `tt = st[1]`, final `st[10] = rol64(tt ^ t[1], 1)`).
  - Chi uses `(!st[x]) & st[y]` with identical 5-lane groupings and XOR-back order.
  - Iota applies `st[0] ^= SHA3_KECCAKF_RNDC[round]`.
- **PASS.** `sha3_keccakf_generic` performs LE->native word conversion into `native_words`, 24 rounds, native->LE writeback to `words`, matching C's temporary-endian conversion contract (no-op on LE).

## Absorption / update / incremental behavior
- **PASS.** `sha3_absorb_blocks_generic` matches C: do/while nonzero-`nblocks` loop, XORs each 8-byte lane into state (`get_unaligned_le64` + LE-domain XOR), permutes after each full block, advances by `block_size`. The Rust XOR form (`to_le(from_le(words[idx]) ^ w)`) is semantically equivalent to C's `__le64` lane XOR.
- **PASS.** `__sha3_update` control flow matches C:
  - Computes `block_size`/`absorb_offset`, handles partial buffered completion (`absorb_offset != 0 && absorb_offset + len >= block_size`) with `crypto_xor`, advances input, permutes, resets offset.
  - Processes full blocks via `sha3_absorb_blocks` by `nblocks = len / block_size`.
  - XORs tail remainder and updates `absorb_offset`.
  - C-visible behavior for valid use (including incremental/chunked equivalence) is preserved.
- **MINOR (diagnostic divergence, not output corruption).** C emits `WARN_ON_ONCE(absorb_offset >= block_size)` when squeezing has already begun; Rust only comments and takes an empty branch (`if absorb_offset >= block_size { /* preserve control flow shape */ }`). Since C only warns and continues, state/output semantics remain the same, but misuse diagnostics are lost.

## Finalization / SHAKE squeeze / padding-domain separation
- **PASS.** `sha3_final` matches C exactly: appends SHA-3 domain/pad bits `state.bytes[absorb_offset] ^= 0x06; state.bytes[block_size-1] ^= 0x80;` (correct same-byte double-XOR case when offset is last byte), permutes, copies `digest_size` bytes, then zeroizes the full `Sha3Ctx`.
- **PASS.** `shake_squeeze` matches C: on first squeeze (`absorb_offset < block_size`) applies SHAKE padding `0x1f` and final `0x80`, marks absorbing finished (`absorb_offset = block_size`), sets `squeeze_offset = block_size` to force permutation before first copy; then streams output in block-sized chunks, permuting when `squeeze_offset == block_size`. Supports split/continued squeezes with identical state progression.

## Export surface / hidden dependencies / zeroization
- **PASS.** Exported GPL C symbols match upstream: `__sha3_update`, `sha3_final`, `shake_squeeze`, `sha3_224`, `sha3_256`, `sha3_384`, `sha3_512`, `shake128`, `shake256`.
- **PASS.** One-shot SHA3 functions follow generic C path (`init -> update -> final`); omission of `sha3_*_arch()` hooks is an explicit documented generic-only limitation (accepted by prompt).
- **PASS.** Header-inline init/update/zeroize helpers are represented as internal Rust helpers with matching semantics; no extra public C ABI is claimed.
- **PASS.** Hidden C helpers are replaced with behaviorally equivalent local implementations: `crypto_xor` (byte XOR), unaligned LE64 load, LE/native conversion, `rol64` via `rotate_left`, `memcpy` via `copy_nonoverlapping`, explicit zeroization via volatile byte writes (`memzero_explicit_bytes`). No unchecked semantic gap identified in visible use.

## KUnit oracle quality
- **PASS (basic).** Tests include real NIST vectors: SHA3-256("", "abc"), SHA3-512(""), SHAKE128("", 16 bytes).
- **PASS (incremental/XOF equivalence).** Includes chunked SHA3-256 update equivalence (crosses block boundaries) and SHAKE256 incremental + split-squeeze equivalence.
- **MINOR (coverage gap).** No SHA3-224/384 or SHAKE256 fixed known-answer vectors, no explicit padding boundary cases (exact full block / `absorb_offset == block_size-1`), and no invalid-use diagnostic case. Existing oracles are good smoke checks but not exhaustive.

## Verdict
**ACCEPT**

No BLOCKER/MAJOR correctness, ABI/layout, endianness/indexing, padding/domain-separation, absorption/squeeze, or export-surface defects found in the generic software path. Remaining issues are minor (missing WARN_ON_ONCE diagnostic; limited KUnit oracle breadth) under the stated scope.
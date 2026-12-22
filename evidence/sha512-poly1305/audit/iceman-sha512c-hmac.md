## Scope
HMAC key preparation/init/final/one-shot logic (C lines 253-408 vs Rust lines 658-963). Checked: long/short key handling, IV selection, derived-key XOR sequence, ipad/opad compression, state copy/init, inner-final padding into `buf`, outer compression/output, zeroization, aliasing-sensitive pointer use, exports, and length arithmetic.

## Findings

No concrete output-correctness defects identified in the provided region.

### Evidence-backed observations (non-defect)
- **Long/short key behavior matches C.** C hashes keys longer than `SHA512_BLOCK_SIZE` with `sha384`/`sha512` selected by IV pointer identity, else `memcpy`s `raw_key_len` bytes into a zeroed buffer (C:253-274). Rust uses the same threshold and `core::ptr::eq` IV test, hashes into `derived_key.b`, else copies when `raw_key_len != 0` (Rust:673-689). The extra `raw_key_len != 0` guard is a behavioral micro-difference but not an output-correctness defect because `derived_key.b` is already zero-initialized.
- **Pad/XOR/block-compression sequence matches C.** Both compute `ipad = REPEAT_BYTE(0x36)` over word count `SHA512_BLOCK_SIZE / sizeof(unsigned long)`, XOR into derived key, set `*istate = *iv`, compress one block; then XOR `REPEAT_BYTE(0x5c ^ 0x36)`, set `*ostate = *iv`, compress one block (C:276-289; Rust:691-711). This preserves endian-independent wordwise pad generation assuming `repeat_byte`/`c_ulong` match C.
- **Init/final/one-shot control flow matches C.** `__hmac_sha512_init` copies istate into ctx and copies ostate (C:311-318; Rust:758-766). `*_init_usingrawkey` prepares into `sha_ctx.state`/`ostate` and sets bytecount to one block, hi to 0 (C:320-344; Rust:768-814). Final writes inner digest into `sha_ctx.buf`, zero-fills tail, sets `0x80`, stores BE32 bit-length at `SHA512_BLOCK_SIZE-4`, compresses outer block, emits BE64 digest words in 8-byte steps, then zeroizes full ctx (C:346-372; Rust:816-857). Wrappers/one-shot functions use the expected digest sizes and export all C-visible entry points (C:374-408; Rust:859-963).
- **Aliasing/zeroization handling is consistent with C intent.** Rust uses `addr_of_mut!` for `sha_ctx` access and separate mutable access to `ostate`/`buf` fields (distinct fields), then `memzero_explicit` for derived key and final ctx (Rust:823-856, 713-716).

## Uncertainty / not verifiable from excerpt
- **`DerivedKey` layout is not shown.** Correctness depends on it being a C-compatible overlapping union (or equivalent) exposing `b[SHA512_BLOCK_SIZE]` and `w[SHA512_BLOCK_SIZE / sizeof(c_ulong)]` over the same storage, with no padding affecting XOR/zeroization coverage. The excerpt only shows usage (Rust:669-716).
- Not verified here: definitions/semantics of `repeat_byte`, `memzero_explicit`, `put_unaligned_be32/be64`, `sha512_blocks`, `__sha512_init/__sha512_final/__sha512_update`, `sha384/sha512`, struct layouts/field offsets, constant values, and export macro ABI behavior.

## Verdict
**ACCEPT (scoped region, based on visible evidence).** No concrete output-correctness mismatch found in the shown HMAC key/init/final/one-shot logic; acceptance is conditional on the unverified type/layout/helper assumptions noted above.
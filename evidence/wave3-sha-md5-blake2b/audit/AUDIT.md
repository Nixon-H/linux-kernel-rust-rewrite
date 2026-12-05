# Independent audit adjudication — Wave 3

Model: `stealth/tinsel-alpha` via OpenRouter, adversarial review of the four final
sources. Static review only; it did not build or run the code. Every claim below was
checked against this tree's headers or C source.

## Accepted and fixed

- **SHA-1, MD5, SHA-256 zero-block helpers.** The Tinsel reports noted that the Rust
  block loops process one block when `nblocks == 0`, whereas the C `while (nblocks--)`
  is a no-op. This is a real latent semantic deviation. Guards were added to
  `sha1_blocks_generic`, `md5_blocks` and `sha256_blocks`, and the kernel was rebuilt
  (#96) and re-run under QEMU; all four suites still pass.

## Rejected with header evidence

### BLAKE2b ("Critical": u8 init validation / -EINVAL / stack overflow)

`include/crypto/blake2b.h` in this tree declares `static inline void
blake2b_init(ctx, outlen)`, `static inline void blake2b_init_key(...)` and
`static inline void blake2b(...)`: all return `void`, and validation is a
`WARN_ON(IS_ENABLED(DEBUG) && ...)` only. There is no `-EINVAL` return. The Rust
`blake2b_init`/`blake2b()` helpers are private (not exported), so no C caller can
reach them; the public exports remain `blake2b_update`/`blake2b_final`. The claimed
C-callable overflow path does not exist.

### SHA-1 / SHA-256 ("High": `usize` vs `unsigned int` lengths)

This tree's headers declare every length as `size_t`:
`sha1_update(..., size_t len)`, `sha1(..., size_t len)`,
`__sha256_update(..., size_t len)`, `sha256(..., size_t len)`,
`hmac_*_preparekey(..., size_t raw_key_len)`, and so on. `usize` is the correct
mapping; the audit compared against a different kernel version.

### MD5 ("Medium": alignment of `md5_block_state`/`hmac_md5_key`)

`include/crypto/md5.h` defines `struct md5_block_state { u32 h[4]; }` with natural
alignment 4, and `struct hmac_md5_key` contains two of them, so its alignment is 4.
Only `struct md5_ctx` is 8-aligned, because of its `u64 bytecount` (the `buf`
attribute is redundant). The Rust `Md5BlockState`/`HmacMd5Key` alignment 4 and
`Md5Ctx` alignment 8 match exactly.

### SHA-256 ("Critical/High": HMAC key and context layout)

`include/crypto/sha2.h` defines:

```c
struct __hmac_sha256_key {
	struct sha256_block_state istate;
	struct sha256_block_state ostate;
};
struct __hmac_sha256_ctx {
	struct __sha256_ctx sha_ctx;      /* state[8] + count + buf[64] */
	struct sha256_block_state ostate; /* 32 bytes */
};
```

This is exactly the Rust `HmacSha256KeyInner` (two 32-byte block states) and
`HmacSha256CtxInner` (104-byte context + 32-byte block state = 136). The audit
claimed two full 104-byte `sha256_state` fields, which is not this header.

### SHA-256 export license

`lib/crypto/sha256.c` exports `sha224_init` and `sha256_init` with
`EXPORT_SYMBOL_GPL`, so the Rust `export_c_symbol_gpl!` calls are correct. The audit
claimed `EXPORT_SYMBOL`; that is wrong for this tree.

### SHA-256 context `buf` initialization

The C `__sha256_init_internal` path sets the state and bytecount only; it does not
zero `buf` either. The Rust port matches that behavior.

## Accepted as documented scope, not defects

- Architecture dispatch: all four ports always use the generic compression paths.
  `CONFIG_CRYPTO_LIB_SHA1_ARCH`/`SHA256_ARCH`/`BLAKE2B_ARCH` acceleration is not
  wired. This is recorded in `EVIDENCE.md` and the checkpoint; no performance parity
  is claimed.
- `blake2b_update`'s `(inlen + 127) / 128` mirrors the C `DIV_ROUND_UP` overflow
  behavior for impossible near-`SIZE_MAX` inputs.

## Residual risk

Model review is not proof. The binding evidence is the warning-free build, the four
KUnit suites, the export matrix and the exact reconstruction; constant-time behavior
and arch-accelerated paths remain unverified.

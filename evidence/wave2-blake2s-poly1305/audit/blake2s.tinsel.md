**Defect 1 — Critical — lines 49-50, struct lines 44-51, import line 11: `buflen`/`outlen` ABI/layout mismatch**

- Rust: `buflen: c_uint`, `outlen: c_uint` — offsets 112 and 116, `size_of::<blake2s_ctx>() == 120`.
- Upstream C `struct blake2s_ctx` in `include/crypto/blake2s.h` / RFC 7693 reference: `u8 buflen; u8 outlen;` — offsets 112 and 113, tail padding to alignment 4, `sizeof == 116`. Field order `h[8], t[2], f[2], buf[64]` otherwise matches.

Consequences for a C-allocated context, the upstream usage:

- `__blake2s_init` writes `outlen` as `u32` at offset 116, line 200, and `buflen` as `u32` at offset 112, lines 199 and 215: out-of-bounds write past the 116-byte C object and overwrite of C `outlen`/padding.
- `blake2s_update` reads/writes `buflen` as `u32` at lines 261, 273, 294, 296, incorporating/corrupting C `outlen` and padding.
- `blake2s_final` reads `buflen` at line 317 and `outlen` at line 342 as `u32`, copies the resulting garbage `outlen` at line 345, and `memzero_explicit_u8(..., size_of::<blake2s_ctx>())` at line 351 writes 120 bytes over a 116-byte C allocation.

This is memory corruption and incorrect hash state for C/Rust interop. No other concrete defect was found by inspection in the focused keyed-init staging, update fill/block branches, final padding, counter/finalization flags, little-endian loads/stores, or exports.

**KUnit values — inspection only, no build or run performed:**

By manual trace, the algorithm as written computes both stated values for a Rust-allocated context, as used by the in-file tests and the `blake2s()` oneshot: keyed-empty is one last block with the zero-padded key block, counter increment 64, `f[0] = 0xFFFF_FFFF`; keyed 64-byte input is the key block compressed first with increment 64, then the message block as last with increment 64. That internal consistency does not cure Defect 1 for C-allocated contexts.
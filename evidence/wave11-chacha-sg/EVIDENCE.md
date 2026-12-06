# Wave-11 evidence — chacha20poly1305 sg_inplace KUnit vectors

## Scope

Adds four KUnit tests to the already-verified Rust `lib/crypto/chacha20poly1305.c`
migration (verified file 131). The implementation is unchanged; the gap closed is
the previously recorded "scatterlist in-place paths are compile/export verified
only" limitation.

New tests:

1. `sg_inplace_matches_linear` — encrypts 58 bytes through
   `chacha20poly1305_encrypt_sg_inplace()` using `sg_init_one()` and compares the
   full ciphertext+tag byte-for-byte with `chacha20poly1305_encrypt()`.
2. `sg_inplace_round_trip` — sg encrypt then sg decrypt of 30 bytes recovers the
   plaintext.
3. `sg_inplace_tampered_tag_rejected` — flips one tag byte and checks that sg
   decrypt returns `false`.
4. `sg_inplace_empty_plaintext_matches_linear` — `src_len == 0` forces the
   `sg_copy_buffer()` tag-placement fallback branch; the tag must equal the
   linear-path tag for an empty message.

The tests allocate buffers with `__kmalloc_noprof(GFP_KERNEL)` and describe them
with `sg_init_one()`, so the sg iterator sees a real scatterlist over slab memory.

## Artifact identity

| Artifact | SHA256 |
| --- | --- |
| `kernel-rust/lib/crypto/chacha20poly1305.c.rs` (updated) | `8e2ea049322b11420ec9104ad2577d9060e5724fad4b7a158a46ef3ed2b774ff` |
| tested `lib/crypto/chacha20poly1305_rust.rs` (byte-identical) | `8e2ea049322b11420ec9104ad2577d9060e5724fad4b7a158a46ef3ed2b774ff` |
| `kernel-integration/linux-7.3.7/0125-chacha20poly1305-sg-tests.patch` | `6cbcdd22c952622bc08b24615dbb1c004589f2acce86ee4536eb8feabdf6492b` |

`reconstruction.diff` is zero bytes: applying patch 0125 to the pre-wave file
reproduces the updated file exactly (self-check `patch_rc 0`, `recon OK`).

## Build

- Base kernel `bzImage #114`, `BUILD_EXIT=0`, 0 warnings/errors.
- KASAN kernel `bzImage #2`, sha256
  `11fa963d1e8c2b5b3a9a4aed68f138901a7bcb58c9e6b7f08503c9c0937dd6a6`,
  `BUILD_EXIT=0`, 0 warnings/errors; boot log contains
  `KernelAddressSanitizer initialized (generic)`.

## Runtime / KUnit

Both boots used `kunit.enable=1 kunit.filter_glob=chacha20poly1305_rust`,
`-smp 2`, KVM:

```
# chacha20poly1305_rust: pass:8 fail:0 skip:0 total:8
ok 1 chacha20poly1305_rust
INITRAMFS_TESTS_COMPLETE
```

- Plain kernel: 8/8.
- KASAN kernel: 8/8, `BUG: KASAN` count 0.

The four original vectors (RFC 8439 2.8.2, linear round-trip, linear tamper
rejection, XChaCha round-trip) still pass.

## Not claimed

- Only single-entry scatterlists are exercised (`sg_init_one`). Multi-entry
  tables, tags split across entries, and the `src_len > INT_MAX` guard are not
  covered.
- KCSAN does not instrument Rust in this tree, so no KCSAN claim is made for
  these tests.
- No fuzzing, native consumer (IPsec/WireGuard) test, benchmark or non-x86 run.

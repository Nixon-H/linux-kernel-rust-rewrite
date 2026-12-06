# Wave-6 ChaCha20-Poly1305 AEAD migration evidence

## Scope

- Deleted `lib/crypto/chacha20poly1305.c` and replaced it with
  `lib/crypto/chacha20poly1305_rust.rs`.
- Makefile wiring: `libchacha20poly1305-y += chacha20poly1305_rust.o`.
- Preserved six non-GPL exports: `chacha20poly1305_encrypt`,
  `xchacha20poly1305_encrypt`, `chacha20poly1305_decrypt`,
  `xchacha20poly1305_decrypt`, `chacha20poly1305_encrypt_sg_inplace`,
  `chacha20poly1305_decrypt_sg_inplace`.
- No C fallback or shim. ChaCha rounds are used through the already-migrated Rust
  `chacha_crypt`/`hchacha_block` exports; Poly1305 through the migrated Rust
  `poly1305_init/update/final` with the real 328-byte C context layout.
- The two header inlines `chacha_init`/`chacha20_crypt` and the zeroization helper are
  implemented locally. `page_address(ZERO_PAGE(0))` is replaced by a static 64-byte zero
  buffer (the maximum padding read), and tag comparison is a local constant-time XOR/OR
  loop instead of `crypto_memneq`.

## Artifact identity

| Artifact | SHA256 |
| --- | --- |
| `kernel-rust/lib/crypto/chacha20poly1305.c.rs` | `dec4ff3f8e1e8ab06c66e416825ce40a762992db10d11774f23a64cbe3b99f1c` |
| tested `lib/crypto/chacha20poly1305_rust.rs` (byte-identical) | `dec4ff3f8e1e8ab06c66e416825ce40a762992db10d11774f23a64cbe3b99f1c` |
| `kernel-integration/linux-7.3.7/0120-chacha20poly1305-rust.patch` | `cf57ab3ac48f00a04a6e71a835e49fd51d1822fed6a40d20c4a2383738b55a6f` |

`reconstruction.diff` is zero bytes: patch 0120 reproduces the Rust source and Makefile
exactly and removes the C file.

## Definition corrections made during authoring/gating

1. The first draft's zero-padding buffer was 16 bytes but the code reads 32 bytes for the
   Poly1305 key block and 64 bytes for the scatterlist stream; increased to 64 bytes.
2. The draft's RFC 8439 test built the ChaCha state with counter 1, but the helper itself
   consumes counter 0 for the Poly1305 key and then counter 1 for data. The test now starts
   at counter 0 and the RFC 8439 2.8.2 ciphertext/tag pass exactly.
3. The draft lacked `use kernel::prelude::*` (so `#[kunit_tests]` did not resolve), used
   `sg_miter_next(...) != 0` against a `bool` binding, and passed `usize` where
   `sg_copy_buffer` takes `isize`; all corrected.
4. Missing-doc warnings were removed by keeping the internal ABI structs private and
   documenting the six exported functions; the unused helper was deleted.

## Build

- Kernel 7.3.7, x86_64, ClangBuiltLinux clang 23.1.7, rustc 1.100.1.
- Final build: `BUILD_EXIT=0`, `grep -c "warning:"` = 0; `bzImage` #104.
- `CONFIG_CRYPTO_LIB_CHACHA20POLY1305` is unset in the minimal config, so the object was
  force-linked `obj-y` for the gate; the production patch keeps the composite
  `libchacha20poly1305-y` wiring.

## Runtime / KUnit

QEMU boot at `-smp 2`, KVM, `kunit.enable=1`,
`kunit.filter_glob=chacha20poly1305_rust`:

```
ok 1 rfc8439_2_8_2
ok 2 decrypt_round_trip
ok 3 tampered_tag_rejected
ok 4 xchacha_round_trip
# chacha20poly1305_rust: pass:4 fail:0 skip:0 total:4
ok 1 chacha20poly1305_rust
INITRAMFS_TESTS_COMPLETE
```

- RFC 8439 §2.8.2: full 114-byte ciphertext and `1ae10b59…0691` tag match.
- In-place decrypt round-trip recovers the plaintext.
- A single flipped tag bit makes decrypt return false and leaves the destination unwritten.
- XChaCha20-Poly1305 encrypt/decrypt round-trip.
- The boot log has no Oops/BUG.

## Export matrix

`nm vmlinux` shows `__ksymtab_` and `T` entries for all six symbols; no C
`chacha20poly1305.o` object is linked.

## Not claimed

- No scatterlist KUnit vector for the `*_sg_inplace` paths; they are compile/export
  verified only (the underlying `sg_miter_*` calls are the kernel's own).
- No native IPsec/WireGuard-style consumer stress, no 32-bit/non-x86 build.
- The `CONFIG_CRYPTO_LIB_CHACHA20POLY1305=y/m` composite path was not exercised (forced
  builtin).
- Constant-time properties of the local tag comparison were not measured.

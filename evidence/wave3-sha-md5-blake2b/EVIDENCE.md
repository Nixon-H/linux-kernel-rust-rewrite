# Wave-3 SHA-1, SHA-256, MD5 and BLAKE2b migrations evidence

## Scope

- Deleted `lib/crypto/sha1.c` and replaced it with `lib/crypto/sha1_rust.rs`
  (SHA-1 plus HMAC-SHA1, ten GPL exports).
- Deleted `lib/crypto/sha256.c` and replaced it with `lib/crypto/sha256_rust.rs`
  (SHA-224, SHA-256, HMAC-SHA-224/256, `sha256_finup_2x`, twenty exports).
- Deleted `lib/crypto/md5.c` and replaced it with `lib/crypto/md5_rust.rs`
  (MD5 plus HMAC-MD5, ten GPL exports).
- Deleted `lib/crypto/blake2b.c` and replaced it with `lib/crypto/blake2b_rust.rs`
  (generic BLAKE2b; the two upstream exports `blake2b_update` and `blake2b_final`).
- Makefile wiring: `libsha1-y := sha1_rust.o`, `libsha256-y := sha256_rust.o`,
  `libmd5-y := md5_rust.o`, `libblake2b-y := blake2b_rust.o`.
- No C fallback, wrapper or shim.

## Artifact identity

| Artifact | SHA256 |
| --- | --- |
| `kernel-rust/lib/crypto/sha1.c.rs` | `8e493477fe89d6ab8b4d5ea5733d4a7746a894cfb2f285a4f1e7babe6d76aa0a` |
| tested `lib/crypto/sha1_rust.rs` (byte-identical) | `8e493477fe89d6ab8b4d5ea5733d4a7746a894cfb2f285a4f1e7babe6d76aa0a` |
| `kernel-rust/lib/crypto/sha256.c.rs` | `60ccba4b665cb0dcd379506679ce085ac27f6fdffed1ca819ccef94fffca2c5f` |
| tested `lib/crypto/sha256_rust.rs` (byte-identical) | `60ccba4b665cb0dcd379506679ce085ac27f6fdffed1ca819ccef94fffca2c5f` |
| `kernel-rust/lib/crypto/md5.c.rs` | `d674211f95a3f4e7f8e79ace8fc04207856cf6509aeb010a5f6d90c2ce3978cf` |
| tested `lib/crypto/md5_rust.rs` (byte-identical) | `d674211f95a3f4e7f8e79ace8fc04207856cf6509aeb010a5f6d90c2ce3978cf` |
| `kernel-rust/lib/crypto/blake2b.c.rs` | `69d21832a67ed5a200aca461f79293cb9b1fc6977c7c13677aa0b48e8eee0b2b` |
| tested `lib/crypto/blake2b_rust.rs` (byte-identical) | `69d21832a67ed5a200aca461f79293cb9b1fc6977c7c13677aa0b48e8eee0b2b` |
| `kernel-integration/linux-7.3.7/0117-wave3-sha1-sha256-md5-blake2b-rust.patch` | `b6d036516d8547ace2da6857084f161e3281611043ed903d40cfdaf29a2c5ceb` |

`reconstruction.diff` is zero bytes: patch 0117 applied to the post-0116 Makefile and
the four pristine C files reproduces all four Rust sources and the production Makefile
exactly, and removes all four C files.

## Defects found and corrected during the gate

1. **SHA-256 round target was wrong.** The C `SHA256_ROUND` macro rotates the eight
   working registers and always assigns `t1 + t2` to the *last* argument; the draft
   assigned it to the first (`a`) and left `h` unchanged. Every digest was wrong
   (`sha256("")` began with 0x06 instead of 0xe3). The round now takes `h: &mut u32`,
   writes `*h = t1 + t2`, and all eight calls pass the trailing register mutably.
   A limb-exact Python simulation of the corrected rounds matches `hashlib` for empty,
   `"abc"` and the 56-byte NIST message.
2. **BLAKE2b keyed vector used the wrong input.** The `10ebb677…` constant is the keyed
   digest for an **empty** message, but the test hashed `"abc"`. Split into
   `rfc7693_keyed_empty` (10ebb677…, verified with Python `hashlib`) and
   `rfc7693_keyed_abc` (06bbc3de…, independently verified).
3. **HMAC surface was untested.** Added RFC 2202/4231 known-answer tests for
   HMAC-SHA1, HMAC-MD5, HMAC-SHA256 and HMAC-SHA224.

## Build

- Kernel 7.3.7, x86_64, ClangBuiltLinux clang 23.1.7, rustc 1.100.1 (LLVM 23.1.5),
  bindgen from the project cache.
- Final build after the audit fixes: `BUILD_EXIT=0`, `grep -c "warning:"` = 0; `bzImage` #96.
- `CONFIG_CRYPTO_LIB_SHA256=y` exercises the real composite `libsha256` link.
  `CONFIG_CRYPTO_LIB_SHA1`, `CONFIG_CRYPTO_LIB_MD5` and `CONFIG_CRYPTO_LIB_BLAKE2B`
  are unset in this minimal config, so those three objects were force-linked
  `obj-y` for the gate; the production patch keeps only the composite members.

## Runtime / KUnit

Four separate QEMU boots with the project harness at `-smp 2`, KVM,
`kunit.enable=1` and a per-suite `kunit.filter_glob`, after the zero-block audit
fixes:

```
# rust_sha1: pass:5 fail:0 skip:0 total:5      (qemu-rust_sha1.log)
# md5_rust: pass:11 fail:0 skip:0 total:11     (qemu-md5_rust.log)
# sha256_rust: pass:10 fail:0 skip:0 total:10  (qemu-sha256_rust.log)
# blake2b_rust: pass:5 fail:0 skip:0 total:5   (qemu-blake2b_rust.log)
```

Each boot reached `INITRAMFS_TESTS_COMPLETE` with zero `Oops`/`BUG` lines. A mixed
unfiltered boot is also kept as `qemu-mixed-boot-unrelated-crash.log`: the four
suites passed there too, but another session's `once_rust` concurrent test crashed
in `kthread_stop` afterwards, so the clean per-suite boots are the gate evidence.

- SHA-1: empty, `"abc"`, multi-block, incremental, HMAC-SHA1 RFC 2202.
- MD5: seven RFC 1321 vectors, incremental, HMAC-MD5 RFC 2202 (and HMAC incremental).
- SHA-256/224: empty, `"abc"`, 56-byte NIST, incremental for both, `finup_2x`
  equivalence, HMAC-SHA256 and HMAC-SHA224 RFC 4231.
- BLAKE2b: unkeyed empty/`"abc"`, keyed empty/keyed `"abc"`, incremental.

## Export matrix

`nm vmlinux` contains all upstream exports: SHA-1 10, MD5 10, SHA-256 20
(including `__sha256_update`, `sha256_finup_2x`, `sha256_finup_2x_is_optimized`,
`__hmac_sha256_init`) and BLAKE2b 2. No extra `blake2b_init`/`blake2b` exports are
present. No `sha1.o`, `sha256.o`, `md5.o` or `blake2b.o` C object is linked.

## Independent audit

Tinsel/OpenRouter reviewed all four sources. It found one real latent defect — the
zero-block behavior of the SHA-1/MD5/SHA-256 block helpers — which was fixed with
explicit `nblocks == 0` guards and re-gated (build #96). Its remaining claims were
checked against this tree and rejected: the BLAKE2b header returns `void` and
validates only under `DEBUG`; SHA-1/SHA-256 lengths are `size_t`; MD5 block-state
alignment is 4; the SHA-256 HMAC structs use 32-byte `sha256_block_state` fields; and
`sha224_init`/`sha256_init` are GPL exports. Full adjudication with header quotes is
in `audit/AUDIT.md`.

## Not claimed

- Architecture-specific acceleration is not wired. `CONFIG_CRYPTO_LIB_SHA1_ARCH`
  and `CONFIG_CRYPTO_LIB_SHA256_ARCH` are enabled in this config, but the Rust port
  always uses the generic compression functions; the unused arch objects remain in
  the tree. No performance parity is claimed.
- `CONFIG_CRYPTO_LIB_SHA1/MD5/BLAKE2B=y/m` composite links were not exercised
  (forced builtin links for the gate); only SHA-256 used its real composite path.
- No 32-bit/non-x86 build and no consumer stress (IPsec, dm-integrity, crypto API).
- Constant-time behaviour was not measured.

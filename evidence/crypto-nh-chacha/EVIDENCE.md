# NH and ChaCha block pure-Rust migration evidence

## Scope

- Deleted `lib/crypto/nh.c` and replaced it with `lib/crypto/nh_rust.rs` (NH hash core,
  generic arch hook path, GPL export, module metadata).
- Deleted `lib/crypto/chacha-block-generic.c` and replaced it with
  `lib/crypto/chacha-block-generic_rust.rs` (ChaCha permutation, block function, HChaCha20,
  two plain exports).
- `lib/crypto/Makefile`: `libnh-y := nh_rust.o` and
  `obj-y += chacha-block-generic_rust.o`.
- `rust/bindings/bindings_helper.h`: added `<crypto/nh.h>` and `<crypto/chacha.h>`.
- No C fallback or shim.

## Artifact identity

| Artifact | SHA256 |
| --- | --- |
| `kernel-rust/lib/crypto/nh.c.rs` | `d843068683ce27b00525d4f9d4bbac23e0024e3585cdc5447281cf2183a9d327` |
| tested `lib/crypto/nh_rust.rs` (byte-identical) | `d843068683ce27b00525d4f9d4bbac23e0024e3585cdc5447281cf2183a9d327` |
| `kernel-rust/lib/crypto/chacha-block-generic.c.rs` | `1c14c48276c535a4b7e40de146719fd7ebd92db18e52ee1025d17c7accf7f0ba` |
| tested `lib/crypto/chacha-block-generic_rust.rs` (byte-identical) | `1c14c48276c535a4b7e40de146719fd7ebd92db18e52ee1025d17c7accf7f0ba` |
| `kernel-integration/linux-7.3.7/0110-nh-chacha-block-rust.patch` | `ef127a2cb9915f57d3d44f02da6fb341c9b1e93b5cba41a18bdd5df4c7215d44` |

`reconstruction.diff` is zero bytes.

## Build

- Kernel 7.3.7, x86_64, project LLVM/clang 23.1.7 and project Rust toolchain.
- Final build with the revised min_heap/div64 and these files: `BUILD_EXIT=0`,
  `grep -c "warning:"` = 0.
- Integration corrections during bring-up:
  - NH's compile-time assertion used 280 for `NH_KEY_WORDS`; the upstream header formula is
    268 (256 message words + 12 key words), so the assertion was corrected.
  - NH's `simple_nonzero` oracle wrongly expected passes 1-3 to be zero; they are 12 for the
    chosen key/message.
  - ChaCha's RFC 8439 and zero-key expected arrays contained transcription errors; both were
    replaced with independently computed reference vectors.
  - The HChaCha20 expected array was byte-swapped; it now holds the native `u32` permutation
    words that serialize to the standard `82413b42...` byte vector.
  - ChaCha added the missing `kernel::bindings` import and a once-per-callsite warning for
    invalid round counts; invented module metadata was removed because the upstream file is a
    plain built-in object with no module description/license.
- NH is a composite `libnh.o` member; the test config forced `obj-y += nh_rust.o` for the
  runtime gate, while the final patch switches `libnh-y`. ChaCha block is always built-in
  (`obj-y`), so its real build path was exercised.

## Runtime / KUnit

QEMU boot with the project harness at `-smp 2`:

```
# nh_rust: pass:5 fail:0 skip:0 total:5
# chacha_block_generic_rust: pass:4 fail:0 skip:0 total:4
# min_heap_rust: pass:8 fail:0 skip:0 total:8
# div64_rust: pass:2 fail:0 skip:3 total:5
INITRAMFS_TESTS_COMPLETE
```

- NH: zero vector, all-0xff message, simple nonzero key/message, reference comparison for
  lengths 16/32/64/256/1024, and wrapping-value reference.
- ChaCha: RFC 8439 ChaCha20 block vector (counter 1), zero-key/zero-nonce block, round-count
  difference, and the HChaCha20 vector.

## Export matrix

- `nm vmlinux`: `__ksymtab_nh` (GPL flavour), `__ksymtab_chacha_block_generic` and
  `__ksymtab_hchacha_block_generic` (plain), matching upstream.
- `modules.builtin.modinfo`: NH description/license preserved with module name `nh`; ChaCha
  block correctly has no module metadata.
- No `nh.o` or `chacha-block-generic.o` object is linked into vmlinux (a stale build artifact
  may remain in the output directory from a previous build, but it is not in the link).

## Independent audit

- Tinsel/OpenRouter adversarial audit pending for these two files; findings will be appended
  under `audit/` and resolved before changing verification claims.

## Not claimed

- NH arch-accelerated path (`CONFIG_CRYPTO_LIB_NH_ARCH`) is not implemented; the generic
  `nh_arch()` hook always returns false. Non-x86 and arch-override builds are not verified.
- No crypto API consumer test (Adiantum/ChaCha skcipher) and no performance benchmark.
- No 32-bit build.
- No claim is made about unrelated subsystems.

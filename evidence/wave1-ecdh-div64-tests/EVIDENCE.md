# Wave-1 ECDH helper and div64 test migrations evidence

## Scope

- Deleted `crypto/ecdh_helper.c` and replaced it with `crypto/ecdh_helper_rust.rs`
  (`crypto_ecdh_key_len`, `crypto_ecdh_encode_key`, `crypto_ecdh_decode_key`; GPL exports).
- Deleted `lib/math/test_mul_u64_u64_div_u64.c` and `lib/math/test_div64.c` and replaced them
  with Rust KUnit suites.
- Makefiles: `ecdh_generic-y += ecdh_helper_rust.o`;
  `CONFIG_TEST_MULDIV64` → `test_mul_u64_u64_div_u64_rust.o`;
  `CONFIG_TEST_DIV64` → `test_div64_rust.o`.
- No C fallback or shim.

## Artifact identity

| Artifact | SHA256 |
| --- | --- |
| `kernel-rust/crypto/ecdh_helper.c.rs` | `cd866a2010da651da4cd8c035e616d92bf42b716d9aa42f22313a7e12bc0d5ed` |
| tested `crypto/ecdh_helper_rust.rs` (byte-identical) | `cd866a2010da651da4cd8c035e616d92bf42b716d9aa42f22313a7e12bc0d5ed` |
| `kernel-rust/lib/math/test_mul_u64_u64_div_u64.c.rs` | `00e401d52376a9353550aec2390720226a92a705409880b287cde821388a5c06` |
| tested `lib/math/test_mul_u64_u64_div_u64_rust.rs` (byte-identical) | `00e401d52376a9353550aec2390720226a92a705409880b287cde821388a5c06` |
| `kernel-rust/lib/math/test_div64.c.rs` | `d652a40549f959d25034e67854048f393ed044c75913d578a7f56a5cac8b5b0c` |
| tested `lib/math/test_div64_rust.rs` (byte-identical) | `d652a40549f959d25034e67854048f393ed044c75913d578a7f56a5cac8b5b0c` |
| `kernel-integration/linux-7.3.7/0115-wave1-ecdh-div64-tests-rust.patch` | `e908b3e62456852989dda00420686a6f67ed02c9fed3546bd3fd0cec572b920d` |

`reconstruction.diff` is zero bytes.

## Build

- Kernel 7.3.7, x86_64, project LLVM/clang 23.1.7 and project Rust toolchain.
- Final build: `BUILD_EXIT=0`, `grep -c "warning:"` = 0.
- Kconfig/gate choices:
  - `CONFIG_TEST_MULDIV64=y` and `CONFIG_TEST_DIV64=y` were enabled, so these tests run through
    the real Kconfig selection path.
  - `CONFIG_CRYPTO_ECDH` is invisible in the minimal config (no crypto core), so the ECDH object
    was forced builtin for the gate. The final patch keeps the composite `ecdh_generic-y` line.
  - ECDH has no `module!` because the C file is a composite member with no module metadata.
  - The test arrays and module identities were corrected: test_mul's declared vector count
    (29 → 28, matching C), real module names (`test_mul_u64_u64_div_u64`, `test_div64`),
    plural author fields, and explicit KUnit test signatures.
- Deferred from this wave: `lib/test_hexdump.c` (draft used 32 byte-string literals in a
  16-element `&[u8]` array) and `lib/rbtree_test.c` (1,406-line draft, needs a separate review).

## Runtime / KUnit

QEMU boot with the project harness at `-smp 2`:

```
# ecdh_helper_rust: pass:9 fail:0 skip:0 total:9
# test_mul_u64_u64_div_u64_rust: pass:2 fail:0 skip:0 total:2
ok 39 test_div64_rust
INITRAMFS_TESTS_COMPLETE
```

- ECDH: length, encode and decode round-trips, exact length arithmetic and malformed/truncated
  input rejection.
- test_mul: all 28 upstream vectors for the 64-bit multiply/add/divide path, including overflow.
- test_div64: the upstream dividend/divisor vector matrix for the do_div/div64 variants.

## Export matrix

- `nm vmlinux`: `__ksymtab_crypto_ecdh_key_len`, `__ksymtab_crypto_ecdh_encode_key`,
  `__ksymtab_crypto_ecdh_decode_key` (GPL), matching upstream.
- The two test files export nothing.
- No `ecdh_helper.o`, `test_mul_u64_u64_div_u64.o` or `test_div64.o` C object is linked.

## Independent audit

- Tinsel/OpenRouter adversarial audit pending for these three files; findings will be appended
  under `audit/`.

## Not claimed

- No 32-bit/non-x86 build: the `CONFIG_64BIT=n` variants of the test vectors are not executed.
- No native crypto consumer test for ECDH and no performance benchmark.
- The `CONFIG_CRYPTO_ECDH` Kconfig selection path was not exercised (forced-link gate).
- No claim is made about unrelated subsystems.

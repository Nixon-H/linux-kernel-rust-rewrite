# hash_info and SM3 pure-Rust migration evidence

## Scope

- Deleted `lib/crypto/hash_info.c` and replaced it with `lib/crypto/hash_info_rust.rs`:
  the `hash_algo_name[]` pointer table and `hash_digest_size[]` int table, both GPL exports.
- Deleted `lib/crypto/sm3.c` and replaced it with `lib/crypto/sm3_rust.rs`: SM3
  compression, init/update/final, one-shot `sm3()`, all four GPL exports, composite
  `libsm3` module metadata.
- `lib/crypto/Makefile`: `hash_info_rust.o` under `CONFIG_CRYPTO_HASH_INFO`, and
  `libsm3-y := sm3_rust.o`.
- No C fallback or shim.

## Artifact identity

| Artifact | SHA256 |
| --- | --- |
| `kernel-rust/lib/crypto/hash_info.c.rs` | `627e3a03d1ef3f5e17bbd8e99410521e800470debaed20624a7c87fb9ff03fae` |
| tested `lib/crypto/hash_info_rust.rs` (byte-identical) | `627e3a03d1ef3f5e17bbd8e99410521e800470debaed20624a7c87fb9ff03fae` |
| `kernel-rust/lib/crypto/sm3.c.rs` | `590887362f37551187bb373e49c0f032e0efea89fdde98730e989bc60309cfe6` |
| tested `lib/crypto/sm3_rust.rs` (byte-identical) | `590887362f37551187bb373e49c0f032e0efea89fdde98730e989bc60309cfe6` |
| `kernel-integration/linux-7.3.7/0112-hash-info-sm3-rust.patch` | `f723f0c20c4be6ffdaac3a91e25c21fd36400f0bf5943ca4e7ff67bee594782d` |

`reconstruction.diff` is zero bytes.

## Build

- Kernel 7.3.7, x86_64, project LLVM/clang 23.1.7 and project Rust toolchain.
- Final build: `BUILD_EXIT=0`, `grep -c "warning:"` = 0.
- Integration corrections:
  - hash_info first used Rust `&str`/`&CStr` tables, which are fat pointers and violate the
    C `const char *const []` ABI; final code uses a transparent `Sync` wrapper around
    `[*const c_char; 23]` with `c"..."` pointers, and tests read via `CStr::from_ptr`.
  - hash_info tests were changed to a proper `#[kunit_tests(hash_info_rust)]` suite.
  - SM3's `module!` name was corrected to the composite `libsm3`, invented author metadata
    removed, constants made private, and public struct fields documented.
  - SM3's 56-byte and 128×'a' expected digests were fabricated; independent SM3 reference
    computation produced `639b6cc5…` and `5fd947ef…`, and the tests were corrected.
- Test wiring caveat: `CONFIG_CRYPTO_HASH_INFO` and `CONFIG_CRYPTO_LIB_SM3` are not enabled
  in the minimal test config, so the test tree linked both objects standalone (`obj-y`).
  The final patch switches the real Makefile lines; the composite libsm3 link was not
  runtime-tested.

## Runtime / KUnit

QEMU boot with the project harness at `-smp 2`:

```
# hash_info_rust: pass:3 fail:0 skip:0 total:3
# sm3_rust: pass:4 fail:0 skip:0 total:4
INITRAMFS_TESTS_COMPLETE
```

- hash_info: every name and digest-size entry, plus boundary indices 0 and 22.
- SM3: empty, "abc", the 56-byte GM/T message, and a 128-byte multi-block one-shot vs
  incremental comparison; all against independently computed/known vectors.

## Export matrix

- `nm vmlinux`: `__ksymtab_hash_algo_name`, `__ksymtab_hash_digest_size`,
  `__ksymtab_sm3_init`, `__ksymtab_sm3_update`, `__ksymtab_sm3_final`, `__ksymtab_sm3`;
  all GPL exports, matching upstream.
- `modules.builtin.modinfo`: `libsm3` carries description “SM3 library functions” and
  license “GPL v2”; hash_info adds no module identity (upstream has none).
- No `hash_info.o` or `sm3.o` C object is linked.

## Independent audit

- Tinsel/OpenRouter adversarial audit pending for these two files; findings will be
  appended under `audit/` and resolved before changing verification claims.

## Not claimed

- SM3 arch acceleration (`CONFIG_CRYPTO_LIB_SM3_ARCH`) is not implemented; the generic C
  permutation was ported directly. Non-x86/32-bit builds are not verified.
- No crypto API shash consumer test and no performance benchmark.
- The composite `libsm3` link was not runtime-tested.
- `crypto/dh_helper.c` was drafted but not integrated: MPILIB is not enabled in the test
  configuration, so its MPI-dependent object cannot be link-tested here.
- No claim is made about unrelated subsystems.

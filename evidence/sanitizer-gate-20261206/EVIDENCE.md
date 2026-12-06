# Sanitizer gate evidence — KASAN and KCSAN (2026-12-06)

## Scope

Boot gate for the 13 Rust-migrated crypto/lib files verified in Waves 2-10:
`blake2s`, `poly1305`, `sha1`, `sha256`, `md5`, `blake2b`, `oid_registry`,
`sg_split`, `chacha20poly1305`, `textsearch` core, `ts_kmp`, `ts_bm`, `ts_fsm`.

KASAN and KCSAN cannot be enabled together in this kernel (`menuconfig KCSAN`
depends on `!KASAN`), so two independent kernels were built from the same base
config and gated separately.

## Environment

- Linux 7.3.7, x86_64, ClangBuiltLinux clang 23.1.7, rustc 1.100.1 (LLVM 23.1.5).
- QEMU (`qemu-system-x86_64` from the local bundle), KVM, `-smp 2 -m 2048`.
- One QEMU boot per suite with `kunit.enable=1 kunit.filter_glob=<suite>`;
  the initramfs completion marker `INITRAMFS_TESTS_COMPLETE` ends each boot.
- Build dirs: `/home/ubuntu/zcode-san-build` (KASAN), `/home/ubuntu/zcode-kcsan-build` (KCSAN).
  Both build the shared `zcode-batch1-src` tree at branch state `8b965be`.
- New out-of-tree build dirs need `flex`/`bison` for the kconfig host tools
  (installed on the VM); KASAN additionally required `CONFIG_SYSFS=y`, which is
  unset in the minimal gate config and is a hard KASAN dependency.

## KASAN

| Item | Value |
| --- | --- |
| Config | `CONFIG_KASAN=y`, `CONFIG_KASAN_GENERIC=y`, `CONFIG_KASAN_INLINE=y`, `CONFIG_SYSFS=y`, `CONFIG_RUST=y`, `CONFIG_KUNIT=y` |
| Build | `bzImage #1`, sha256 `eb7b6b2c1ba94d8cc2ff3136757da6ac35efb18120c9051a859d75d8930cb65c` |
| Build log | `kasan-build.log.gz`, 0 `warning:`, 0 `error:` |
| Runtime marker | `KernelAddressSanitizer initialized (generic)` |
| Instrumentation | vmlinux has 60 `__asan_store` references; `lib/textsearch_rust.o` has 14 ASan symbol references, so Rust objects are instrumented (`RUSTFLAGS_KASAN` is exported by `scripts/Makefile.kasan`) |

Suite results (one boot each, no retries):

| Suite | Result | KASAN reports |
| --- | --- | --- |
| `blake2s_rust` | pass 6 / fail 0 | 0 |
| `poly1305_rust` | pass 3 / fail 0 | 0 |
| `rust_sha1` | pass 5 / fail 0 | 0 |
| `sha256_rust` | pass 10 / fail 0 | 0 |
| `md5_rust` | pass 11 / fail 0 | 0 |
| `blake2b_rust` | pass 5 / fail 0 | 0 |
| `rust_oid_registry` | pass 3 / fail 0 | 0 |
| `sg_split` | pass 2 / fail 0 | 0 |
| `chacha20poly1305_rust` | pass 4 / fail 0 | 0 |
| `textsearch_rust` | pass 4 / fail 0 | 0 |
| `ts_kmp_rust` | pass 2 / fail 0 | 0 |
| `ts_bm_rust` | pass 2 / fail 0 | 0 |
| `ts_fsm_rust` | pass 2 / fail 0 | 0 |

Total: 59/59 tests, 0 KASAN reports, 13/13 boots reached the completion marker.

## KCSAN

| Item | Value |
| --- | --- |
| Config | `CONFIG_KCSAN=y`, `CONFIG_KCSAN_SELFTEST=y`, `CONFIG_KCSAN_EARLY_ENABLE=y`, `CONFIG_RUST=y`, `CONFIG_KUNIT=y` |
| Build | `bzImage #1`, sha256 `5d6abd0f3967ffeabcbc2ea70034b70e51e39f66099ca5da6fce02b258e7ff65` |
| Build log | `kcsan-build.log.gz`, 0 `warning:`, 0 `error:` |
| Runtime marker | `kcsan: enabled early`; `kcsan: selftest: 3/3 tests passed` |
| Instrumentation | C objects are instrumented (`lib/string.o`: 8 TSan/KCSan symbol references; vmlinux contains `__kcsan_check_access` and `__tsan_read*`) |

Suite results: the same 13 suites, 59/59 tests passing, 0 `KCSAN: data-race`
reports. Ten suites completed in the first gate run; the VM suspended during the
run, and `ts_kmp_rust`, `ts_bm_rust` and `ts_fsm_rust` were re-run after resume
with the same build and config (all 2/2).

## Honest coverage limits

- **KCSAN does not instrument Rust code in this tree.** `scripts/Makefile.kcsan`
  exports only `CFLAGS_KCSAN`; there is no `RUSTFLAGS_KCSAN`. Rust objects show 0
  TSan/KCSan references. The KCSAN result therefore covers the C kernel and the
  C/Rust boundary, not Rust memory accesses. KASAN does cover Rust.
- The gate runs KUnit vectors only; it does not stress or fuzz the interfaces.
- No UBSAN, KFENCE, lockdep, KMEMLEAK, sparse, smatch or Coccinelle run is part
  of this evidence.
- No 32-bit or non-x86 boot; `sg_inplace` AEAD and native consumer tests remain
  uncovered.
- KUnit filter boots avoid the unrelated foreign `once_rust` crash present in
  the shared tree; that crash is not part of these 13 suites.
- The build tree is the shared, intentionally dirty test tree, not a clean
  upstream checkout.

## Artifact hashes

```
eb7b6b2c1ba94d8cc2ff3136757da6ac35efb18120c9051a859d75d8930cb65c  zcode-san-build/arch/x86/boot/bzImage
5d6abd0f3967ffeabcbc2ea70034b70e51e39f66099ca5da6fce02b258e7ff65  zcode-kcsan-build/arch/x86/boot/bzImage
1ef2a2935019da5ed86ea29fc543339540a5819fe343c78f21fbdc9024fd4c95  kasan-build.log.gz
71c76cdd2ee939f8848e1f17727c2e86da806c3721ae712a625752a4667dd8ec  kasan-config-snippet.txt
1f80fdb2839216ed13ccfb5ce844545c1182a6b66bc87f64dba74a33d16902c9  kasan-suite-logs.tar.gz
76f652336229e2eeb4816be3879f72f4d38f00318653437bca52b78e517a2ea7  kcsan-build.log.gz
adf67d9bfc36f904d742ff451f9a353fe5a3cf04a356d902d005c3273c7c5000  kcsan-config-snippet.txt
61aaed7683315330302a43558aac497aeb47e6aef2c52eeee5832798918f2f7f  kcsan-suite-logs.tar.gz
```

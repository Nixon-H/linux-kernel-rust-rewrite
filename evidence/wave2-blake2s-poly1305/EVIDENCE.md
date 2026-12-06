# Wave-2 BLAKE2s and Poly1305 migrations evidence

## Scope

- Deleted `lib/crypto/blake2s.c` and replaced it with `lib/crypto/blake2s_rust.rs`
  (`blake2s`, `blake2s_init`, `blake2s_init_key`, `blake2s_update`, `blake2s_final`).
- Deleted `lib/crypto/poly1305.c` and replaced it with `lib/crypto/poly1305_rust.rs`
  (`poly1305_init`, `poly1305_update`, `poly1305_final`).
- Makefile wiring: `obj-y += blake2s_rust.o`; `libpoly1305-y := poly1305_rust.o`.
- No C fallback, wrapper or shim. The generic software paths are implemented in Rust.

## Artifact identity

| Artifact | SHA256 |
| --- | --- |
| `kernel-rust/lib/crypto/blake2s.c.rs` | `e74fe78a4f7420bdd700b35ebb5527dbbc9f86f03b2aa8e1891e111beaa7fdeb` |
| tested `lib/crypto/blake2s_rust.rs` (byte-identical) | `e74fe78a4f7420bdd700b35ebb5527dbbc9f86f03b2aa8e1891e111beaa7fdeb` |
| `kernel-rust/lib/crypto/poly1305.c.rs` | `0e16204bdf0f93ff9352c51debd50dc1bd18806160be5a1e634eb6ce5c790c0f` |
| tested `lib/crypto/poly1305_rust.rs` (byte-identical) | `0e16204bdf0f93ff9352c51debd50dc1bd18806160be5a1e634eb6ce5c790c0f` |
| `kernel-integration/linux-7.3.7/0116-wave2-blake2s-poly1305-rust.patch` | `2b94b0ad355d5a9d503981c3d534a5545d905fd92c765f1b7c0c9f3022e67174` |

`reconstruction.diff` is zero bytes: applying patch 0116 to the pristine base files
reproduces both Rust sources and the Makefile exactly, and removes both C files.

## Defects found and corrected during the gate

1. **BLAKE2s test constant was wrong, not the implementation.** The first gate run
   produced `left: 137` (0x89) against `right: 72` (0x48). `0x89` is the first byte of
   the correct keyed digest for the 64-byte input used by the test. The old constant
   `48a8997d…` is the keyed digest for an **empty** input. Independently verified with
   Python `hashlib.blake2s`:
   - key `00..1f`, empty input -> `48a8997d…2c49`
   - key `00..1f`, input `00..3f` -> `8975b057…4ed4`
   The test was split into `test_keyed_empty_rfc_vector` and
   `test_keyed_block_vector`; the keyed-init code remains the upstream-equivalent
   direct buffer staging (zero-padded key block, `buflen = 64`).
2. **Poly1305 r3 clamp mask typo.** `state.r[3]` was masked with `0x003f_03ff`; the
   upstream/donna mask is `0x3f03fff` (`0x03f0_3fff`), which preserves r bits 100..103.
   A limb-exact Python simulation reproduced the wrong tag with the old mask and the
   exact RFC 7539 tag `a8061dc1305136c6c22b8baf0c0127a9` after the fix. Confirmed
   against upstream `lib/crypto/poly1305-donna32.c:21`.

## Build

- Kernel 7.3.7, x86_64, ClangBuiltLinux clang 23.1.7, rustc 1.100.1 (LLVM 23.1.5),
  bindgen from the project cache.
- The shared build config had lost `CONFIG_RUST` (an `olddefconfig` had run without
  the Rust toolchain on `PATH`), which left unconditional `*_rust.o` objects linking
  without the kernel crate. The gate was rebuilt after `make rustavailable` reported
  "Rust is available!" and `CONFIG_RUST=y` / `CONFIG_RUST_IS_AVAILABLE=y` were restored.
- Final build: `BUILD_EXIT=0`, `grep -c "warning:"` = 0; `bzImage` #102.
- The tested tree also carries a `obj-y += poly1305_rust.o` forced-link line because
  `CONFIG_CRYPTO_LIB_POLY1305` is unset in this minimal config; the production patch
  keeps only the composite `libpoly1305-y := poly1305_rust.o` wiring.

## ABI correction (C-layout compatibility)

Starting the `chacha20poly1305.c` port exposed that the first Poly1305 port used a
simplified context (`s, state{h,r}, buf, buflen`, 80 bytes). The real
`include/crypto/poly1305.h` layout is `buf[16], unsigned int buflen, u32 s[4],
struct poly1305_block_state state`, where the block state is a 24-byte `h` union plus
a 264-byte key union (`CONFIG_CRYPTO_LIB_POLY1305_RSIZE=11`): total 328 bytes, state
at offset 40. The Rust structs now mirror that layout exactly, with compile-time
`size_of == 328` and `offset_of(state) == 40` assertions, and the compression code
reads/writes the `core_r.key.r` limbs where the C generic implementation does.
Rebuilt (#102) and re-gated: `poly1305_rust` 3/3 with `INITRAMFS_TESTS_COMPLETE`.
The earlier KUnit pass was real for the algorithm but had not exercised C layout
interoperability; this corrects that gap.

## Independent ABI audit

Tinsel re-reviewed the corrected 328-byte context against the stated C layout and
reported "no concrete defects found in the scoped checks", independently recomputing
every struct/union size and offset, the `core_r.key.r` limb path, init/update/final
field use, zeroization scope and the RFC 7539 vector. Raw output is in
`audit/poly1305-abi.tinsel.md`.

## Runtime / KUnit

QEMU boot with the project harness at `-smp 2`, KVM, `kunit.enable=1`:

```
# blake2s_rust: pass:6 fail:0 skip:0 total:6
# poly1305_rust: pass:3 fail:0 skip:0 total:3
INITRAMFS_TESTS_COMPLETE
```

- BLAKE2s: empty, `"abc"`, keyed empty, keyed 64-byte block, incremental and keyed
  incremental equals one-shot.
- Poly1305: RFC 7539 vector, byte-at-a-time equals one-shot, chunked equals one-shot.
- The boot log has zero `not ok` lines and no `Oops`/`BUG`/`WARNING`/`panic`. The
  initramfs still attempts to `insmod` a few stale test modules (polynomial duplicate
  symbol, objpool/interval_tree/rbtree/kstrtox), which is pre-existing harness noise
  unrelated to these two files.

## Export matrix

`nm vmlinux` shows `__ksymtab_blake2s`, `__ksymtab_blake2s_init`,
`__ksymtab_blake2s_init_key`, `__ksymtab_blake2s_update`,
`__ksymtab_blake2s_final`, `__ksymtab_poly1305_init`, `__ksymtab_poly1305_update`
and `__ksymtab_poly1305_final`, matching upstream. No `blake2s.o` or `poly1305.o`
C object is linked.

## Independent audit

Tinsel/OpenRouter (`stealth/tinsel-alpha`) reviewed both final sources with an
adversarial prompt:

- Poly1305: no concrete defects found.
- BLAKE2s: one claimed critical ABI mismatch (`buflen`/`outlen` as `u8` upstream).
  Rejected: this kernel's `include/crypto/blake2s.h:34-42` uses `unsigned int` for
  both fields, exactly matching the Rust `c_uint` layout (size 120). The audit used
  the userspace/RFC struct. See `audit/AUDIT.md` for the header quote and reasoning.
  No other defect was reported; the auditor's manual trace confirms both keyed
  digests.

## Not claimed

- Architecture-specific acceleration is not wired: with
  `CONFIG_CRYPTO_LIB_BLAKE2S_ARCH=y` the upstream C dispatches to x86/arm compressed
  blocks, while this Rust port always uses the generic compression function. The
  unused arch assembly objects remain in the tree. No performance parity is claimed.
- `CONFIG_CRYPTO_LIB_POLY1305=y/m` composite linking was not exercised; the gate used
  a forced builtin link.
- No 32-bit/non-x86 build; no native `/dev/random`, PTP or IPsec consumer stress test;
  constant-time properties were not measured.
- No claim is made about unrelated subsystems or about the dirty shared tree beyond
  the two files above.

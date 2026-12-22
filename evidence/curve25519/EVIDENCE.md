# Curve25519 migration evidence

## Scope and claims

Migrated implementation rows:

- `lib/crypto/curve25519.c` -> `kernel-rust/lib/crypto/curve25519.c.rs`
- `lib/crypto/curve25519-hacl64.c` -> `kernel-rust/lib/crypto/curve25519-hacl64.c.rs`

Claimed scope is narrow and explicit: the generic software Curve25519 wrapper and HACL64 backend in the x86-64 Linux 7.3.7 built-in configuration. The validated configuration has `CONFIG_ARCH_SUPPORTS_INT128=y`, `CONFIG_CRYPTO_LIB_CURVE25519=y`, `CONFIG_CRYPTO_LIB_CURVE25519_ARCH=y`, `CONFIG_CRYPTO_LIB_CURVE25519_GENERIC=y`, `CONFIG_CRYPTO_LIB_CURVE25519_KUNIT_TEST=y`, `CONFIG_RUST=y`, and `CONFIG_KUNIT=y`.

This is **not** a claim of architecture-acceleration or performance parity. The following remain outside the accepted scope: the x86 BMI2/ADX Ever64 inline-assembly fast path in `lib/crypto/x86/curve25519.h`, other architecture dispatch, module init/exit and metadata behavior, non-x86 builds/runtime, broad consumer stress, sanitizers/fault injection, randomized differential testing, and controlled performance validation. Those inventory rows remain `NOT_STARTED`. The validation host does report `bmi2` and `adx`, so this acceleration exclusion is material rather than hypothetical.

## Implementation identity

Canonical artifact hashes:

- `kernel-rust/lib/crypto/curve25519.c.rs`: `d2b416ac3ac1a4f13322e5e6a7b3c1027046a98f3d5b6750b2ff925d1b669b20`
- `kernel-rust/lib/crypto/curve25519-hacl64.c.rs`: `fcb4c4adcb5ecfb5fe7fbcd3dac6987bbdb7e0be75238cb2afc84326d222a94e`

The clean reconstructed-tree integrated copies had exactly the same hashes, recorded in `exports.txt`.

## Failure analysis and corrections

The initial swarm draft was not accepted directly. Independent review and compilation found real defects:

1. The wrapper used a non-existent/inappropriate bare `export_symbol!` form instead of the tree's kernel export macros.
2. The wrapper replaced the upstream `crypto_memneq` helper relationship with a locally invented byte loop.
3. Both drafts failed the tree's Rust 2024 `unsafe_op_in_unsafe_fn` requirement; the backend initially produced hundreds of such compile errors.
4. Crate/public documentation and small unused-code warnings prevented a warning-free build.

These were corrected before validation. The export surface now uses the tree's plain `kernel::export_c_symbol!` form, the wrapper binds the already migrated exported `__crypto_memneq` implementation and reproduces the header inline boolean conversion, and the backend uses explicit unsafe blocks without changing arithmetic/control flow. The mechanical unsafe-block transformation was independently re-reviewed.

## Stage 1: structural verification

Independent source reviews are in `audit/`:

- initial wrapper review
- initial backend review
- final corrected wrapper review
- final corrected backend review

The initial wrapper review correctly rejected the first draft. The backend arithmetic review found no arithmetic/output blocker. Final reviews of the exact corrected artifacts both returned `ACCEPT WITH MINOR ISSUES` within the documented generic-only scope. Adjudication is in `audit-adjudication.md`.

Structural export expectations are exactly the two upstream plain exports:

- `curve25519`
- `curve25519_generate_public`

`curve25519_generic` must be defined for intra-composite linkage but must not appear as an exported `Module.symvers` symbol.

## Stage 2: clean-tree compilation and runtime validation

Validation used a clean post-0136 reconstruction plus only patch `0137-curve25519-rust.patch`; it did not use the incrementally dirty experimental object tree as final evidence.

Clean-tree build:

- build directory: Devin-cloud `/home/ubuntu/curve-clean-build`
- result: `Kernel: arch/x86/boot/bzImage is ready (#1)`
- warnings: 0
- errors: 0
- build log: `build.log`
- final bzImage size: 1,823,744 bytes
- final bzImage sha256: `44f3122e00640adf79b51fbbbcfcaa73f03203f5019d39fddbedf54d3450a453`

Clean QEMU/KUnit log: `qemu-curve25519.log`

Required markers and results:

- `INITRAMFS_ALIVE` reached
- `INITRAMFS_TESTS_COMPLETE` reached
- upstream `curve25519`: pass 2, fail 0, skip 1, total 3
  - `test_curve25519`: pass
  - `test_curve25519_basepoint`: pass
  - `benchmark_curve25519`: skip because benchmark support is not enabled
- embedded `curve25519_rust`: pass 5, fail 0, skip 0, total 5
- no positive `not ok`, kernel panic, `BUG:`, `Oops`, or `WARNING:` failure pattern remained after excluding the upstream benchmark skip text

The upstream suite includes the fixed RFC/Wycheproof vectors and randomized basepoint-consistency checks from `lib/crypto/tests/curve25519_kunit.c`; this is stronger than the small embedded smoke suite alone.

## Export/object matrix

`exports.txt` records the clean-tree result:

- `curve25519_rust.o` present
- `curve25519-hacl64_rust.o` present
- `curve25519.o` absent
- `curve25519-hacl64.o` absent
- `curve25519` occurs exactly once in `Module.symvers` as plain `EXPORT_SYMBOL`
- `curve25519_generate_public` occurs exactly once in `Module.symvers` as plain `EXPORT_SYMBOL`
- both exports and `curve25519_generic` are defined in `vmlinux`
- `curve25519_generic` is not in `Module.symvers`

## Patch and reconstruction evidence

Integration patch: `kernel-integration/linux-7.3.7/0137-curve25519-rust.patch`

Patch/application evidence:

- patch sha256: `fae6974367a62d24dc49fd8c8715fe227db7682b32450b62c8e2e9683eccae7d`
- application log: `reconstruction-patch.log`
- patch application return code: 0
- comparison against the validated experimental tree: `reconstruction.diff`
- `reconstruction.diff` size: 0 bytes

The patch deletes the two upstream C implementation files, adds the two Rust implementations, and preserves conditional upstream linkage while renaming the Rust objects. It also retargets the upstream GCOV/KASAN object-name controls to the replacement object names. The 32-bit/non-int128 `curve25519-fiat32.c` alternative remains unmigrated and is not part of the validated x86-64 int128 path.

Rolling 152-row reconstruction results are recorded in `rolling-reconstruction-summary.json` once that final repository audit completes; see `SHA256SUMS.txt` for exact evidence hashes.

## Independence and assurance limitations

DeepSeek verification could not run because the OpenCode Go monthly quota returned HTTP 429. The prior OpenRouter `stealth/tinsel-alpha` route returned HTTP 404/model unavailable. Neither unavailable provider is counted as evidence. Independent final review therefore used separate adversarial Iceman swarm jobs. This provider substitution is an assurance limitation and is explicitly adjudicated.

No constant-time timing measurement, microarchitectural side-channel validation, randomized differential campaign, sanitizer run, module-mode load test, native consumer stress test, non-x86 validation, or controlled performance comparison is claimed.

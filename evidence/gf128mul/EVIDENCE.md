# GF128MUL migration evidence

## Scope and claims

Migrated implementation row:

- `lib/crypto/gf128mul.c` -> `kernel-rust/lib/crypto/gf128mul.c.rs`

Claimed scope is narrow and explicit: the generic software GF(2^128) multiplication implementation in the x86-64 Linux 7.3.7 built-in configuration. Final validation used `CONFIG_RUST=y`, `CONFIG_KUNIT=y`, `CONFIG_CRYPTO=y`, `CONFIG_CRYPTO_LRW=y`, and the resulting ordinary Kconfig-selected `CONFIG_CRYPTO_LIB_GF128MUL=y` link path. Enabling LRW proves the replacement is reachable through a real selecting consumer configuration rather than a temporary forced-link object list. It does **not** by itself prove broad cryptographic consumer runtime behavior.

This is not a claim of non-x86, big-endian, module-mode, constant-time-measurement, sanitizer/fault-injection, randomized-differential, broad-consumer-stress, or performance parity coverage. `gf128mul_x_ble` is a header-inline helper used by XTS and is not part of this `.c` implementation row; no Rust XTS consumer coverage is claimed. The public header remains a C support artifact outside this batch.

## Implementation identity

Canonical artifact:

- path: `kernel-rust/lib/crypto/gf128mul.c.rs`
- size: 24,172 bytes
- lines: 706
- sha256: `ba25bdf3753cc632378f6b990a38fc0ebfa9f8d6dd8e2950b5b5d27ecdf27d42`

The clean reconstructed-tree integrated copy had exactly the same hash, recorded in `exports.txt`.

The patch also adds the exact primitive helper `rust_helper_kzalloc(size, flags)` in `rust/helpers/slab.c`. This helper directly calls the real C `kzalloc(size, flags)` inline/macro implementation. It is allocation-boundary infrastructure, not a GF128MUL algorithm fallback and not a C implementation of any migrated GF128MUL function.

## Failure analysis and corrections

The first integrated QEMU run failed one embedded KUnit test:

- suite: `gf128mul_rust`
- failing test: `reduction_tables_match_const_generators`
- failing assertion: `xda_be(0xff) == 0x7fff`

The failure log is retained in `qemu-first-failure.log`. Root-cause analysis recomputed the reduction constants directly:

- `xda_be(0xff) = 0x7d7d`
- `xda_le(0xff) = 0xbebe`

The two incorrect hand-written test expectations were corrected. No implementation arithmetic or control flow was changed. The corrected artifact was rebuilt and the complete validation sequence rerun from clean reconstruction. The first run is not counted as a pass.

## Stage 1: structural and independent review

Review evidence is in `audit/` and adjudicated in `audit-adjudication.md`.

The initial and corrected Iceman reviews found no confirmed arithmetic, endianness, ABI-layout, control-flow, allocation-cleanup, aliasing-order, or export-surface mismatch. The corrected review returned `ACCEPT WITH MINOR ISSUES` and explicitly warned that it had not independently recomputed all hardcoded vectors. That warning was material: QEMU subsequently caught the two incorrect reduction-fold expectations.

A separate final read-only adversarial review of the exact post-correction artifact independently recomputed those constants, compared embedded vectors with the host-oracle output, and returned `ACCEPT WITH MINOR ISSUES` with no blocker or major finding. Provider limitations are documented rather than hidden: DeepSeek verification was quota-blocked with HTTP 429, OpenRouter `stealth/tinsel-alpha` was unavailable with HTTP 404, and a later Iceman final request could not complete through the same quota-limited route. Those failed calls are not counted as evidence.

## Oracle provenance

`host-oracle-harness.c` is the small traceable harness compiled against the upstream C implementation in the Devin cloud environment. `host-oracle.txt` is its recorded output. The embedded upstream-oracle vectors for `x8_ble`, `lle`, and the main `bbe` case match this output. The KUnit suite additionally checks `bbe` against an independent in-test schoolbook reference, including zero and high-bit cases, rather than relying only on transcribed constants.

## Stage 2: clean-tree compilation and runtime validation

Final validation used a clean rolling post-0137 reconstruction plus only patch `0138-gf128mul-rust.patch`; it did not use the incrementally dirty experimental object tree as final evidence.

Clean-tree build:

- source tree: Devin-cloud `/home/ubuntu/gf-patch-test-0138`
- build directory: Devin-cloud `/home/ubuntu/gf-clean-build-0138`
- result: `Kernel: arch/x86/boot/bzImage is ready (#1)`
- non-bindgen warnings: 0
- errors: 0
- build log: `build.log.gz`
- final bzImage size: 1,840,128 bytes
- final bzImage sha256: `f30879646e64ecb575ccd0724ce0b9754bc3f59ce16824f20398640ac6e02a19`
- final vmlinux sha256: `400a688246744c14415618bfc40a53d3fce0b6853ec4b9c4d7c71fb55a4249e3`
- final object sha256: `6012ecda6350d71837d58aed6c15b9c12f13973e89682b3f868e17c00e067ade`

Clean QEMU/KUnit log: `qemu-gf128mul.log`

Required markers and results:

- `INITRAMFS_ALIVE` reached
- `INITRAMFS_TESTS_COMPLETE` reached
- embedded `gf128mul_rust`: pass 7, fail 0, skip 0, total 7
- zero `not ok` lines
- zero positive matches for kernel panic, `BUG:`, `Oops`, `WARNING:`, `Call Trace`, or general-protection failure text

The seven embedded tests cover reduction-table constants and exact edge values, mask edge behavior, upstream-oracle `x8_ble` vectors including aliasing, upstream-oracle `lle` vectors, zero/identity algebraic properties, independent schoolbook `bbe` comparison, and upstream-oracle/identity `bbe` behavior.

## Export/object matrix

`exports.txt` records the clean-tree result:

- `gf128mul_rust.o` present
- `gf128mul.o` absent
- exactly five matching `Module.symvers` exports, each once and each plain `EXPORT_SYMBOL`:
  - `gf128mul_x8_ble`
  - `gf128mul_lle`
  - `gf128mul_free_64k`
  - `gf128mul_init_64k_bbe`
  - `gf128mul_64k_bbe`
- no unexpected `gf128mul` export
- all five functions defined in `vmlinux`

## Patch and reconstruction evidence

Integration patch: `kernel-integration/linux-7.3.7/0138-gf128mul-rust.patch`

Patch/application evidence:

- patch sha256: `b93edab5db021b4bb4b3a002af345a39649c1ff03de1207904a3abc44cab432b`
- patch size: 36,688 bytes, 1,029 lines
- application log: `reconstruction-patch.log` (empty because patch was run silently)
- patch application return code: 0

The patch deletes upstream `lib/crypto/gf128mul.c`, adds `lib/crypto/gf128mul_rust.rs`, retargets the upstream conditional Makefile object to `gf128mul_rust.o`, and adds the exact `rust_helper_kzalloc` primitive.

Rolling reconstruction evidence is in `rolling-reconstruction-summary.json` and `rolling-reconstruction.diff`. The reconstruction verifier reported `PASS` with:

- 109 patches
- 153/153 artifact rows verified
- 152 unique canonical artifacts copied
- 60/60 control files verified
- 150/150 deleted C sources verified
- 2/2 explicit C boundary files verified
- the same eight expected overlapping-anchor patch failures as the established rolling series

`rolling-reconstruction.diff` is the byte/content comparison between the freshly reconstructed rolling tree and the validated patch tree. Its required size is zero bytes.

## Assurance limitations

No constant-time timing measurement, microarchitectural side-channel validation, randomized differential campaign, sanitizer run, allocation-failure-injection campaign, loadable-module test, big-endian/non-x86 build or boot, broad cryptographic consumer stress, or controlled performance comparison is claimed. The final review assurance is weaker than the preferred multi-provider model because the directed DeepSeek/Tinsel verification routes were unavailable; this limitation is explicitly adjudicated and partially mitigated by host-oracle provenance, independent schoolbook KUnit coverage, clean compilation, exact exports, runtime execution, and rolling reconstruction.

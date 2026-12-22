# SHA-384/SHA-512/HMAC and Poly1305 migration evidence

Date: 2026-12-22 UTC. All compilation, kernel linking, and QEMU execution was performed in the Devin-cloud environment. No Rust build or QEMU validation was run on the local device.

This batch migrates three upstream Linux 7.3.7 crypto library implementation files:

| upstream source | Rust artifact | upstream sha256 |
|---|---|---|
| `lib/crypto/sha512.c` | `kernel-rust/lib/crypto/sha512.c.rs` | `589119c621ee69373127182a449a3de9e6d7d9f8efc19b254f1cfbf8f4cbfdd3` |
| `lib/crypto/poly1305.c` | `kernel-rust/lib/crypto/poly1305.c.rs` | `53e860d1e9b4ab3104b15f098b19e083de731282b5babddbc9e805c737c02ade` |
| `lib/crypto/poly1305-donna64.c` | `kernel-rust/lib/crypto/poly1305-donna64.c.rs` | `d3bb54a1338227e708aeda13f2b0af6e74eb959a84d0e28e56ae3e28cdbd4b58` |

`lib/crypto/poly1305.c` was already counted in an earlier narrow wave, but its prior artifact depended on the unmigrated upstream `poly1305-donna64.c` backend and had not been audited to the current strict standard. This batch therefore re-verifies the corrected wrapper and migrates its 64-bit backend rather than counting the wrapper as a second new file. The net inventory increase is two rows: `sha512.c` and `poly1305-donna64.c`.

Final canonical artifact hashes:

- `sha512.c.rs`: `4181e694db00e25b7db768f3daf3663849c08bb13c5ede8dd12d70e36616c112`
- `poly1305.c.rs`: `edb04c2cd2885b4cad406ee4e64f62895ff8f7257bdb6a30b1617e896f07221c`
- `poly1305-donna64.c.rs`: `6a82ed31328ab3d95e1abea2b9d425f694318813775947b304a062c755ccf619`

`kernel-integration/linux-7.3.7/0135-sha512-poly1305-donna64-rust.patch`:

- deletes `lib/crypto/sha512.c` and `lib/crypto/poly1305-donna64.c`;
- replaces the corrected `poly1305_rust.rs` wrapper artifact;
- installs `sha512_rust.rs` and `poly1305-donna64_rust.rs`;
- substitutes `sha512_rust.o` for `sha512.o` in `libsha512.o`;
- substitutes `poly1305-donna64_rust.o` for `poly1305-donna64.o` in `libpoly1305.o`;
- patch sha256 `315ddd207ac55b7f8050c738202ad00501b9202a3dc428b48340fd751a66fab1` (100,661 bytes).

Unlike the MPI batches, these two crypto library composites are natively enabled in the validation configuration (`CONFIG_CRYPTO_LIB_SHA512=y` and `CONFIG_CRYPTO_LIB_POLY1305=y`). Their objects were linked through the ordinary built-in kbuild path, not through a temporary forced-link harness. The shared experimental tree still contains the previously documented unrelated MPI forced-link harness, but that harness is outside this batch and is not part of patch 0135.

## Implementation correspondence

### `sha512.c.rs`

The artifact is a strict generic-software transcription of upstream SHA-384/SHA-512/HMAC library logic, including:

- exact SHA-384/SHA-512 initial states and 80-entry round constants;
- exact big-endian message schedule, round functions, wrapping arithmetic, and state accumulation;
- upstream `compress_ctx` union layout, natural alignment, context sizes/offsets, and byte-count carry behavior;
- incremental buffering, partial-block completion, direct block processing, final padding, 128-bit big-endian bit-count encoding, digest truncation, and full-context zeroization;
- HMAC long/short key preparation, derived-key union behavior, wordwise ipad/opad generation, inner/outer state compression, prepared-key state copying, outer finalization, and zeroization;
- all upstream one-shot and incremental exported entry points for SHA-384, SHA-512, HMAC-SHA-384, and HMAC-SHA-512.

The implementation is generic-only. It does not claim architecture acceleration or upstream arch-dispatch initialization. FIPS self-test/module init behavior is outside the validated built-in configuration and is explicitly not claimed.

### `poly1305.c.rs`

The artifact is a corrected strict transcription of the upstream descriptor wrapper, including:

- `CONFIG_CRYPTO_LIB_POLY1305_RSIZE`-dependent layout sizing for RSIZE 1, 2, 9, and 11;
- natural C union/struct alignment rather than hard-coded x86-64 assumptions;
- exact partial-buffer completion, bulk-block processing, final padding, padbit behavior, key addition, and whole-descriptor zeroization;
- exact plain exports `poly1305_init`, `poly1305_update`, and `poly1305_final`;
- compile-time layout assertions and fail-closed handling for unmodeled RSIZE values.

The validated target uses `CONFIG_CRYPTO_LIB_POLY1305_RSIZE=11`. Other RSIZE values are transcribed in layout logic but not runtime-validated in this batch.

### `poly1305-donna64.c.rs`

The artifact is a strict transcription of the upstream 64-bit Poly1305 core backend, including:

- exact unaligned little-endian key loading and 44-bit clamp masks;
- exact precomputed `20*r` limbs;
- exact three-limb block decode, hibit handling, `u128` multiplication terms, carry propagation, and lazy reduction;
- exact final carry chain, `h + -p` selection, optional nonce accumulation, and little-endian output packing;
- exact zero-block no-op behavior;
- exact plain exports `poly1305_core_setkey`, `poly1305_core_blocks`, and `poly1305_core_emit`.

No C implementation fallback or C export shim is used. Ordinary kernel primitive semantics are implemented locally or through existing primitive Rust/kernel support; there is no call back into the migrated C implementations.

## Independent review and corrections

Raw final reviews are in `audit/`; detailed disposition is in `audit-adjudication.md`.

Real defects were found and corrected before acceptance, including:

- hard-coded SHA compression-context alignment/layout in the first draft;
- incomplete SHA/HMAC export coverage and missing first-class SHA-384 treatment in the first draft;
- potentially misaligned typed stores for digest/length output;
- hard-coded Poly1305 RSIZE/alignment assumptions;
- insufficient exact-block and whole-descriptor-zeroization oracle coverage in Poly1305.

Final independent review results:

- SHA ABI/compression: ACCEPT, no output-correctness defect;
- SHA update/final: ACCEPT, only harmless extra zero-initialization noted;
- HMAC: ACCEPT, no concrete output defect;
- SHA integration/tests: strict unscoped REJECT because arch/FIPS/module behavior is omitted, adjudicated as explicitly documented narrow scope rather than output incorrectness;
- Poly1305 wrapper: no generic output-correctness defect; strict unscoped REJECT only for arch/module metadata scope, adjudicated likewise;
- Poly1305 donna64 backend: ACCEPT, with minor oracle/integration notes only.

Review-provenance limitation: final independent review used separate adversarial Iceman Contributor swarm jobs. DeepSeek verification attempts on the available free/OpenCode route had quota/empty-response failures, including a final OpenCode GoUsageLimitError 429 probe, and are not counted as evidence. OpenRouter was not used because only Tinsel was authorized there and the Tinsel route was unavailable. This limitation is explicit in `audit-adjudication.md` and does not replace the compile/QEMU/export/reconstruction evidence.

## Final unambiguous build evidence

The final gate first recorded the exact source hashes, deleted all three prior Rust objects, rebuilt the kernel, and recorded the same hashes afterward. `build.log` records fresh compilation of:

- `lib/crypto/sha512_rust.o`;
- `lib/crypto/poly1305_rust.o`;
- `lib/crypto/poly1305-donna64_rust.o`.

Build results:

- `BUILD_RC=0`;
- zero `warning:` lines;
- zero `error:` lines;
- kernel build number `#16`;
- final bzImage sha256 `c09f5bc91113866713ef18f3990e1435b319a17533d7a2f9bf1ed24344aaf50d`;
- build-log sha256 `c3e66a73f4b9167254f078de895fe541477b2e425e3d0ef97fad0d2416f5ec4f`.

The final build contains no upstream implementation objects:

- `lib/crypto/sha512.o` absent;
- `lib/crypto/poly1305.o` absent;
- `lib/crypto/poly1305-donna64.o` absent.

Relevant config:

- `CONFIG_CRYPTO_LIB_SHA512=y`;
- `CONFIG_CRYPTO_LIB_SHA512_ARCH=y` (arch implementation not claimed; generic Rust path used);
- `CONFIG_CRYPTO_LIB_POLY1305=y`;
- `CONFIG_CRYPTO_LIB_POLY1305_ARCH=y` (arch implementation not claimed; generic Rust path used);
- `CONFIG_CRYPTO_LIB_POLY1305_RSIZE=11`;
- `CONFIG_CRYPTO_LIB_SHA512_KUNIT_TEST=y`;
- `CONFIG_CRYPTO_LIB_POLY1305_KUNIT_TEST=y`;
- no `CONFIG_CRYPTO_FIPS` entry in the validated config.

## Final QEMU/KUnit validation

Three boots of the exact final bzImage were performed at SMP=2. Each reached `INITRAMFS_ALIVE` exactly once and `INITRAMFS_TESTS_COMPLETE` exactly once. The harness terminated QEMU only after the completion marker because poweroff is unavailable in this tiny initramfs; the controlled termination is recorded in the logs and is not counted as a kernel failure.

### `qemu-sha512.log`, filter `*sha512*`

- log sha256 `b9f5c96031e9bc0ee9cb46afce5e62d1cde7c6d36d687222b9d04a3db4f14e15`;
- upstream `sha512` suite: pass 10 / fail 0 / skip 1 / total 11;
- embedded `rust_sha512` suite: pass 10 / fail 0 / skip 0 / total 10;
- zero matches for `WARNING:`, `BUG:`, `Oops`, `Kernel panic`, `not ok`, `Call Trace`, `RIP:`, or `general protection`.

### `qemu-sha384.log`, filter `*sha384*`

- log sha256 `08cd6ac79e8ca9ee70a85efa06700282aa423dbae2dcbbd95f4a0057304bbf1e`;
- upstream `sha384` suite: pass 10 / fail 0 / skip 1 / total 11;
- zero failure/pattern matches as above.

### `qemu-poly1305.log`, filter `*poly1305*`

- log sha256 `bff235b87e061d4dde59f80b6a1701e961c3af902727f9a0c31f65d11c25d9ba`;
- upstream `poly1305` suite: pass 12 / fail 0 / skip 1 / total 13;
- existing `chacha20poly1305_rust` consumer suite: pass 8 / fail 0 / skip 0 / total 8;
- embedded `rust_poly1305` wrapper suite: pass 6 / fail 0 / skip 0 / total 6;
- embedded `rust_poly1305_donna64` backend suite: pass 3 / fail 0 / skip 0 / total 3;
- zero failure/pattern matches as above.

The skipped upstream cases are benchmark cases disabled in the test configuration, not failures.

## Symbol and export surface

`exports.txt` records exact `Module.symvers` rows. The final matrix is:

- all 18 upstream SHA/HMAC symbols present exactly once as `EXPORT_SYMBOL_GPL`:
  `sha384_init`, `sha512_init`, `__sha512_update`, `sha384_final`, `sha512_final`, `sha384`, `sha512`, `hmac_sha384_preparekey`, `hmac_sha512_preparekey`, `__hmac_sha512_init`, `hmac_sha384_init_usingrawkey`, `hmac_sha512_init_usingrawkey`, `hmac_sha384_final`, `hmac_sha512_final`, `hmac_sha384`, `hmac_sha512`, `hmac_sha384_usingrawkey`, `hmac_sha512_usingrawkey`;
- all three upstream Poly1305 wrapper symbols present exactly once as plain `EXPORT_SYMBOL`:
  `poly1305_init`, `poly1305_update`, `poly1305_final`;
- all three upstream Poly1305 core symbols present exactly once as plain `EXPORT_SYMBOL`:
  `poly1305_core_setkey`, `poly1305_core_blocks`, `poly1305_core_emit`.

That is 24/24 expected rows with correct GPL/non-GPL split and no duplicates. The wrapper object has undefined references to the three core symbols, and the backend object defines them, proving the intended Rust-to-Rust backend linkage.

## Patch application and rolling reconstruction

The patch was generated against the verified pre-batch rolling reconstruction and tested with `patch -p1` before repository acceptance. Rolling end-to-end reconstruction with `tools/reconstruct_baseline.py` passed (`reconstruction-summary.json`):

- reconstruction summary sha256 `cf59bdcbf6eff75f00023602cc545f639426bcbbb50dafd24c2ad787093a44f0`;
- reconstruction patch log sha256 `d4979a22cd099c052cd3748f5e4988fbc712c57ead3535b3f3c06a9b036029bc`;
- 106 patches;
- 149/149 artifact rows verified;
- 148 unique canonical artifacts copied;
- 60/60 integration-control files verified;
- 146/146 deleted upstream C implementation sources verified;
- 2/2 exact explicit decompressor-boundary files verified;
- zero errors;
- only the eight documented overlapping-anchor patch failures;
- patch 0135 itself applied with `PATCH_RC=0`.

`reconstruction.diff` is intentionally empty, representing zero differences for the canonical/tested migration surface after exact manifest verification.

## Explicit limitations

- Generic software implementations only; architecture acceleration and arch dispatch are not claimed.
- FIPS self-test/init and module metadata behavior are not claimed.
- x86-64 built-in validation only; no 32-bit, arm64, riscv, or other architecture validation.
- Poly1305 validated at RSIZE=11 only; other transcribed RSIZE layouts are compile-time modeled but not runtime-validated.
- No broad consumer stress beyond the linked upstream KUnit and chacha20poly1305 consumer suites.
- No allocation-failure injection, sanitizer-specific run, fuzzing, or performance comparison.
- HMAC/SHA incremental and Poly1305 edge coverage is strengthened by upstream KUnit but is not a randomized differential C-versus-Rust test.
- Final independent review used Iceman rather than DeepSeek because the available DeepSeek free/OpenCode verification route was quota/empty-response limited; this provenance limitation is explicitly recorded.
- This is file-level crypto-library coverage only, not migration of the kernel crypto API/core and not production cryptographic subsystem completion.

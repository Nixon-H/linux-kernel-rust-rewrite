# SHA-3/SHAKE Rust migration evidence

## Scope

This evidence covers migration of upstream Linux 7.3.7 `lib/crypto/sha3.c` to `kernel-rust/lib/crypto/sha3.c.rs`, integrated as `lib/crypto/sha3_rust.rs` and `sha3_rust.o` by patch `0136-sha3-rust.patch`.

The validated implementation is the exact generic software SHA-3/SHAKE path in the x86-64 built-in configuration. Architecture-accelerated dispatch/init hooks, FIPS/module init behavior, non-x86 architectures, broad consumer stress, sanitizer/fault-injection coverage, and performance parity are outside the claimed per-file scope. `CONFIG_CRYPTO_FIPS` was not enabled in the validation configuration.

## Canonical artifact and patch

- Rust artifact: `kernel-rust/lib/crypto/sha3.c.rs`
- Rust artifact sha256: `0f5bb463f2a86611fcbd3836fb0b0725a133b8ba639f1dc36301bef2eea2e166`
- Integrated source sha256: same as canonical artifact
- Patch: `kernel-integration/linux-7.3.7/0136-sha3-rust.patch`
- Patch sha256: `5b2830cd9260f0680bd0d8d4c53d44bb8aaeacfa1dd26c6e73f1f17e27093f62`
- `lib/crypto/Makefile` control file sha256: `860f2a7e2a7c9a9bc1c4e165e7fe4dc9b1bce4a6a7ad73d22901870c6e8f08c3`
- `lib/crypto/Makefile` size: 12,859 bytes

## Baseline reconciliation

Before final validation, the experimental cloud source tree was compared against the verified post-0135 reconstruction. It contained stale foreign differences in the MPI Makefile, Rust binding/helper surface, and several unused upstream MPI C files. Those differences were not part of the validated baseline. The tree was resynchronized to the reconstruction, after which the only remaining source differences were exactly:

1. `lib/crypto/Makefile` selecting `sha3_rust.o`;
2. deletion of upstream `lib/crypto/sha3.c`; and
3. addition of `lib/crypto/sha3_rust.rs`.

The earlier boot result obtained before this reconciliation was discarded and is not used as acceptance evidence.

## Build validation

Final validation build: build number `#19`, return code 0.

- Build log: `build.log`
- Build log sha256: `317e90b736c332db33c382a5770e107614fdb54ba55955aba6a326e1b8652032`
- Warning count: 0
- Error count: 0
- bzImage sha256: `02c9955c691b20014ad629671ace313545934cf18e2d6be0884bdc0d2cdd2a41`
- `lib/crypto/sha3_rust.o`: present
- `lib/crypto/sha3.o`: absent
- upstream `lib/crypto/sha3.c`: absent from the integrated source tree

Relevant validation configuration:

- `CONFIG_CRYPTO_LIB_SHA3=y`
- `CONFIG_CRYPTO_LIB_SHA3_KUNIT_TEST=y`
- `CONFIG_KUNIT=y`
- `CONFIG_CRYPTO_FIPS` unset

## QEMU/KUnit validation

QEMU log: `qemu-sha3.log`

- QEMU log sha256: `a49081ee8ec4264f9ce45268921261e12a427213492f35917f9c14ae7ed23e03`
- Kernel command line included `kunit.filter_glob=*sha3*`
- Reached `INITRAMFS_ALIVE`
- Reached `INITRAMFS_TESTS_COMPLETE`
- No WARNING, BUG, Oops, panic, or positive `not ok` failure pattern remained in the final scan

Results:

- upstream `sha3` suite: pass 20, fail 0, skip 1, total 21
- embedded `rust_sha3` suite: pass 6, fail 0, total 6
- neighboring upstream `sha384` suite matched by the glob also remained pass 10, fail 0, skip 1

The upstream suite covered the template-generated hash vectors, lengths through 4096, incremental updates, buffer-overlap/alignment cases, interrupt-context execution, SHA3-224/256/384/512 known answers, SHAKE128/SHAKE256 basic and NIST cases, multiple squeezes, and guarded-buffer tests.

## Export/object matrix

Export evidence: `exports.txt`

Exactly nine expected export entries were present exactly once each in `Module.symvers`, and all nine were `EXPORT_SYMBOL_GPL`, matching upstream:

- `__sha3_update`
- `sha3_final`
- `shake_squeeze`
- `sha3_224`
- `sha3_256`
- `sha3_384`
- `sha3_512`
- `shake128`
- `shake256`

The Rust object defined the nine exported functions; the C implementation object was absent; `vmlinux` contained the expected definitions.

## Failure investigation and root cause

Initial QEMU validation correctly rejected the first integrated draft. The failure pattern was concentrated in multi-block and incremental cases. A userspace reproduction performed in the Devin cloud environment showed correct results through one full SHA3-256 block but incorrect digests once more than one block was processed by `sha3_absorb_blocks_generic`.

The root cause was a transcription error in the lane XOR expression:

```rust
(*state).words[idx] ^= u64::to_le(u64::from_le((*state).words[idx]) ^ w);
```

Because the left side is a compound XOR assignment and the right side also read the same state word, the state word was effectively XORed twice. On little-endian x86-64 this reduced to replacing the state lane with the input lane instead of XORing input into the existing lane. The error was invisible for the first block because the initial state is zero, which is why empty, `abc`, and one-block cases initially passed.

The corrected expression is:

```rust
(*state).words[idx] ^= u64::to_le(w);
```

After correction, the cloud userspace reproduction matched Python `hashlib.sha3_256`/`sha3_512` reference digests for boundary lengths including exact block multiples, multi-block inputs, and a chunked incremental case. The paired reproduction/reference output is retained in `host-oracle.log`. The corrected implementation was then rebuilt and revalidated in the clean reconstructed baseline. No error was suppressed; the implementation was fixed and all affected gates were rerun.

## Independent review

Two independent static reviews are retained under `audit/`:

- `initial-draft-review.md`
- `final-corrected-review.md`

The initial review accepted the draft statically but missed the compound-XOR defect. That false negative is explicitly adjudicated in `audit-adjudication.md`; static acceptance was not treated as sufficient. The final corrected artifact received `ACCEPT WITH MINOR ISSUES`, with the residual minor issues limited to documented diagnostic/scope exclusions and optional test breadth improvements.

## Reconstruction validation

- Patch application log: `reconstruction-patch.log`
- Patch application return code: 0
- Post-application comparison: `reconstruction.diff`
- `reconstruction.diff` size: 0 bytes
- The patch therefore reproduces the validated integrated source-tree delta exactly when applied to the verified post-0135 reconstruction.
- Rolling reconstruction summary: `rolling-reconstruction-summary.json`
- Rolling reconstruction status: PASS with 107 patches, 150/150 artifact rows, 149 unique canonical artifacts, 60/60 control files, 147/147 deleted C sources, 2/2 boundary files, and zero errors
- Rolling reconstructed tree versus validated experimental tree: `rolling-reconstruction.diff`, size 0 bytes

## Remaining limitations

This evidence does not claim architecture-accelerated SHA3 integration, FIPS self-test behavior, module init/exit behavior, non-x86 correctness, big-endian runtime validation, 32-bit validation, broad native-consumer stress, sanitizer/fault-injection coverage, randomized differential testing, or performance parity. The missing `WARN_ON_ONCE` diagnostic side effect is a documented behavioral limitation for misuse diagnostics even though valid-use output semantics are preserved.

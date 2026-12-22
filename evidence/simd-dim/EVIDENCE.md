# Evidence: `lib/crypto/simd.c` and `lib/dim/dim.c` Rust migration

Date: 2026-12-22
Baseline: Linux 7.3.7
Branch context: `zcode/parallel-lib-batch-20261205` after patch `0141-asn1-rust.patch`
Integration patch: `kernel-integration/linux-7.3.7/0142-simd-dim-rust.patch`

## Scope and non-scope

Migrated implementation files:

| Upstream source | Upstream SHA256 | Rust artifact | Artifact SHA256 |
|---|---|---|---|
| `lib/crypto/simd.c` (265 bytes) | `735971fbc107fe62879bb76235285fcdeca360dc142a6e95b3586f7d09cb5580` | `kernel-rust/lib/crypto/simd.c.rs` (4,013 bytes) | `64ee4c787f87539f004731126b384ce4228e6da02eacbbb305f6dd35a075380b` |
| `lib/dim/dim.c` (2,368 bytes) | `662ba76765dd2bf8fbf3233792272cb5d9b1d5746fa50d8d4b246349193db652` | `kernel-rust/lib/dim/dim.c.rs` (13,901 bytes) | `f2c3dbd11c62bba6cb83f094dad37b5b7c451d6e00176d6d889cbf91f0524a1b` |

Patch `0142-simd-dim-rust.patch`: 22,227 bytes, SHA256 `bce143094ef58dea79a7b20f809a27f46990bc26cda910303f1c038f59cb1a7f`.

This batch intentionally does **not** migrate `lib/dim/net_dim.c` or `lib/dim/rdma_dim.c`. They remain upstream C consumer objects in the `dimlib` composite. The batch also does not migrate any accelerated crypto implementation; AES-NI is validation context/consumer-path evidence only.

## Exact integration boundary

The patch:

1. deletes upstream `lib/crypto/simd.c` and adds `lib/crypto/simd_rust.rs`;
2. changes `obj-$(CONFIG_CRYPTO_SELFTESTS_FULL) += simd.o` to `simd_rust.o` in `lib/crypto/Makefile`;
3. deletes upstream `lib/dim/dim.c` and adds `lib/dim/dim_rust.rs`;
4. changes `dimlib-y := dim.o net_dim.o rdma_dim.o` to `dimlib-y := dim_rust.o net_dim.o rdma_dim.o`;
5. adds `#include <linux/dim.h>` to `rust/bindings/bindings_helper.h`.

No temporary `obj-y += dim/dim_rust.o` or other force-link line is present in the final patch. `net_dim.o` and `rdma_dim.o` remain C objects by design. There is no C implementation of the migrated SIMD/DIM logic, no C fallback object, and no C export shim.

## Stage 1: structural/independent review

The audit sequence is preserved under `audit/` and adjudicated in `audit-adjudication.md`.

Important valid findings corrected before acceptance:

- the first SIMD draft had invented module/init metadata although upstream is object-only;
- the first DIM draft used module name `dim` instead of the upstream composite/module identity `dimlib`;
- DIM description/author metadata diverged from upstream;
- the first DIM arithmetic implementation used unconditional 32-bit wrapping arithmetic for `epms`, whereas upstream uses signed-long arithmetic on LP64;
- an intermediate correction briefly lost the upstream `cpe_ratio` conversion order (`cpms * 100` in signed int, conversion to unsigned long long for `DIV_ROUND_DOWN_ULL`, then narrowing back to signed int);
- an initially unconditional large-delta KUnit expectation was corrected because the exact upstream result differs between LP64 and 32-bit configurations.

The post-correction DIM arithmetic review and the final integration re-audit both returned `No findings.` One initial final review report claiming a binding-type compile blocker was adjudicated as a false positive because the generated binding is `pub const USEC_PER_MSEC: u32 = 1000;` and the exact artifact compiled; its second finding about the cross-architecture test expectation was valid and corrected.

DeepSeek v4.1 Flash verification was requested but OpenCode Go returned HTTP 429 monthly-quota exhaustion with zero output. That failed call is preserved in `audit/deepseek-verify-dim-final-verification.json` and is **not** counted as evidence. Successful independent evidence is the recorded Iceman review sequence, with this provider substitution explicitly disclosed.

## Stage 2: build validation in Devin cloud

All compilation and execution were performed in Devin cloud sandbox `dd00dd070e0c480fa6bc3fee932caa76`; no kernel compilation or QEMU execution was performed locally.

Build tree: `/home/ubuntu/simd-dim-net-clean-build`
Source tree: clean post-0141 `/home/ubuntu/simd-dim-next-tree` plus only patch 0142
Build shape: `make O=/home/ubuntu/simd-dim-net-clean-build LLVM=1 -j16` with the cloud LLVM/Rust path

Validation configuration highlights (`validation-config.txt`):

- `CONFIG_RUST=y`
- `CONFIG_RUST_OVERFLOW_CHECKS=y`
- `CONFIG_KUNIT=y`
- `CONFIG_KUNIT_DEFAULT_ENABLED=y`
- `CONFIG_CRYPTO_SELFTESTS=y`
- `CONFIG_CRYPTO_SELFTESTS_FULL=y`
- `CONFIG_NET=y`
- `CONFIG_DIMLIB=y`
- `CONFIG_DIMLIB_KUNIT_TEST=y`
- `CONFIG_CRYPTO_AES_NI_INTEL=y`
- `CONFIG_CRYPTO_AES=y`
- `CONFIG_CRYPTO_CBC=y`
- `CONFIG_CRYPTO_CTR=y`
- `CONFIG_CRYPTO_CTS=y`
- `CONFIG_CRYPTO_XTS=y`
- `CONFIG_CRYPTO_GCM=y`
- `CONFIG_SMP=y`, `CONFIG_NR_CPUS=2`; `CONFIG_ACPI` was absent in the validation kernel

The final build was produced by the clean full build plus two incremental configuration-validation steps (first AES-NI, then generic AES/mode references). Raw logs are `build-main.log.gz`, `build-incremental-aesni.log.gz`, and `build-incremental-aesrefs.log.gz`. `build-scan.txt` records the scan of each uncompressed log:

- compiler warnings: **0**
- compiler errors: **0**
- Rust warnings: **0**
- make errors: **0**

### Bindgen/libclang diagnostic adjudication

The networking-enabled full build emitted 149,934 repeated bindgen warnings, dominated by `invalid type Type(...)` and `Could not resolve type reference, falling back to opaque blob`. This is not silently omitted or misrepresented as a zero-bindgen-warning build.

A control experiment built the Rust binding surface in a pre-migration tree using the same networking/DIMLIB base validation configuration (before only the later crypto-consumer additions). That control emitted 149,910 bindgen warnings, completed successfully, and had zero compiler warnings/errors. The control log is preserved as `bindgen-control.log.gz`. Therefore these diagnostics are pre-existing bindgen/libclang infrastructure noise exposed by the broad networking configuration, not migration-caused compiler warnings and not specific evidence of a DIM/SIMD defect. The DIM-relevant types are simple generated binding types, the Rust object compiled, and upstream DIM KUnit exercised the ABI through the real kernel build.

### Object/image evidence

From `file-hashes.txt` and `final-scan.txt`:

- final bzImage: 2,442,240 bytes, SHA256 `9bd20ae6b7c46003d8671ef74fc67ac9297ada5a4514ef3847dddcbaa4e28dea`;
- final vmlinux: 17,943,416 bytes, SHA256 `77b83f19a24203e625a58ddccff4947fc1686094a61cb32e9fde0782b8050b05`;
- `lib/crypto/simd_rust.o` present;
- `lib/dim/dim_rust.o` present;
- upstream `lib/crypto/simd.o` absent;
- upstream `lib/dim/dim.o` absent;
- `lib/dim/net_dim.o`, `lib/dim/rdma_dim.o`, and upstream `lib/dim/dim_kunit.o` present as intended;
- the DIM built-in thin archive contains exactly the expected batch-boundary members: `dim_rust.o`, `net_dim.o`, `rdma_dim.o`, and `dim_kunit.o`;
- AES-NI and generic AES/CBC/CTR/CTS/XTS objects are present for consumer validation.

## Export and symbol evidence

`exports.txt` records exactly the expected implementation exports once each:

| Symbol | Export type |
|---|---|
| `crypto_simd_disabled_for_test` | `EXPORT_SYMBOL_GPL` per-CPU export |
| `dim_on_top` | `EXPORT_SYMBOL` |
| `dim_park_on_top` | `EXPORT_SYMBOL` |
| `dim_park_tired` | `EXPORT_SYMBOL` |
| `dim_calc_stats` | `EXPORT_SYMBOL` |
| `dim_turn` | `EXPORT_SYMBOL` |

`final-scan.txt` also records the corresponding vmlinux definitions and the presence of the `.data..percpu` section. No unexpected SIMD/DIM export was added.

## Stage 2/3: QEMU and functional validation

The exact final bzImage above was booted with `/home/ubuntu/run_baseline_qemu.sh` with `-smp 2` requested. The kernel nevertheless enumerated only CPU0 (`runtime-cpu-enumeration.txt`), so this is SMP-enabled compile/link validation plus CPU0 runtime evidence, not independent multi-CPU runtime validation. The raw log is `qemu-simd-dim.log`; the harness audit is `qemu-audit.txt`.

Harness result:

```text
QEMU_AUDIT qemu_rc=124 initramfs_alive=1 initramfs_tests_complete=1 top_level_ok_suites=144 kunit_pass=809 kunit_fail=0 kunit_skip=14 kunit_total=823
QEMU_FAILURE_PATTERNS Kernel panic:0 BUG::0 WARNING::0 Oops:0 not ok:0 Call Trace:0 RIP::0 general protection:0
```

QEMU rc 124 is the harness's expected timeout-after-halt result, not a kernel failure.

### SIMD tests and consumer evidence

Embedded `crypto_simd_rust` passed its single test:

```text
ok 1 per_cpu_storage_roundtrips_and_restores_original_value
ok 91 crypto_simd_rust
```

The test uses an IRQ-disabled current-CPU/per-cpu-offset access sequence, writes true/false, restores the original value, and verifies restoration. It validates the Rust-defined per-CPU storage object but is not, by itself, accelerated-algorithm coverage.

The boot log contains `alg: full crypto tests enabled`. AES-NI and generic AES/mode references were linked. The only AES-NI comparison skip line was:

```text
alg: skcipher: skipping comparison tests for xctr-aes-aesni-avx because xctr(aes-lib) is unavailable
```

No other AES-NI comparison skip line and no crypto failure diagnostic appeared. `arch/x86/crypto/aesni-intel_glue.c` contains real `crypto_simd_usable()` consumers; under `CONFIG_CRYPTO_SELFTESTS_FULL=y` that inline reads the exported per-CPU object when those paths execute. The exact upstream source excerpts are preserved in `aesni-consumer-source.txt`. Together with the linked AES-NI/generic objects, full-selftest marker, absence of additional comparison skips, and absence of crypto failure diagnostics, this is positive accelerated-algorithm registration/selftest evidence plus a source-level consumer path. It is not a direct measurement that any particular boot executed a `crypto_simd_usable()` read. The number of actual nosimd toggles is randomized/internal to testmgr and is **not measured**, so exact read/write/toggle counts are not claimed.

### DIM tests

Embedded `dim_rust` passed 3/3:

```text
ok 1 state_machine_transitions_match_upstream
ok 2 calc_stats_matches_upstream_vectors_and_counter_wrap
ok 3 calc_stats_rejects_zero_time_delta_without_touching_output
# dim_rust: pass:3 fail:0 skip:0 total:3
```

The upstream C consumer suite `dim` ran against the Rust implementation and passed both top-level tests:

```text
ok 1 small
ok 2 round_up
ok 3 counter_wrap
ok 4 many_bytes
ok 5 bytes_32bit_limit
ok 6 gigabit
ok 7 many_packets
# dim_calc_stats_test: pass:7 fail:0 skip:0 total:7
ok 1 dim_calc_stats_test
ok 2 dim_calc_stats_no_time_test
# dim: pass:2 fail:0 skip:0 total:2
ok 112 dim
```

This is direct upstream-consumer evidence for the state transitions and arithmetic surface implemented by `dim.c`. It is not network-driver load/stress evidence.

## Rolling reconstruction

`rolling-reconstruction-summary.json` reports `status: PASS` with:

- 113 patches;
- 159/159 artifact rows verified;
- 158 unique canonical artifacts copied;
- 63/63 control files verified;
- 156/156 deleted upstream C sources verified;
- 2/2 explicit decompressor-boundary files verified;
- exactly the eight historical expected overlapping-anchor patch failures;
- zero unexpected errors.

`reconstruction-patch.log` is the full patch/reconstruction log. `rolling-reconstruction.diff` is zero bytes: recursive comparison of `/home/ubuntu/reconstruct-0142` against the validated source tree returned rc 0 with no differences. Thus the patch series plus canonical artifacts reconstruct the exact validated integration state.

## Limitations and non-claims

This evidence supports only the recorded narrow x86-64 built-in scope. The following are explicitly not claimed:

- migration of `net_dim.c`, `rdma_dim.c`, or the DIM subsystem as a whole;
- network-driver/netdev/RDMA runtime DIM stress;
- exact testmgr nosimd-toggle counts or coverage of every accelerated crypto consumer;
- 32-bit execution of the alternate DIM arithmetic path (the path is implemented and compile-gated, but not runtime-validated here);
- non-x86 validation;
- loadable-module validation;
- broad malformed-input/fuzz coverage;
- independent multi-CPU runtime behavior (only CPU0 was enumerated);
- sanitizer, fault-injection, LOCKDEP/KCSAN, or production workload validation;
- performance parity or timing/constant-time analysis;
- a predominantly Rust kernel or networking-subsystem migration.

## File guide

- `audit-adjudication.md` — resolution of all audit findings and false positives.
- `audit/` — draft, arithmetic, final, integration, and provider-attempt evidence.
- `build-main.log.gz`, `build-incremental-aesni.log.gz`, `build-incremental-aesrefs.log.gz` — final validation build sequence.
- `bindgen-control.log.gz` — pre-migration control demonstrating the pre-existing bindgen/libclang diagnostic class.
- `build-scan.txt` — warning/error counts for the final uncompressed build logs.
- `validation-config.txt` — relevant final kernel configuration symbols.
- `file-hashes.txt` — final object/image hashes and presence evidence.
- `exports.txt` — exact export matrix.
- `final-scan.txt` — combined final scan output.
- `dim-archive-members.txt` — DIM thin-archive membership.
- `vmlinux-symbols.txt` — final vmlinux symbol definitions.
- `percpu-section.txt` — final `.data..percpu` section evidence.
- `crypto-selftest-scan.txt` — full QEMU crypto/AES-NI scan: one full-selftest marker, one XCTR-only comparison skip, zero failure matches.
- `aesni-consumer-source.txt` — exact upstream source excerpts for the AES-NI `crypto_simd_usable()` and testmgr per-CPU access paths.
- `bindgen-control-scan.txt` — machine scan of the pre-migration bindgen control log.
- `rolling-reconstruction-diff-scan.txt` — command, rc, byte count, and hash for the zero-byte rolling diff artifact.
- `usec-binding-excerpt.txt` — exact generated-bindings excerpt proving `USEC_PER_MSEC` is `u32 = 1000` in the validated build.
- `runtime-cpu-enumeration.txt` — exact boot-log lines proving only CPU0 was enumerated despite requesting two vCPUs.
- `evidence-self-check.txt` — local consistency check that compressed logs decompress to the recorded hashes and key QEMU/reconstruction claims are present.
- `qemu-simd-dim.log` — raw final QEMU boot log.
- `qemu-audit.txt` — machine audit of final QEMU boot.
- `rolling-reconstruction-summary.json` — machine reconstruction result.
- `reconstruction-patch.log` — patch application/reconstruction log.
- `rolling-reconstruction.diff` — zero-byte rolling reconstruction diff.
- `superseded-preliminary-build.log.gz` — retained earlier build log from before final arithmetic/config correction; it is not acceptance evidence.

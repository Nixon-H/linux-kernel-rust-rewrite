# CRC leaf-library Rust migration evidence

Scope: Linux 7.3.7, x86-64, LLVM/Rust kernel build, KVM-backed QEMU. This evidence covers only the small CRC leaf libraries named below; it is not a broader kernel completion claim.

## Verified within this scope

- `lib/crc/crc4.c` -> `kernel-rust/lib/crc/crc4.c.rs`
- `lib/crc/crc7.c` -> `kernel-rust/lib/crc/crc7.c.rs`
- `lib/crc/crc8.c` -> `kernel-rust/lib/crc/crc8.c.rs`
- `lib/crc/crc16.c` -> `kernel-rust/lib/crc/crc16.c.rs`
- `lib/crc/crc-ccitt.c` -> `kernel-rust/lib/crc/crc-ccitt.c.rs`
- `lib/crc/crc-itu-t.c` -> `kernel-rust/lib/crc/crc-itu-t.c.rs`

The implementations preserve the existing C ABI. Rust table generation and checksum logic are safe Rust; unsafe code is limited to constructing slices at raw-pointer FFI boundaries where those exist. Canonical `kernel-rust/` files were compared byte-for-byte with the files compiled in the kernel tree.

## Integration artifacts and reconstruction

- `kernel-integration/linux-7.3.7/0001-crc8-rust.patch`
- `kernel-integration/linux-7.3.7/0002-crc7-crc16-rust.patch`
- `kernel-integration/linux-7.3.7/0003-crc-module-exports-and-crc4-ccitt-itu-t.patch`
- `kernel-integration/linux-7.3.7/series`

Series validation result: the three patches applied cleanly to the recorded Linux 7.3.7 file baseline, and all 23 reconstructed integration files were byte-identical to the tested tree.

## Build and ABI evidence

`build-rust-crc7-crc8-crc16.log` records the earlier built-in compilation of CRC7/CRC16. `build-rust-crc-leaf-modules.log` records the expanded module build completing successfully and compiling the Rust implementations as loadable kernel modules without Rust warnings.

`module-symvers-crc-leaf.txt` records the historical exported function symbols for all six modules and the exported data tables `crc_ccitt_table` and `crc_itu_t_table`. The small `*_export.c` files are metadata-only compatibility shims because current Rust-for-Linux cannot directly emit `EXPORT_SYMBOL` metadata; they do not implement checksum logic.

`rustfmt --edition 2021 --check` passed for the canonical Rust files.

## QEMU/KUnit correctness evidence

Earlier built-in validation (`qemu-rust-crc7-crc8-crc16-kvm.log`) recorded:

- `crc7_rust: pass:4 fail:0`
- `crc8_rust: pass:4 fail:0`
- `crc16_rust: pass:4 fail:0`
- C ABI suite `pass:20 fail:0`

Expanded module validation (`qemu-rust-crc-leaf-module-correctness.log` and `qemu-rust-crc-leaf-module-bench.log`) records `MODULE_LOAD_OK` for crc4, crc7, crc8, crc16, crc-ccitt, and crc-itu-t, plus:

- `crc4_rust: pass:3 fail:0`
- `crc7_rust: pass:4 fail:0`
- `crc8_rust: pass:4 fail:0`
- `crc16_rust: pass:4 fail:0`
- `crc_ccitt_rust: pass:3 fail:0`
- `crc_itu_t_rust: pass:3 fail:0`
- complete C ABI CRC suite with benchmarks enabled: `pass:26 fail:0 skip:0 total:26`

## Benchmark evidence

Three alternating KVM-backed built-in boots were run for the C fallback and Rust implementations of CRC7/CRC8/CRC16. Every run passed the 20/20 CRC suite. Median throughput at buffer length 16384:

| benchmark | C median MB/s | Rust median MB/s | observation |
|---|---:|---:|---|
| CRC8 MSB | 422 | 485 | Rust faster in this smoke test |
| CRC8 LSB | 415 | 478 | Rust faster in this smoke test |
| CRC7 BE | 406 | 487 | Rust faster in this smoke test |
| CRC16 | 376 | 368 | Rust slightly lower; ranges overlap nearby runs |

Expanded module-mode single-run throughput at length 16384 is recorded in `module-validation-summary.json`: CRC8 MSB 609, CRC8 LSB 605, CRC7 599, CRC16 450, CRC-CCITT 496, CRC-ITU-T 459 MB/s. These module numbers are not directly comparable to the built-in comparison because configuration and linking differ.

All benchmark numbers are smoke measurements in a tiny VM configuration, not production benchmarks. Compiler flags/code layout differ, CPU frequency is not controlled, and the expanded module run is a single run. Do not use these numbers to claim a general performance advantage or absence of regressions.

## Defect disposition evidence

The first non-KVM benchmark run reproduced an upstream CRC benchmark-harness divide-by-zero when a measurement completed within one clock tick. The local zero-elapsed-time guard eliminated the fault, and subsequent benchmark runs completed without a divide error. See `../crc8/qemu-benchmark-zero-divide-reproduction.log` and `../crc8/qemu-benchmark-fixed.log`.

Rust CRC4 additionally makes invalid bit counts and invalid initial CRC nibbles deterministic instead of undefined/out-of-bounds as in the historical C implementation, while preserving behavior for API-conforming callers. The C fallback intentionally remains upstream-equivalent.

## Limitations

- x86-64 only.
- Tiny KUnit/module-test configuration only.
- No production workload, multi-architecture, sanitizer, fuzzing, or bare-metal benchmark evidence yet.
- Direct out-of-module runtime consumers of inline `crc_ccitt_byte`/`crc_itu_t_byte` helpers have not been separately tested, although exported table symbols and contents are verified.
- These six files are leaf-library migrations only and do not represent subsystem migration.

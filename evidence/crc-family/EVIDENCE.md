# CRC7/CRC8/CRC16 Rust kernel-integration evidence

## Scope

This checkpoint covers three leaf library files:

- `lib/crc/crc7.c` -> `kernel-rust/lib/crc/crc7.c.rs`
- `lib/crc/crc8.c` -> `kernel-rust/lib/crc/crc8.c.rs`
- `lib/crc/crc16.c` -> `kernel-rust/lib/crc/crc16.c.rs`

The implementations preserve the existing C ABI. Rust table generation and checksum logic are safe Rust; unsafe code is limited to constructing slices at the raw-pointer FFI boundary. The canonical Rust files are byte-identical to the files compiled in the kernel tree.

## Integration artifacts

- `kernel-integration/linux-7.3.7/0001-crc8-rust.patch`
- `kernel-integration/linux-7.3.7/0002-crc7-crc16-rust.patch`
- `kernel-integration/linux-7.3.7/series`

Series validation result: both patches applied cleanly to the recorded Linux 7.3.7 file baseline, and the reconstructed CRC Rust/Makefile/Kconfig/bindings files were byte-identical to the tested integration tree.

## Build evidence

`build-rust-crc7-crc8-crc16.log` records successful in-kernel Rust compilation:

- `RUSTC lib/crc/crc7_rust.o`
- `RUSTC lib/crc/crc8_rust.o` in the corresponding Rust build history
- `RUSTC lib/crc/crc16_rust.o`
- `Kernel: arch/x86/boot/bzImage is ready`

Symbol inspection of the final Rust build found the exported C ABI symbols `crc7_be`, `crc8`, and `crc16` in `vmlinux`.

`rustfmt --edition 2021 --check` passed for all three canonical Rust files.

## QEMU/KUnit correctness evidence

Environment: KVM-backed QEMU, x86-64, one vCPU, 256 MiB memory, Linux 7.3.7 tiny KUnit configuration. KVM exposes a stable TSC clocksource in these runs.

`qemu-rust-crc7-crc8-crc16-kvm.log` records:

- `crc7_rust: pass:4 fail:0 skip:0 total:4`
- `crc8_rust: pass:4 fail:0 skip:0 total:4`
- `crc16_rust: pass:4 fail:0 skip:0 total:4`
- C ABI correctness tests passed, including `crc7_be_test`, CRC8 MSB/LSB tests, and `crc16_test`
- `crc: pass:20 fail:0 skip:0 total:20`

The final `No working init found` panic is expected because the tiny KUnit kernel deliberately has no initramfs; it occurs after KUnit completion.

## Repeated C/Rust benchmark comparison

Three alternating KVM-backed boots were run for the C fallback and Rust implementations. Every run passed the 20/20 CRC suite. Median throughput at buffer length 16384:

| benchmark | C median MB/s | Rust median MB/s | observation |
|---|---:|---:|---|
| CRC8 MSB | 422 | 485 | Rust faster in this smoke test |
| CRC8 LSB | 415 | 478 | Rust faster in this smoke test |
| CRC7 BE | 406 | 487 | Rust faster in this smoke test |
| CRC16 | 376 | 368 | Rust slightly lower; ranges overlap nearby runs |

These are smoke measurements in a tiny VM configuration, not production benchmarks. Compiler flags/code layout differ between the C and Rust build paths, CPU frequency is not controlled, and only one workload size summary is reported here. Do not use these numbers to claim a general performance advantage. They are evidence that the Rust implementations are not obviously pathological in this environment.

## Defect remediation evidence

The first TCG benchmark run reproduced an upstream CRC benchmark-harness divide-by-zero when a measurement completed within one jiffies clock tick. The local zero-elapsed-time guard eliminated the fault; the fixed TCG run passed `20/20`. See `../crc8/qemu-benchmark-zero-divide-reproduction.log` and `../crc8/qemu-benchmark-fixed.log`.

## Limitations

- x86-64 only.
- Built-in tiny KUnit configuration only; module-mode linking is not yet tested.
- No production workload, multi-architecture, sanitizer, fuzzing, or bare-metal benchmark evidence yet.
- These three files are leaf-library migrations only and do not represent subsystem migration.

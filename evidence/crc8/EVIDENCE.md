# CRC8 Rust kernel-integration evidence

## Implemented artifact

- Canonical Rust target: `kernel-rust/lib/crc/crc8.c.rs`
- Kernel integration patch: `kernel-integration/linux-7.3.7/0001-crc8-rust.patch`
- Upstream baseline: Linux 7.3.7 tarball, SHA256 `c4cbb90c12f90d59e49320b9ab0b5e7b7de0c15dd56ede5bc0c81ba16b30e59d`

The Rust file implements the CRC8 table generation and checksum logic in safe Rust. Unsafe code is limited to the existing raw-pointer C ABI boundary (`crc8`, `crc8_populate_msb`, and `crc8_populate_lsb`).

## Build evidence

Command shape used in the local Linux 7.3.7 tree:

```sh
make O=<build-dir> LLVM=1 -j4
```

Observed result: exit status 0 and `Kernel: arch/x86/boot/bzImage is ready`. The build log contains `RUSTC lib/crc/crc8_rust.o`, demonstrating in-kernel Rust compilation. See `build-success.log`.

## QEMU/KUnit evidence

Command shape:

```sh
qemu-system-x86_64 \
  -kernel <build-dir>/arch/x86/boot/bzImage \
  -append 'console=ttyS0 earlycon=uart8250,io,0x3f8 panic=1 kunit.filter_glob=crc*' \
  -nographic -no-reboot -m 256M -smp 1
```

Observed results in `qemu-kunit-pass.log`:

- `crc8_rust: pass:4 fail:0 skip:0 total:4`
- `ok 1 crc8_msb_test`
- `ok 3 crc8_lsb_test`
- all other enabled CRC correctness tests passed
- final `No working init found` panic is expected because this tiny KUnit kernel intentionally has no userspace initramfs; it occurs after KUnit completion and is not a CRC failure.

## Benchmark and defect-discovery evidence

`qemu-benchmark-zero-divide-reproduction.log` records the first benchmark-enabled run. CRC8 itself ran and printed throughput values, but the upstream C benchmark harness later faulted with a divide error when `ktime_get_ns()` returned the same value around very short measurements. The failing division is in `lib/crc/tests/crc_kunit.c` and is independent of the CRC8 implementation. A zero-elapsed-time guard has been implemented locally; verification is pending a rebuild/boot and must not be claimed fixed before that evidence exists.

## Scope limitation

This evidence validates the CRC8 library implementation in a tiny x86-64 KUnit kernel configuration. It does not yet establish production readiness, multi-architecture correctness, module-mode behavior, or full-kernel migration.

## Benchmark-harness fix verification

After adding a zero-elapsed-time guard to `lib/crc/tests/crc_kunit.c`, the kernel rebuilt successfully and `qemu-benchmark-fixed.log` records:

- no `divide error`/`Oops` in the CRC benchmark suite
- `crc: pass:20 fail:0 skip:0 total:20`
- `ok 2 crc`
- CRC8 MSB/LSB benchmark cases passed; lengths below clock resolution are now reported honestly instead of causing a division fault

This verifies the local harness fix in the same tiny x86-64 KUnit environment. It does not yet establish upstream acceptance.

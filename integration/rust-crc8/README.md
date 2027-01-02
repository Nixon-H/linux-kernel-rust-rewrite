# CRC8 Option-B Rust-for-Linux experiment

This directory contains the Option-B integration experiment from `CRC8_MIGRATION_DESIGN.md`: the
safe Rust CRC8 implementation runs as a Rust-for-Linux kernel module alongside the upstream C
implementation, and compares its tables and checksums against the exported C functions during
module initialization.

## Files

- `rust_crc8.rs`: kernel module built as `CONFIG_SAMPLE_RUST_CRC8=y`. Implements CRC8 in safe Rust,
  calls the exported C `crc8_populate_msb`, `crc8_populate_lsb`, and `crc8` functions through
  documented `unsafe extern "C"` bindings, and runs 64 generated differential cases during init.
  The module fails to initialize if any table or checksum mismatches.
- `apply_integration.py`: copies `rust_crc8.rs` into a Linux source tree's `samples/rust/` and adds
  the Kconfig entry and Makefile line.
- `run_experiment.sh`: applies the integration, configures and builds a Rust-enabled Linux kernel
  with Clang/LLVM, creates a small busybox initramfs, boots the kernel in QEMU, and verifies that
  the in-kernel differential check and userspace init both succeeded.

## Requirements

- Upstream Linux 7.3.7 source tree at `.cache/linux-7.3.7` (`scripts/fetch_sources.sh`)
- Clang 18 / LLVM tools, `lld`, `flex`, `bison`, `bc`, `libelf-dev`, `libssl-dev`, `qemu-system-x86`,
  `busybox-static`, `cpio` (`apt` packages)
- Rust 1.85+ with the `rust-src` component (`rustup component add rust-src`)
- `bindgen` >= 0.71.1 (`cargo install bindgen-cli --locked`)

## Running

```sh
sh integration/rust-crc8/run_experiment.sh
```

## Recorded result (2027-01-02)

Built with Clang 18.1.3 / LLD 18.1.3 on x86_64 (`CONFIG_RUST=y`, `CONFIG_SAMPLES_RUST=y`,
`CONFIG_SAMPLE_RUST_CRC8=y`), booted with QEMU 8.2.2 (TCG, 1 GiB, 2 vCPU) and a busybox initramfs:

```
Linux version 7.3.7 ... (Ubuntu clang version 18.1.3 (1ubuntu1), Ubuntu LLD 18.1.3) #3 SMP PREEMPT_DYNAMIC
rust_crc8: rust_crc8: differential_ok=1 vector=0xd8 cases=64
RUST_CRC8_INITRAMFS_READY
QEMU_RUST_CRC8_OK
```

This demonstrates the Rust crate logic runs inside a Rust-for-Linux kernel alongside the C API. The
C implementation still serves all existing callers; this is not counted as migrated coverage.

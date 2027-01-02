# CRC8 Migration Design

## Candidate

Upstream implementation: Linux 7.3.7 `lib/crc/crc8.c` behind `include/linux/crc8.h`.

Repository implementation: `crates/kernel-core/src/crc8.rs`.

Status: **implemented and host/differential tested; Option-B Rust kernel module built and booted in QEMU with an in-kernel Rust-vs-C differential check; not yet replacing the C implementation and not counted as migrated coverage**.

## Why this is the first leaf candidate

CRC8 is small, deterministic, allocation-free, synchronization-free, endian-independent at the byte-slice level, and used by multiple driver families. It has no scheduler, memory-management, interrupt, or lifetime dependency. The C interface nevertheless requires a raw data pointer plus separate length, so a safe Rust slice interface removes a real memory-safety failure mode.

The initial source scan found 44 files referencing the CRC8 API or table macro outside the implementation/header, concentrated in IIO, hardware monitoring, MFD, audio, power, input, and other driver code. That count is lexical and requires configuration-aware validation before integration.

## Behavioural contract

- Table size is exactly 256 bytes.
- `populate_msb` implements reverse bit order generation.
- `populate_lsb` implements regular bit order generation.
- `crc8` is incremental: callers may chain the returned value across discontiguous byte ranges.
- Table indexing is modulo 256 by construction through `u8` XOR.
- No allocation, sleeping, locking, logging, or global state is required.

## Rust design

- Input is `&[u8]`, eliminating pointer/length mismatch.
- Tables are `[u8; 256]`, making size correctness compile-time enforced.
- Incremental state remains an explicit `u8` for ABI-compatible behaviour.
- Implementation uses no unsafe code and no external dependencies.

## Kernel integration options

### Option A — Rust implementation behind existing exported C symbols

Provide `crc8`, `crc8_populate_msb`, and `crc8_populate_lsb` through the existing kernel ABI while implementing logic in Rust. This preserves callers but requires careful FFI boundary design and symbol export integration.

### Option B — idiomatic Rust API for Rust drivers first

Expose the slice-based API to Rust drivers while retaining the C implementation for existing C callers. This reduces FFI risk but does not replace the upstream C implementation and therefore must not count as full migration.

### Selected path

Use Option B as the first integration experiment, then Option A only after Rust-for-Linux build integration, ABI checks, and differential KUnit coverage are established. This avoids claiming migration merely because a wrapper exists.

## Required validation before migration credit

1. Compile in a Rust-for-Linux enabled kernel configuration. **Done (Clang 18, Linux 7.3.7, `CONFIG_RUST=y`, `CONFIG_SAMPLE_RUST_CRC8=y`).**
2. Run deterministic vectors in KUnit or equivalent in-kernel tests. **Partially done: in-kernel init self-check runs the known vector and 64 generated cases; KUnit integration still pending.**
3. Differential-test Rust versus C implementations across generated corpora and representative driver packet sizes. **Done for host harness (48 configurations) and in-kernel differential check (64 cases); driver packet-size replay still pending.**
4. Compare generated code size and throughput for table generation and checksum loops. **Not done.**
5. Compile affected driver configurations as built-in and module where applicable. **Not done.**
6. Boot the test kernel in QEMU. **Done: kernel boots to an initramfs and reports the differential check result.**
7. Document remaining FFI ownership/lifetime assumptions if exported to C. **Pending for Option A; Option B module documents its FFI call safety comments in `integration/rust-crc8/rust_crc8.rs`.**

The experiment lives in `integration/rust-crc8/`; run `integration/rust-crc8/run_experiment.sh` after `scripts/fetch_sources.sh`, `apt` kernel build dependencies, `rustup component add rust-src`, and `cargo install bindgen-cli --locked`.

## Rollback

Retain the upstream C implementation until the Rust implementation passes the validation gates. No caller migration is required for the initial experiment.

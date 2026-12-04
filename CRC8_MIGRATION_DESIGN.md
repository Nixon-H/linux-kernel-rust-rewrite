# CRC8 Migration Design

## Candidate

Upstream implementation: Linux 7.3.7 `lib/crc/crc8.c` behind `include/linux/crc8.h`.

Repository implementation: `crates/kernel-core/src/crc8.rs`.

Status: **implemented and host/differential tested; not integrated into an upstream kernel build and not counted as migrated coverage**.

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

1. Compile in a Rust-for-Linux enabled kernel configuration.
2. Run deterministic vectors in KUnit or equivalent in-kernel tests.
3. Differential-test Rust versus C implementations across generated corpora and representative driver packet sizes.
4. Compare generated code size and throughput for table generation and checksum loops.
5. Compile affected driver configurations as built-in and module where applicable.
6. Boot the test kernel in QEMU.
7. Document remaining FFI ownership/lifetime assumptions if exported to C.

## Rollback

Retain the upstream C implementation until the Rust implementation passes the validation gates. No caller migration is required for the initial experiment.

## Implementation status update

The compatibility-shim design is implemented by `kernel-integration/migrations/0001-rust-only-crc-gcd-migration.patch`. Upstream C ABI symbols unconditionally dispatch to safe Rust implementations; there is no config-selected C fallback for migrated routines. QEMU/KUnit validation passed all migrated public-C-ABI CRC cases in the consolidated end-to-end gate; see `data/validation/rust-only-migration.txt`. Remaining gates are broader consumer validation, clean-cache reproducibility, and eventual subsystem expansion.

# Benchmarks

Comparative kernel microbenchmark evidence now exists for the migrated CRC8, CRC16, CRC-CCITT, and CRC ITU-T leaf implementations. It does not constitute subsystem or workload performance validation.

## CRC migration microbenchmarks — Linux 7.3.7 build #20

Two QEMU runs of the in-kernel KUnit benchmark reported `crc: pass:12 fail:0 skip:7 total:19` (the seven skips are optional upstream benchmark cases disabled by `CONFIG_CRC_BENCHMARK`). Full evidence: `data/validation/crc-benchmarks/comparative.txt`.

| Buffer/workload size | Comparative result across two QEMU runs |
| --- | --- |
| 64-byte CRC calls | Rust-backed ABI approximately 5-9% slower by time than the C reference |
| 1024-byte CRC buffers | approximately parity, within about 2% |
| 16384-byte CRC buffers | approximately parity, within about 3%; some measurements slightly favour the Rust-backed ABI |

Methodological boundary: the C baseline is an exact `noinline` in-harness reimplementation of the upstream table-driven algorithms in the same kernel, not a separately booted pre-migration kernel. These are leaf-function microbenchmarks only.

## Required baseline measurements

Before replacement, capture system-call latency, context switching, scheduling latency, memory allocation, page faults, memory bandwidth, storage throughput and latency, network throughput and TCP latency, filesystem throughput, interrupt latency, CPU use, power use, kernel memory footprint, and boot time.

## Comparison rules

- Use identical hardware/emulation, kernel configuration, compiler flags, workload, and measurement repetition.
- Publish raw results and environment details, not just ratios.
- Correctness precedes optimisation.
- Investigate regressions rather than hiding them.
- Do not treat host microbenchmarks of repository-owned primitives as kernel performance evidence.

## Current primitive verification

The initial CRC8, bitmap, ring-buffer, and error implementations passed 10/10 host unit tests, and deterministic CRC8 differential vectors matched the transcribed C reference. These tests establish only basic correctness, not kernel performance.

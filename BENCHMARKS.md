# Benchmarks

No migrated kernel component exists yet, so no comparative kernel benchmark result is claimed.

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

## 2026-12-04 CRC8 QEMU benchmark checkpoint

Environment: tiny x86-64 KUnit kernel under QEMU, one vCPU, 256 MiB memory, software emulation/no controlled bare-metal baseline. These are smoke measurements, not production benchmark results.

After fixing the benchmark harness zero-elapsed-time division defect, the benchmark-enabled run completed `pass:20 fail:0`. CRC8 MSB measurements for lengths 16–16384 were approximately 138–208 MB/s in this run; length 1 was below clock resolution. CRC8 LSB measurements were approximately 138–206 MB/s for lengths 16–16384. See `evidence/crc8/qemu-benchmark-fixed.log`. A rigorous C-vs-Rust comparison has not yet been performed.

## 2026-12-04 repeated CRC C/Rust KVM comparison

Environment: KVM-backed QEMU, x86-64, one vCPU, 256 MiB memory, host CPU 11th Gen Intel i5-11260H, Linux 7.3.7 tiny KUnit config. Three alternating boots per implementation; every run passed the CRC suite 20/20. Values below are median MB/s at length 16384:

| benchmark | C | Rust | range note |
|---|---:|---:|---|
| CRC8 MSB | 422 | 485 | Rust range 481–496, C range 372–434 |
| CRC8 LSB | 415 | 478 | Rust range 472–494, C range 399–421 |
| CRC7 BE | 406 | 487 | Rust range 461–500, C range 398–413 |
| CRC16 | 376 | 368 | Rust range 351–371, C range 368–385; overlapping/nearby, no regression conclusion |

These are smoke measurements only. Do not claim a general performance advantage. Raw logs and machine-readable medians are in `evidence/crc-family/`.

## 2026-12-04 module-mode expanded CRC benchmark

Environment: KVM-backed QEMU, x86-64, one vCPU, 256 MiB memory, Linux 7.3.7 tiny module-test config, single run. All six Rust CRC modules loaded and the complete C ABI CRC suite passed `26/26` with benchmarks enabled. Values are MB/s at length 16384:

| benchmark | Rust module-mode single run |
|---|---:|
| CRC8 MSB | 609 |
| CRC8 LSB | 605 |
| CRC7 BE | 599 |
| CRC16 | 450 |
| CRC-CCITT | 496 |
| CRC-ITU-T | 459 |

These numbers are not directly comparable to the earlier built-in repeated comparison because module mode/configuration differ. They are evidence of reasonable smoke performance and successful benchmark execution, not proof of superiority or absence of regressions. Raw data: `evidence/crc-family/qemu-rust-crc-leaf-module-bench.log` and `module-validation-summary.json`.

## 2026-12-04 fixed-point math benchmark status

No controlled performance comparison is claimed for `int_log`, `rational`, or `reciprocal_div`. The cloud validation established correctness and export ABI only. These helpers require a dedicated in-kernel microbenchmark with repeated C/Rust configurations before any performance conclusion can be recorded.

## 2026-12-06 — No measurements for ZCode waves

No C-vs-Rust benchmark has been run for the library/crypto waves. Wave evidence covers
correctness (build, KUnit/KTAP, exports, reconstruction) only; no performance parity is
claimed.

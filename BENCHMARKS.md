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

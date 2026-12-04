# Testing Strategy

## Levels

1. Host-side unit tests for dependency-free Rust primitives.
2. Rust-for-Linux integration builds once kernel bindings are introduced.
3. KUnit tests for migrated kernel components.
4. kselftest coverage for userspace-visible behaviour.
5. QEMU boot/integration tests for affected configurations.
6. KASAN, KCSAN, UBSAN, KFENCE, lockdep, sparse, smatch, Coccinelle, and compiler diagnostics as applicable.
7. syzkaller fuzzing for exposed syscall, filesystem, network, and driver interfaces.
8. Differential behaviour tests comparing Rust and C implementations.
9. Performance benchmarks before optimisation claims.

## Current verification

Implemented primitives have host-side Rust unit tests and QEMU/KUnit validation for the migrated CRC leaf functions. A generic-outline KASAN x86_64 QEMU run is documented in `data/validation/kasan/kunit.json`: after the project `sized_strscpy()` first-byte instrumentation fix, the suite passed 63/63 executable cases with 13 upstream/config skips and zero failures. No kselftest or syzkaller result is claimed yet.

## Defect remediation protocol

For each confirmed applicable defect: reproduce, identify root cause, design correction, implement, add regression coverage, run relevant tests/sanitizers/fuzzers, compare baseline behaviour, and document evidence. Do not close issues merely because code changed.

## Compatibility gates

System-call ABI, userspace ABI, filesystem formats, network protocols, driver interfaces, device-tree behaviour, ACPI behaviour, module interfaces, boot integration, and configuration compatibility must be explicitly evaluated for integration changes.


## Implemented CRC migration regression gate

`scripts/verify_crc_migrations.sh` is an executable target-environment regression gate for the current CRC migrations. It verifies the patch series against pristine Linux 7.3.7 files, rebuilds the kernel, checks public-C-ABI-to-Rust symbol delegation, boots QEMU, parses structured KUnit results, requires the migrated CRC tests and comparative benchmark case, and fails on missing/failing evidence. First end-to-end result: `verify_crc_migrations=pass` with `kunit_crc=pass:13 fail:0 skip:8 total:21`.

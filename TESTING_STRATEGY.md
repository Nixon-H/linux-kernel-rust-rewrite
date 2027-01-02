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

Implemented primitives are tested with host-side Rust unit tests (12/12). The CRC8 port is additionally compared against the transcribed C reference over deterministic vectors and a generated corpus. On 2027-01-02 a Rust-for-Linux enabled Linux 7.3.7 kernel with the CRC8 Option-B module was built with Clang 18 and booted in QEMU; the in-kernel differential check passed for 64 generated cases and the test initramfs reached userspace. No KUnit, kselftest, sanitizer, or syzkaller reproduction result is claimed yet.

## Defect remediation protocol

For each confirmed applicable defect: reproduce, identify root cause, design correction, implement, add regression coverage, run relevant tests/sanitizers/fuzzers, compare baseline behaviour, and document evidence. Do not close issues merely because code changed.

## Compatibility gates

System-call ABI, userspace ABI, filesystem formats, network protocols, driver interfaces, device-tree behaviour, ACPI behaviour, module interfaces, boot integration, and configuration compatibility must be explicitly evaluated for integration changes.

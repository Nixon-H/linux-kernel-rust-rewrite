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

Implemented primitives are tested with host-side Rust unit tests. No kernel boot, KUnit, sanitizer, or syzkaller result is claimed yet.

## Defect remediation protocol

For each confirmed applicable defect: reproduce, identify root cause, design correction, implement, add regression coverage, run relevant tests/sanitizers/fuzzers, compare baseline behaviour, and document evidence. Do not close issues merely because code changed.

## Compatibility gates

System-call ABI, userspace ABI, filesystem formats, network protocols, driver interfaces, device-tree behaviour, ACPI behaviour, module interfaces, boot integration, and configuration compatibility must be explicitly evaluated for integration changes.

## 2026-12-06 — Open test blockers (ZCode waves)

- Sanitizer boots (KASAN/KCSAN/UBSAN/KFENCE) and lockdep are still outstanding.
- Fuzzing (syzkaller/syzbot or equivalent) is still outstanding for the migrated
  interfaces.
- 32-bit and non-x86 builds/boots are still outstanding; arch acceleration remains
  generic-only.
- The scatterlist in-place AEAD paths are compile/export verified only; a KUnit vector
  is still required.
- No native IPsec/WireGuard-style consumer test has been run for the AEAD path.

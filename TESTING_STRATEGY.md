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

Implemented primitives are tested with host-side Rust unit tests. Kernel build and
KUnit boots are the primary gate for migrated kernel files (see evidence per wave).
KASAN and KCSAN boots were added on 2026-12-06 for the 13 migrated crypto/lib
suites; see `evidence/sanitizer-gate-20261206/EVIDENCE.md`. Syzkaller, UBSAN,
KFENCE, lockdep, sparse, smatch, Coccinelle, differential and benchmark results
are not claimed yet.

## Defect remediation protocol

For each confirmed applicable defect: reproduce, identify root cause, design correction, implement, add regression coverage, run relevant tests/sanitizers/fuzzers, compare baseline behaviour, and document evidence. Do not close issues merely because code changed.

## Compatibility gates

System-call ABI, userspace ABI, filesystem formats, network protocols, driver interfaces, device-tree behaviour, ACPI behaviour, module interfaces, boot integration, and configuration compatibility must be explicitly evaluated for integration changes.

## 2026-12-06 — Sanitizer gate results (KASAN, KCSAN)

Two kernels were built from the same base config, because `KCSAN` depends on
`!KASAN` in this tree. Both booted the 13 migrated suites with per-suite
`kunit.filter_glob`:

| Gate | Build | Suites | Tests | Sanitizer reports |
| --- | --- | --- | --- | --- |
| KASAN (`GENERIC`+`INLINE`) | `bzImage` `eb7b6b2c…` | 13/13 | 59/59 | 0 |
| KCSAN (selftest 3/3) | `bzImage` `5d6abd0f…` | 13/13 | 59/59 | 0 data races |

- KASAN instruments the Rust objects too (`-Zsanitizer=kernel-address` is
  exported through `RUSTFLAGS_KASAN`); `KernelAddressSanitizer initialized
  (generic)` appears in every boot log.
- KCSAN does **not** instrument Rust objects in this tree: `scripts/Makefile.kcsan`
  exports only `CFLAGS_KCSAN`, and Rust objects contain no TSan/KCSan references.
  The KCSAN pass is evidence for the C kernel and the C/Rust boundary, not for
  Rust memory accesses.
- Enabling KASAN also required `CONFIG_SYSFS=y`, which the minimal gate config
  did not set; new out-of-tree build dirs required `flex`/`bison` for kconfig.
- Full logs, configs, build logs and hashes:
  `evidence/sanitizer-gate-20261206/` (`EVIDENCE.md`, `SHA256SUMS`).
- Wave 12 (`sys_info`) was gated on four kernels: base 4/4 (+1 cfg skip),
  `SYSCTL=y` 5/5, KASAN 4/4 (+1 skip, 0 reports), KASAN+`SYSCTL=y` 5/5
  (0 reports); evidence in `evidence/wave12-sys-info/`.
- Wave 13 re-gated the same four kernels with LOCKDEP/TRACING tests (base 4/3
  skips, SYSCTL 5/2, KASAN 4/3, KASAN+SYSCTL 5/2) and added a TRACING boot that
  executes `ftrace_dump()` (5 pass/2 skips); LOCKDEP is compile-only because
  PROVE_LOCKING forces DEBUG_SPINLOCK and unrelated zeroed-spinlock Rust ports
  cannot build. Evidence: `evidence/wave13-sys-info-lockdep-tracing/`.
- Wave 14 staged 27 bulk drafts and gated them in one private-tree build with an
  automated revert loop: 1/27 compiled and booted (`timeconv`, KUnit 1/1,
  Tinsel PASS/high); the other 26 are recorded with their first rustc error in
  `evidence/wave14-batch14/batch14-failure-ledger.json`.

## 2026-12-06 — Remaining test blockers (ZCode waves)

- UBSAN, KFENCE, KMEMLEAK, lockdep, sparse, smatch and Coccinelle runs are still
  outstanding.
- Fuzzing (syzkaller/syzbot or equivalent) is still outstanding for the migrated
  interfaces; the sanitizer gate exercises KUnit vectors only.
- 32-bit and non-x86 builds/boots are still outstanding; arch acceleration remains
  generic-only.
- The scatterlist in-place AEAD paths now have four KUnit vectors (Wave 11:
  encrypt-matches-linear, round-trip, tampered-tag rejection, empty-plaintext
  `sg_copy_buffer` branch, 8/8 plain and under KASAN). Multi-entry scatterlists
  and tags split across entries remain uncovered.
- No native IPsec/WireGuard-style consumer test has been run for the AEAD path.
- No C-versus-Rust benchmark has been run for these files.

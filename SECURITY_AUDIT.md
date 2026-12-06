# Security Audit

## Current status

This is an inventory and audit framework checkpoint, not a completed security audit. No vulnerability is claimed newly discovered, fixed, or exploitable by this repository yet.

## Sources indexed

- Linux kernel project's public CVE repository at pinned commit `7e33dc624cf04166e2b418caa504da7e68401a4b`.
- Public syzbot upstream dashboard snapshot.
- Upstream Linux 7.3.7 source inventory.

## Initial risk observations

The historical kernel CVE corpus is dominated by memory-safety and availability categories relevant to Rust migration: use-after-free, out-of-bounds access, reference counting, locking/races, memory leaks, deadlocks, and denial-of-service outcomes. Driver, filesystem, and networking paths account for a large share of indexed program files. These observations motivate prioritisation but do not replace per-issue root-cause analysis.

## Audit workflow

1. Establish exact baseline applicability using fixed/vulnerable commit ranges.
2. Reproduce outstanding reports where reproducers exist.
3. Classify defects by root cause rather than crash signature alone.
4. Determine whether Rust ownership, lifetime, bounds, typing, or concurrency abstractions can eliminate the defect class.
5. Implement fixes/migrations with regression tests.
6. Run sanitizer/fuzzer evidence appropriate to the subsystem.
7. Maintain traceability from report to patch to verification.

## Disclosure policy

Only public/free vulnerability sources are used. Embargoed or restricted vulnerability information must remain confidential and must not be committed or published.

## 2026-12-06 — Open verification blockers (ZCode waves)

- A complete project-wide security scan has **not** been completed: the last pre-push
  Mimosa scan reported incomplete `library_source` coverage and partial `callgraph`
  coverage. No project-wide security claim is made.
- No KASAN, KCSAN, UBSAN, KFENCE or lockdep run has been performed for the migrated
  objects. All wave gates are plain x86_64 QEMU boots with `kunit.enable=1`.
- No syzkaller/syzbot reproduction or continuous fuzzing has been run against the
  migrated crypto/lib interfaces.
- Some composite `lib*` objects were force-linked because their Kconfig symbols are
  unset in the minimal gate config; the real `=y/m` link and module-load paths remain
  unverified.

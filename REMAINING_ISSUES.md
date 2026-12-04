# Remaining Issues and Blockers

## Current verified scope

Only six CRC leaf-library files have verified Rust replacements, and only within a tiny x86-64 Linux 7.3.7 KUnit/module configuration under KVM-backed QEMU. This is meaningful integration evidence but is extremely small relative to the full kernel.

## Not yet complete

- 65,934 upstream C/header/assembly implementation files still have no project Rust implementation.
- No core kernel, memory-management, scheduler, filesystem, networking, driver, security, virtualisation, or architecture subsystem has been migrated.
- CRC verification is limited to x86-64 and a tiny configuration; other architectures, broad distro configurations, and production workloads remain untested.
- Direct out-of-module consumers of the inline `crc_ccitt_byte`/`crc_itu_t_byte` table helpers have not been separately runtime-tested, although the data exports and table contents are verified.
- Performance measurements are smoke evidence only. CRC16 was slightly lower in one repeated built-in comparison with nearby/overlapping ranges; stronger controlled measurements are needed.
- The CRC benchmark harness zero-time division is locally fixed and verified, but it has not been upstreamed or compared against upstream mainline.
- CRC4 edge-case UB/OOB hardening exists only in the Rust implementation; the C fallback remains upstream-equivalent for fallback compatibility.
- No CVE or syzbot security defect has been reproduced and fixed by this project yet.
- Syzbot detail enrichment remains incomplete because the public dashboard rate-limited the initial pass.
- Symbol-level call graphs and configuration-dependent reachability remain unimplemented; dependency analysis is include-level.
- Continuous fuzzing, KASAN/KCSAN/UBSAN validation, and broad kselftest integration are not yet operational.
- Devin cloud agents remain unavailable because the organization is out of quota.
- Disk space remains severely constrained (about 1.5 GiB free during the latest build), limiting parallel build trees and large-scale validation.

## Exact next actions

1. Commit the verified six-file CRC leaf checkpoint.
2. Choose the next leaf-library migration slice with low coupling and strong in-kernel tests; candidates must be evaluated rather than mechanically transliterated.
3. Add direct module-consumer tests for exported CRC table inline helpers if feasible.
4. Improve benchmark methodology with controlled repeated built-in vs module comparisons.
5. Resume syzbot detail enrichment and reproduce the highest-priority candidates in `data/actionable_syzbot_candidates.json`.
6. Generate configuration-specific `compile_commands.json` and symbol-level call graphs for the next migration candidates.
7. Clean obsolete build artifacts or move large caches before expanding validation, because disk space is a genuine blocker.

# Remaining Issues and Blockers

## Current verified scope

Only six CRC leaf-library files, seven math leaf-library files, and two generic sorting files have verified Rust replacements, and only within a tiny x86-64 Linux 7.3.7 KUnit/module configuration under KVM-backed QEMU. This is meaningful integration evidence but is extremely small relative to the full kernel.

## Not yet complete

- 65,925 upstream C/header/assembly implementation files still have no project Rust implementation.
- No core kernel, memory-management, scheduler, filesystem, networking, driver, security, virtualisation, or architecture subsystem has been migrated.
- Earlier CRC/math migrations still contain transitional C fallback implementations and C export shims; the pure-Rust sorting export mechanism must be retrofitted or each remaining artifact explicitly justified.
- CRC verification is limited to x86-64 and a tiny configuration; other architectures, broad distro configurations, and production workloads remain untested.
- Direct out-of-module consumers of the inline `crc_ccitt_byte`/`crc_itu_t_byte` table helpers have not been separately runtime-tested, although the data exports and table contents are verified.
- Performance measurements are smoke evidence only. CRC16 was slightly lower in one repeated built-in comparison with nearby/overlapping ranges; stronger controlled measurements are needed.
- The CRC benchmark harness zero-time division is locally fixed and verified, but it has not been upstreamed or compared against upstream mainline.
- CRC4 edge-case UB/OOB hardening exists only in the Rust implementation; the C fallback remains upstream-equivalent for fallback compatibility.
- No CVE or syzbot security defect has been reproduced and fixed by this project yet.
- Syzbot detail enrichment remains incomplete because the public dashboard rate-limited the initial pass.
- Symbol-level call graphs and configuration-dependent reachability remain unimplemented; dependency analysis is include-level.
- Continuous fuzzing, KASAN/KCSAN/UBSAN validation, and broad kselftest integration are not yet operational.
- Heavy build execution has moved into the existing Devin cloud VM, but only one pre-existing cloud session VM is being used; no additional cloud session capacity is assumed. aarch64 runtime validation remains blocked because `qemu-system-aarch64` is not installed in that environment.

## Exact next actions

1. Benchmark the math helpers or document why arithmetic microbenchmarks are not yet meaningful in the current harness.
2. Add direct module-consumer tests for exported CRC table inline helpers if feasible.
3. Improve benchmark methodology with controlled repeated built-in vs module comparisons.
4. Resume syzbot detail enrichment and reproduce the highest-priority candidates in `data/actionable_syzbot_candidates.json`.
5. Generate configuration-specific `compile_commands.json` and symbol-level call graphs for the next migration candidates.
6. Keep large source/build/test artifacts in the cloud VM and avoid re-expanding local storage use.

## Current local checkpoint

The cloud working branch is `devin/local-continuation-kernel-integration`. Fifteen leaf/library files are verified in the narrow x86-64 scope after the fixed-point/rational/reciprocal slice. Nothing has been pushed in this continuation; pushing or updating PR #1 still requires explicit user confirmation.

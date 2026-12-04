# Remaining Issues and Blockers

## Not yet complete

- No Linux subsystem has been migrated.
- No kernel boot integration exists yet.
- No Rust-for-Linux in-tree build integration exists yet.
- No KUnit, kselftest, sanitizer, QEMU, fuzzing, or performance result exists yet.
- Syzbot reports are indexed; only 30 detail records were enriched before the public dashboard rate limit, and none is reproduced or root-caused.
- Kernel CVE records are indexed but applicability to the exact baseline requires commit-range analysis.
- Include-level dependency extraction is implemented, but symbol-level call graphs and configuration-dependent reachability are not yet implemented.
- Architecture-specific migration constraints are not yet analysed.

## Genuine scale constraint

A complete Linux rewrite and remediation programme is a multi-year operating-system engineering effort. This repository currently provides the initial verifiable checkpoint, tooling, inventory pipeline, and implementation foundation; it must proceed incrementally rather than claim completion.

## Exact next actions

1. Generate configuration-specific `compile_commands.json` and symbol-level call graphs for `lib/`, `mm/`, `kernel/`, and `fs/` using free tooling.
2. Implement the Option-B Rust-driver integration experiment described in `CRC8_MIGRATION_DESIGN.md`.
3. Build a Rust-for-Linux enabled upstream kernel in QEMU.
4. Resume polite incremental syzbot detail enrichment with `scripts/enrich_syzbot.py`, then reproduce the highest-priority candidates in `data/actionable_syzbot_candidates.json`.
5. Extend CRC8 differential testing from deterministic vectors to property-based/generated corpora and integrate it into kernel-build validation.

## 2026-12-04 checkpoint additions

- 65,937 upstream C/header/assembly implementation files still have no project Rust implementation.
- CRC8 is verified only in a tiny x86-64 KUnit configuration; module mode, other architectures, broader configurations, and production workloads remain untested.
- The CRC benchmark harness zero-time division is locally fixed and verified, but it has not been upstreamed or compared against upstream mainline.
- No CVE or syzbot security defect has been reproduced and fixed by this project yet.
- Devin cloud agents remain unavailable because the organization is out of quota.
- Disk space remains severely constrained (about 4.7 GiB free during the first build).

## 2026-12-04 CRC-family checkpoint additions

- CRC7/CRC8/CRC16 verification remains limited to built-in x86-64 tiny KUnit kernels under QEMU/KVM.
- CRC16 median throughput was slightly lower in Rust but with nearby/overlapping ranges; stronger controlled measurements are needed before any regression conclusion.
- Module-mode linking and non-x86 builds remain untested for all CRC migrations.
- 65,937 C/header/assembly implementation files remain unstarted.

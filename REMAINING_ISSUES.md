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

# Remaining Issues and Blockers

## Not yet complete

- No complete Linux subsystem has been migrated; CRC8 is only a leaf-library implementation migration, not a subsystem migration.
- The upstream CRC8 C ABI now dispatches to safe Rust when `CONFIG_RUST_CRC8_ABI=y` and passed in-kernel C ABI KUnit validation under QEMU, but a thin C compatibility shim remains and C consumers are not exhaustively validated.
- No kselftest, sanitizer, fuzzing, or performance result exists yet.
- Syzbot reports are indexed; only 30 detail records were enriched before the public dashboard rate limit. One em28xx candidate is root-caused and targeted-control validated, but exact syzbot nth=22 reproduction remains inconclusive; all three initially collected high-priority candidates now have documented dispositions; broader syzbot enrichment remains incomplete.
- Kernel CVE records are indexed but applicability to the exact baseline requires commit-range analysis.
- Include-level dependency extraction is implemented, but symbol-level call graphs and configuration-dependent reachability are not yet implemented.
- Architecture-specific migration constraints are not yet analysed.

## Genuine scale constraint

A complete Linux rewrite and remediation programme is a multi-year operating-system engineering effort. This repository currently provides the initial verifiable checkpoint, tooling, inventory pipeline, and implementation foundation; it must proceed incrementally rather than claim completion.

## Exact next actions

1. Generate configuration-specific `compile_commands.json` and symbol-level call graphs for `lib/`, `mm/`, `kernel/`, and `fs/` using free tooling.
2. Perform a clean-cache reproducibility rehearsal of `scripts/prepare_kernel_toolchain.sh`, `scripts/prepare_qemu.sh`, `scripts/build_kernel.sh`, and `scripts/run_qemu_kunit.sh`.
3. Resume polite incremental syzbot detail enrichment with `scripts/enrich_syzbot.py`, then reproduce the highest-priority candidates in `data/actionable_syzbot_candidates.json`.
4. Benchmark migrated CRC8 against the pre-migration C implementation and extend differential testing from deterministic vectors to generated corpora.
5. Broaden syzbot detail enrichment and select the next dependency-graph leaf migration using the validated C-ABI migration pattern.

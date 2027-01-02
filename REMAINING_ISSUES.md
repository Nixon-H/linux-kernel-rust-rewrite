# Remaining Issues and Blockers

## Completed in the 2027-01-02 checkpoint

- Option-B Rust-for-Linux integration experiment for CRC8 built and booted in QEMU (Rust-vs-C differential check passed in-kernel; C remains the production implementation).
- Rust-for-Linux enabled Linux 7.3.7 kernel built with Clang 18 and booted with an initramfs under QEMU.
- Configuration-specific `compile_commands.json` generated for the Clang build; summarised for `lib/`, `mm/`, `kernel/`, and `fs/`.
- Symbol-level call graph extracted for the same directories (`data/call_graph_summary.json`, `data/call_graph.jsonl.gz`).
- CRC8 host differential harness extended to generated corpora and chunked incremental checks; property tests added to the Rust crate.
- Syzbot detail enrichment resumed from 30 to 250 records and the actionable candidate queue regenerated to 50 entries.

## Not yet complete

- No Linux subsystem has been migrated; the Rust CRC8 code runs in a sample module, not as a replacement for `lib/crc/crc8.c`.
- No KUnit/kselftest suite or sanitizer (KASAN/KCSAN) result exists yet.
- Syzbot candidates are indexed and detail-enriched, but none has been reproduced or root-caused in a locally built kernel.
- Kernel CVE records are indexed but applicability to the exact baseline requires commit-range analysis.
- The symbol-level call graph is lexical and not configuration-aware: macro-generated calls, indirect calls, and calls outside the four scanned directories remain unresolved.
- The unsafe audit still counts lexical tokens rather than parsing Rust syntax.
- Architecture-specific migration constraints are not yet analysed.

## Genuine scale constraint

A complete Linux rewrite and remediation programme is a multi-year operating-system engineering effort. This repository provides a verifiable checkpoint, tooling, inventory pipeline, and an in-kernel integration experiment; it must proceed incrementally rather than claim completion.

## Exact next actions

1. Reproduce the highest-priority candidates in `data/actionable_syzbot_candidates.json` against a locally built kernel (start with the top C-reproducer records) and record root-cause findings.
2. Extend the symbol-level call graph with configuration-aware compile-command analysis and include additional directories (drivers, net).
3. Add KUnit coverage for the Rust CRC8 module and compare into the kernel's KUnit runner.
4. Parse upstream Rust with a syntax-aware parser to replace the lexical unsafe-token count.
5. Add KASAN/KCSAN build and boot runs for the Option-B experiment.

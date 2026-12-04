# Remaining Issues and Blockers

## Not yet complete

- No complete Linux subsystem has been migrated; CRC4/CRC7/CRC8/CRC16/CRC-ITU-T/CRC-CCITT/gcd are leaf-library implementation migrations, not subsystem migrations.
- The upstream CRC, CRC byte-helper, and gcd C ABIs now unconditionally dispatch to safe Rust with no config-selected C fallback implementation and passed in-kernel C ABI KUnit validation under QEMU, but thin C compatibility shims/exported CRC data-table ABI objects remain and C consumers are not exhaustively validated.
- No kselftest or fuzzing result exists yet. KASAN infrastructure now builds and boots, and the x86_64 generic-outline KUnit suite is clean after the project `sized_strscpy()` first-byte instrumentation fix (`63 pass, 13 skip, 0 fail`). CRC comparative microbenchmark evidence exists, but broader performance validation does not.
- Syzbot reports are indexed; 50 detail records have been enriched without rate limiting. One em28xx candidate is root-caused and targeted-control validated, but exact syzbot nth=22 reproduction remains inconclusive; all three initially collected high-priority candidates have documented dispositions; the UAC2 `build_fu_desc` candidate now has a targeted conservative fix and patched regression validation, but exact syzbot kmemleak reproduction remains nondeterministic/inconclusive and full per-instance refactoring remains open; the RDS zerocopy leak is reproduced/fixed with positive and negative QEMU controls but still lacks upstream review; broader syzbot enrichment remains incomplete.
- Kernel CVE records are indexed but applicability to the exact baseline requires commit-range analysis.
- Include-level dependency extraction is implemented, but symbol-level call graphs and configuration-dependent reachability are not yet implemented.
- Architecture-specific migration constraints are not yet analysed.

## Genuine scale constraint

A complete Linux rewrite and remediation programme is a multi-year operating-system engineering effort. This repository currently provides the initial verifiable checkpoint, tooling, inventory pipeline, and implementation foundation; it must proceed incrementally rather than claim completion.

## Exact next actions

1. Generate configuration-specific `compile_commands.json` and symbol-level call graphs for `lib/`, `mm/`, `kernel/`, and `fs/` using free tooling.
2. Perform a clean-cache reproducibility rehearsal of `scripts/prepare_kernel_toolchain.sh`, `scripts/prepare_qemu.sh`, `scripts/build_kernel.sh`, and `scripts/run_qemu_kunit.sh`.
3. Resume polite incremental syzbot detail enrichment with `scripts/enrich_syzbot.py`, then reproduce the highest-priority candidates in `data/actionable_syzbot_candidates.json`.
4. Extend comparative performance benchmarking beyond CRC leaf microbenchmarks, including gcd and broader kernel workloads where feasible, and extend differential testing from deterministic vectors to generated corpora.
5. Integrate kernel/QEMU regression gates into free CI where feasible, investigate Rust sanitizer instrumentation semantics, and expand fuzzing/kselftest/ABI-validation coverage.

### WireGuard/macvtap lock inversion validation limitation
The QEMU positive control reproduces the lockdep lock-order warning for `syzbot-fc3b1b923a16043b9d3c`, not a full system hang. The upstream destructor fix is validated by negative control, but broader tap/vhost-net regression tests and independent upstream review are not yet performed.

### JFS rmdir validation limitation
The `jfs_rmdir` positive/negative controls validate the corrupted-link-count reproducer only. The project-authored validation fix has no upstream review, and broader JFS xfstests/fsck regression coverage remains outstanding.

### NTFS3/iomap validation limitation
The `iomap_release_folio` fix is validated only through the targeted timing-dependent race reproducer. It lacks upstream review, compressed-NTFS validation, and broader xfstests coverage; negative control repetition reduces but does not eliminate race nondeterminism.

### F2FS qdata validation limitation
The `f2fs_put_super` fix is validated with a controlled-race Rust reproducer rather than byte-for-byte generated syzkaller execution. It is adapted from an upstream-submitted candidate but lacks upstream review/acceptance, xfstests coverage, and broader quota/f2fs regression validation. The corrupted image intentionally produces unrelated write/checkpoint noise.

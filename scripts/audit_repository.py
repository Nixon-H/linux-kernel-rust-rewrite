#!/usr/bin/env python3
"""Generate the repository file audit and master completion matrix.

The audit is deliberately conservative: a file is VERIFIED only when executable or reviewable
evidence currently exists for its own narrow purpose. Project-wide objectives remain incomplete
until target-environment evidence exists.
"""

from __future__ import annotations

import argparse
import gzip
import hashlib
import json
import shlex
import subprocess
from datetime import datetime, timezone
from pathlib import Path

STATUSES = ("NOT_STARTED", "IN_PROGRESS", "IMPLEMENTED", "TESTING", "VERIFIED", "BLOCKED", "NOT_APPLICABLE")
REQUIRED_DELIVERABLES = [
    "PROJECT_OVERVIEW.md",
    "KERNEL_ARCHITECTURE.md",
    "RUST_MIGRATION_ROADMAP.md",
    "RUST_COVERAGE.md",
    "BUG_DATABASE.md",
    "SECURITY_AUDIT.md",
    "UNSAFE_AUDIT.md",
    "COMPATIBILITY_MATRIX.md",
    "TESTING_STRATEGY.md",
    "BENCHMARKS.md",
    "IMPLEMENTATION_LOG.md",
    "REMAINING_ISSUES.md",
]

DOC_STATUS = {
    "status": "IN_PROGRESS",
    "evidence": "Exists and was reviewed for consistency with the current checkpoint; not complete relative to the full mission.",
    "outstanding": "Must be updated as implementation, target-environment validation, benchmarks, and defect dispositions become available.",
    "next_action": "Reconcile after each implementation/verification cycle.",
}

ANNOTATIONS = {
    "crates/kernel-core/src/crc8.rs": {
        "status": "TESTING",
        "evidence": "Host unit tests pass; deterministic C/Rust differential vectors match; equivalent kernel integration passed 3/3 rust_crc8 KUnit tests under QEMU.",
        "outstanding": "No upstream C ABI export replacement, subsystem-wide adoption, or performance comparison.",
        "next_action": "Evaluate C callers/ABI strategy and select the next dependency-graph leaf migration.",
    },
    "crates/kernel-core/src/bitmap.rs": {
        "status": "TESTING",
        "evidence": "Host unit tests plus a deterministic generated 2048-step word-model stress test cover set/get/clear, bounds rejection, first-zero ordering, and capacity behaviour.",
        "outstanding": "No kernel integration, concurrency semantics, or comparison with upstream bitmap/find-bit behaviour.",
        "next_action": "Define whether this is a primitive or migration candidate and compare against the in-kernel bitmap abstraction.",
    },
    "crates/kernel-core/src/ring_buffer.rs": {
        "status": "TESTING",
        "evidence": "Host unit tests, a deterministic generated VecDeque-model stress test, and drop-count verification cover FIFO ordering, full behaviour, wraparound, and ownership cleanup.",
        "outstanding": "No kernel integration or concurrency semantics.",
        "next_action": "Document single-producer/single-consumer constraints before kernel use.",
    },
    "crates/kernel-core/src/error.rs": {
        "status": "TESTING",
        "evidence": "Host unit test verifies Linux negative errno representation for EINVAL.",
        "outstanding": "Only a small errno subset exists; values need systematic validation against upstream errno headers.",
        "next_action": "Generate errno tests from upstream include/uapi/asm-generic/errno*.h.",
    },
    "crates/kernel-core/src/lib.rs": {
        "status": "TESTING",
        "evidence": "Compiles as part of cargo test/check/clippy with unsafe code forbidden.",
        "outstanding": "Public API surface is minimal and not yet integrated with Rust-for-Linux.",
        "next_action": "Stabilise interfaces only after kernel integration requirements are known.",
    },
    "crates/kernel-core/src/bin/crc8diff.rs": {
        "status": "VERIFIED",
        "evidence": "Compiles and its deterministic output matches the transcribed C reference through scripts/differential_crc8.sh.",
        "outstanding": "Only fixed deterministic vectors are generated; broader generated corpora remain.",
        "next_action": "Extend to generated corpora while preserving reproducibility.",
    },
    "tests/reference/crc8_reference.c": {
        "status": "VERIFIED",
        "evidence": "Compiles with cc -std=c11 -O2 -Wall -Wextra -Werror and differential output matches Rust.",
        "outstanding": "It is a transcribed harness rather than the original kernel object built in-tree.",
        "next_action": "Replace or supplement with in-kernel KUnit comparison after build integration.",
    },
    "kernel-integration/rust/kernel/crc8.rs": {
        "status": "VERIFIED",
        "evidence": "Compiled into Linux 7.3.7 rust/kernel.o; rust_crc8 KUnit passed 3/3, and the upstream CRC8 C ABI KUnit tests passed 2/2 through Rust-backed crc8()/table-generation symbols under QEMU.",
        "outstanding": "Leaf-component implementation migration only; a thin C ABI shim remains and consumers/performance are not exhaustively validated.",
        "next_action": "Benchmark against the C implementation and migrate the next dependency-graph leaf component.",
    },
    "kernel-integration/migrations/0001-rust-only-crc-gcd-migration.patch": {
        "status": "VERIFIED",
        "evidence": "Pristine-file patch rehearsal, kernel builds #36/#37, direct ABI-to-Rust delegation checks, QEMU CRC KUnit 14/14 with zero failures, gcd KUnit 11/11 plus rust_gcd 3/3, and host verification passed; no CONFIG_RUST_*_ABI fallback symbols remain.",
        "outstanding": "Validated only as leaf functions behind thin ABI shims; exported CRC data tables remain C ABI objects and consumers/workloads are not exhaustively validated.",
        "next_action": "Continue leaf-component migration without reintroducing C fallback implementations and expand consumer/performance validation.",
    },
    "kernel-integration/migrations/0001-crc8-c-abi-rust.patch": {
        "status": "VERIFIED",
        "evidence": "Applies cleanly to pristine Linux 7.3.7 file copies; resulting kernel build #16 passed crc8_msb_test and crc8_lsb_test through the public C ABI in QEMU.",
        "outstanding": "Does not remove the thin C ABI shim or migrate the rest of lib/crc; performance and exhaustive consumer validation remain.",
        "next_action": "Benchmark and use as the first reversible C-ABI migration pattern.",
    },
    "kernel-integration/migrations/0002-crc16-c-abi-rust.patch": {
        "status": "VERIFIED",
        "evidence": "Applies after the CRC8 migration to pristine Linux 7.3.7 file copies; resulting kernel build #17 passed crc16_test through the public C ABI in QEMU.",
        "outstanding": "Does not remove the thin C ABI shim or migrate the rest of lib/crc; performance and exhaustive consumer validation remain.",
        "next_action": "Benchmark and continue migrating remaining CRC leaf components.",
    },
    "data/validation/crc16/rust-abi.txt": {
        "status": "VERIFIED",
        "evidence": "Records configuration, symbol/disassembly delegation evidence, QEMU exit status, and crc16_test passage within crc: pass:9 fail:0 skip:0 total:9.",
        "outstanding": "Evidence extract is concise; full serial log and performance measurements are not included.",
        "next_action": "Preserve with future benchmark and regression-boot evidence.",
    },
    "kernel-integration/migrations/0003-crc-itu-t-c-abi-rust.patch": {
        "status": "VERIFIED",
        "evidence": "Applies after prior CRC migrations to pristine Linux 7.3.7 file copies; resulting kernel build #18 passed crc_itu_t_test through the public C ABI in QEMU.",
        "outstanding": "The exported crc_itu_t_table remains a C data ABI object; thin shim, consumer validation, and performance work remain.",
        "next_action": "Benchmark and continue migrating remaining CRC leaf components.",
    },
    "kernel-integration/rust/kernel/crc_itu_t.rs": {
        "status": "VERIFIED",
        "evidence": "Compiled into Linux 7.3.7 rust/kernel.o; rust_crc_itu_t KUnit passed 3/3 and public-C-ABI crc_itu_t_test passed in QEMU.",
        "outstanding": "Leaf-component implementation migration only; exported data table and consumers are not fully migrated/validated.",
        "next_action": "Use as evidence for the CRC migration pattern and benchmark before broader claims.",
    },
    "data/validation/crc-itu-t/rust-abi.txt": {
        "status": "VERIFIED",
        "evidence": "Records configuration, symbol/disassembly delegation evidence, QEMU exit status, crc_itu_t_test passage, and rust_crc_itu_t pass:3 fail:0 evidence.",
        "outstanding": "Evidence extract is concise; full serial log and performance measurements are not included.",
        "next_action": "Preserve with future benchmark and regression-boot evidence.",
    },
    "kernel-integration/migrations/0004-crc-ccitt-c-abi-rust.patch": {
        "status": "VERIFIED",
        "evidence": "Applies after prior CRC migrations to pristine Linux 7.3.7 file copies; resulting kernel build #19 passed crc_ccitt_test through the public C ABI in QEMU.",
        "outstanding": "The exported crc_ccitt_table remains a C data ABI object; thin shim, consumer validation, and performance work remain.",
        "next_action": "Benchmark and continue migrating remaining CRC leaf components.",
    },
    "kernel-integration/rust/kernel/crc_ccitt.rs": {
        "status": "VERIFIED",
        "evidence": "Compiled into Linux 7.3.7 rust/kernel.o; rust_crc_ccitt KUnit passed 3/3 and public-C-ABI crc_ccitt_test passed in QEMU.",
        "outstanding": "Leaf-component implementation migration only; exported data table and consumers are not fully migrated/validated.",
        "next_action": "Use as evidence for the CRC migration pattern and benchmark before broader claims.",
    },
    "data/validation/crc-ccitt/rust-abi.txt": {
        "status": "VERIFIED",
        "evidence": "Records configuration, symbol/disassembly delegation evidence, QEMU exit status, crc_ccitt_test passage, and rust_crc_ccitt pass:3 fail:0 evidence.",
        "outstanding": "Evidence extract is concise; full serial log and performance measurements are not included.",
        "next_action": "Preserve with future benchmark and regression-boot evidence.",
    },
    "kernel-integration/migrations/0005-crc-migration-benchmarks.patch": {
        "status": "VERIFIED",
        "evidence": "Linux 7.3.7 build #20 booted twice in QEMU; crc suite passed 12/12 with comparative throughput recorded for four migrated CRC ABIs.",
        "outstanding": "Same-kernel in-harness C reference rather than separate pre-migration kernel; leaf microbenchmarks only, no workload performance validation.",
        "next_action": "Add repeatable benchmark automation and broaden performance coverage as migrations expand.",
    },
    "data/validation/crc-benchmarks/comparative.txt": {
        "status": "VERIFIED",
        "evidence": "Records two QEMU runs with pass:12 fail:0 and length-specific C-vs-Rust-backed ABI throughput for CRC8, CRC16, CRC-CCITT, and CRC ITU-T.",
        "outstanding": "Two runs only; QEMU microbenchmark variability and lack of separate pre-migration kernel remain documented limitations.",
        "next_action": "Repeat in regression automation and preserve raw serial logs for future benchmark comparisons.",
    },
    "kernel-integration/migrations/0006-crc7-c-abi-rust.patch": {
        "status": "VERIFIED",
        "evidence": "Applies after prior CRC migrations to pristine Linux 7.3.7 file copies; resulting kernel build #21 passed upstream crc7_be_test through the public C ABI in QEMU.",
        "outstanding": "Thin shim, consumer validation, and CRC7-specific performance work remain.",
        "next_action": "Benchmark CRC7 if needed and continue migrating remaining CRC leaf components.",
    },
    "kernel-integration/rust/kernel/crc7.rs": {
        "status": "VERIFIED",
        "evidence": "Compiled into Linux 7.3.7 rust/kernel.o; rust_crc7 KUnit passed 3/3 and upstream public-C-ABI crc7_be_test passed in QEMU.",
        "outstanding": "Leaf-component implementation migration only; consumers are not exhaustively validated.",
        "next_action": "Use as evidence for the CRC migration pattern and extend benchmarks if CRC7 is performance-sensitive.",
    },
    "data/validation/crc7/rust-abi.txt": {
        "status": "VERIFIED",
        "evidence": "Records configuration, symbol/disassembly delegation evidence, QEMU exit status, crc7_be_test passage, and rust_crc7 pass:3 fail:0 evidence.",
        "outstanding": "Evidence extract is concise; full serial log is not included.",
        "next_action": "Preserve with future regression-boot evidence.",
    },
    "kernel-integration/migrations/0007-crc4-c-abi-rust.patch": {
        "status": "VERIFIED",
        "evidence": "Applies after prior CRC migrations to pristine Linux 7.3.7 file copies; verify_crc_migrations.sh passed the resulting kernel build, direct rust_crc4 delegation check, and QEMU crc4_test validation.",
        "outstanding": "Thin shim, consumer validation, and CRC4-specific performance work remain.",
        "next_action": "Continue migrating remaining CRC leaf components and extend benchmarks if CRC4 is performance-sensitive.",
    },
    "kernel-integration/rust/kernel/crc4.rs": {
        "status": "VERIFIED",
        "evidence": "Compiled into Linux 7.3.7 rust/kernel.o; public C ABI crc4_test passed through rust_crc4 in the end-to-end QEMU regression run.",
        "outstanding": "Leaf-component implementation migration only; consumers are not exhaustively validated.",
        "next_action": "Use as evidence for the CRC migration pattern and preserve future regression evidence.",
    },
    "data/validation/crc4/rust-abi.txt": {
        "status": "VERIFIED",
        "evidence": "Records the final end-to-end verify_crc_migrations result including crc4_test, pass:14 fail:0 skip:8 total:22, ABI delegation, and benchmark-output requirements.",
        "outstanding": "Evidence extract is concise; full serial log is not included.",
        "next_action": "Preserve with future regression-boot evidence.",
    },
    "kernel-integration/fixes/0004-usb-gadget-uac2-single-instance.patch": {
        "status": "TESTING",
        "evidence": "Patched QEMU regression rejected concurrent UAC2 instances with EBUSY and verified that a fresh single-instance gadget still bound and unbound successfully.",
        "outstanding": "Exact syzbot kmemleak reproduction is nondeterministic/inconclusive; patch is a singleton guard, not complete multi-instance refactoring or upstream-reviewed work.",
        "next_action": "Track upstream design/review and evaluate a full per-instance descriptor-state refactor.",
    },
    "scripts/run_qemu_uac2_multi_instance.sh": {
        "status": "VERIFIED",
        "evidence": "Targeted runner produced patched rc=0 evidence and unpatched positive-control evidence that two linked UAC2 instances were accepted.",
        "outstanding": "Kmemleak remains conservative/nondeterministic, so the runner cannot alone prove absence or presence of the exact leak in every run.",
        "next_action": "Keep as regression control alongside more deterministic allocation tracking if available.",
    },
    "data/validation/uac2/patched-multi-instance.txt": {
        "status": "VERIFIED",
        "evidence": "Records rc=0 patched validation: second UAC2 instance rejected with the explicit diagnostic and fresh single-instance bind/unbind passed.",
        "outstanding": "Behavioral regression only; no upstream review or complete multi-instance support.",
        "next_action": "Repeat after future UAC2 changes.",
    },
    "data/validation/uac2/unpatched-multi-instance.log": {
        "status": "VERIFIED",
        "evidence": "Records the unpatched kernel accepting two linked UAC2 instances and repeated bind/unbind cycles; kmemleak stayed silent in this run.",
        "outstanding": "This is positive control for the multi-instance trigger, not deterministic kmemleak reproduction.",
        "next_action": "Use together with static source root-cause analysis; do not overclaim exact syzbot reproduction.",
    },
    "kernel-integration/fixes/0005-kasan-strscpy-first-byte-check.patch": {
        "status": "VERIFIED",
        "evidence": "Patched KASAN kernel build #2 contained a direct __kasan_check_read call in sized_strscpy and QEMU KUnit reported kasan pass:63 fail:0 skip:13 total:76.",
        "outstanding": "x86_64 generic-outline validation only; upstream review/submission and other sanitizer modes remain.",
        "next_action": "Track upstream feasibility and continue broader sanitizer/fuzzing infrastructure.",
    },
    "data/validation/kasan/strscpy-fix.txt": {
        "status": "VERIFIED",
        "evidence": "Records disassembly evidence for __kasan_check_read, qemu_exit=0, qemu_boot=pass, and kasan pass:63 fail:0 skip:13 total:76.",
        "outstanding": "Evidence extract is concise; full serial log is generated and not committed.",
        "next_action": "Repeat after kernel or sanitizer configuration changes.",
    },
    "kernel-integration/migrations/0008-gcd-c-abi-rust.patch": {
        "status": "VERIFIED",
        "evidence": "Applies after prior migrations; verify_gcd_migration.sh passed the resulting kernel build, direct rust_gcd delegation check, upstream gcd_test 11/11, and rust_gcd 3/3 QEMU validation.",
        "outstanding": "Thin shim/static-key compatibility remains; performance and exhaustive consumer validation remain.",
        "next_action": "Continue migrating additional leaf math/library components and add performance comparisons where meaningful.",
    },
    "kernel-integration/rust/kernel/gcd.rs": {
        "status": "VERIFIED",
        "evidence": "Compiled into Linux 7.3.7 rust/kernel.o; public C ABI gcd_test passed 11/11 through rust_gcd and idiomatic rust_gcd KUnit passed 3/3 in QEMU.",
        "outstanding": "Leaf-component implementation migration only; consumers are not exhaustively validated.",
        "next_action": "Use as evidence for non-CRC leaf migration and preserve future regression evidence.",
    },
    "data/validation/gcd/rust-abi.txt": {
        "status": "VERIFIED",
        "evidence": "Records CONFIG_RUST_GCD_ABI=y, direct gcd->rust_gcd disassembly, verify_gcd_migration=pass, gcd_test 11/11, rust_gcd 3/3, qemu_exit=0, and qemu_boot=pass.",
        "outstanding": "Evidence extract is concise; full serial log is not committed.",
        "next_action": "Preserve with future regression-boot evidence.",
    },
    "scripts/verify_gcd_migration.sh": {
        "status": "VERIFIED",
        "evidence": "Completed end-to-end with verify_gcd_migration=pass, including build, direct ABI delegation, QEMU boot, and parsed gcd/rust_gcd KUnit requirements.",
        "outstanding": "Does not yet perform a pristine-file patch rehearsal comparable to the CRC verifier.",
        "next_action": "Generalise migration regression automation and integrate into CI where feasible.",
    },
    "scripts/apply_kernel_migrations.sh": {
        "status": "VERIFIED",
        "evidence": "Applied the CRC8 migration patch idempotently in the build used for Linux 7.3.7 build #16 and QEMU CRC8 ABI validation.",
        "outstanding": "Patch-version drift in an already-mutated cache is not yet handled; clean-cache rehearsal remains.",
        "next_action": "Validate from a clean kernel cache and keep migration patches immutable once validated.",
    },
    "data/validation/crc8/rust-abi.txt": {
        "status": "VERIFIED",
        "evidence": "Records configuration, symbol/disassembly delegation evidence, QEMU exit status, and crc: pass:2 fail:0 skip:0 total:2 for the CRC8 C ABI tests.",
        "outstanding": "Evidence extract is concise; full serial log and performance measurements are not included.",
        "next_action": "Preserve with future benchmark and regression-boot evidence.",
    },
    "scripts/patch_kernel_crc8.py": {
        "status": "VERIFIED",
        "evidence": "Idempotently inserted the Rust crc8 module/Kconfig entry; resulting kernel built and its rust_crc8 KUnit suite passed under QEMU.",
        "outstanding": "Requires repeated clean-tree validation.",
        "next_action": "Exercise through scripts/build_kernel.sh from a clean output directory.",
    },
    "scripts/integrate_crc8.sh": {
        "status": "VERIFIED",
        "evidence": "Copied the integration file, enabled RUST/KUNIT/CRC8 configuration, and the resulting kernel passed QEMU rust_crc8 validation.",
        "outstanding": "Requires reproducible clean-cache validation.",
        "next_action": "Exercise through scripts/prepare_kernel_toolchain.sh plus scripts/build_kernel.sh.",
    },
    "kernel-integration/rust/kernel/crc16.rs": {
        "status": "VERIFIED",
        "evidence": "Compiled into Linux 7.3.7 rust/kernel.o and QEMU boot executed `rust_crc16` KUnit: pass:3 fail:0 skip:0 total:3.",
        "outstanding": "Leaf-library integration only; upstream C ABI/callers remain unreplaced.",
        "next_action": "Compare in-kernel C/Rust behaviour/performance and use the pattern for additional leaf components.",
    },
    "scripts/patch_kernel_rust.py": {
        "status": "TESTING",
        "evidence": "Generic integration inserted crc8/crc16 modules and Kconfig entries; both compiled into the kernel and passed QEMU KUnit.",
        "outstanding": "Requires clean-tree rehearsal and conflict handling for future overlapping upstream changes.",
        "next_action": "Use for all subsequent leaf integrations and validate idempotence.",
    },
    "scripts/integrate_kernel_rust.sh": {
        "status": "TESTING",
        "evidence": "Copied crc8/crc16 integration modules and enabled both configurations; QEMU KUnit passed for both.",
        "outstanding": "Requires clean-cache reproducibility validation.",
        "next_action": "Keep as the canonical integration entry point.",
    },
    "scripts/prepare_qemu.sh": {
        "status": "VERIFIED",
        "evidence": "Local QEMU 6.2 binary assembled from free distro packages executed the built kernel and initramfs successfully.",
        "outstanding": "Distro package versions are not hash-pinned.",
        "next_action": "Pin package versions/hashes where practical and reuse for regression boots.",
    },
    "scripts/run_qemu_kunit.sh": {
        "status": "VERIFIED",
        "evidence": "QEMU exited 0; INITRAMFS_ALIVE and INITRAMFS_TESTS_COMPLETE appeared; filtered KUnit output showed rust_crc8 pass:3 fail:0 skip:0 total:3.",
        "outstanding": "Currently uses a filtered KUnit boot for speed; broader regression matrix and negative-result detection remain.",
        "next_action": "Add structured KUnit parsing and additional boot configurations.",
    },
    "scripts/prepare_kernel_toolchain.sh": {
        "status": "IN_PROGRESS",
        "evidence": "Encodes the free kernel.org LLVM/Rust artifact URL and SHA-256 plus unprivileged local extraction of required distro build packages.",
        "outstanding": "Distro package versions are resolved by apt rather than hash-pinned; a fully clean-cache rehearsal remains.",
        "next_action": "Run clean-cache rehearsal and pin package versions or hashes where practical.",
    },
    "scripts/build_kernel.sh": {
        "status": "VERIFIED",
        "evidence": "Built Linux 7.3.7 x86_64 bzImage with LLVM 23.1.7/Rust 1.100.1, CONFIG_RUST=y, and the CRC8 integration; QEMU boot passed.",
        "outstanding": "One successful build is not yet a clean-cache reproducibility proof.",
        "next_action": "Run clean-cache rebuild rehearsal and hash/pin mutable distro packages where practical.",
    },
    "scripts/differential_crc8.sh": {
        "status": "VERIFIED",
        "evidence": "Executed successfully locally and in CI; output reported CRC8 differential vectors match.",
        "outstanding": "Fixed corpus only.",
        "next_action": "Extend corpus and integrate kernel-build validation.",
    },
    "scripts/kernel_inventory.py": {
        "status": "VERIFIED",
        "evidence": "Executed against pinned Linux 7.3.7 and produced data/kernel_inventory.json plus RUST_COVERAGE.md.",
        "outstanding": "Does not evaluate configuration-dependent reachability or actual migration coverage.",
        "next_action": "Integrate compile_commands and implementation-boundary analysis.",
    },
    "scripts/extract_dependencies.py": {
        "status": "VERIFIED",
        "evidence": "Executed against Linux 7.3.7 and produced 382,280 include edges across 50,514 source files.",
        "outstanding": "49,429 lexical include edges remain unresolved; no symbol-level call graph or configuration-dependent reachability.",
        "next_action": "Generate compile_commands.json and resolve configuration-specific include paths.",
    },
    "scripts/collect_syzbot.py": {
        "status": "VERIFIED",
        "evidence": "Retrieved the public upstream syzbot index into data/syzbot_upstream.json.",
        "outstanding": "Keyword classification is heuristic and subsystems are often unknown without detail enrichment.",
        "next_action": "Use detail metadata and upstream subsystem mappings where available.",
    },
    "scripts/enrich_syzbot.py": {
        "status": "IN_PROGRESS",
        "evidence": "Public detail JSON endpoint was confirmed and 30 detail records were enriched before rate limiting.",
        "outstanding": "Bulk enrichment is incomplete; requires resumable polite execution and rate-limit handling validation.",
        "next_action": "Run incremental enrichment in bounded batches without hammering the public service.",
    },
    "scripts/select_actionable_syzbot.py": {
        "status": "TESTING",
        "evidence": "Produced data/actionable_syzbot_candidates.json from the detail seed.",
        "outstanding": "Input seed covers only 30 detail records, so the queue is not globally ranked.",
        "next_action": "Regenerate after broader detail enrichment.",
    },
    "scripts/build_bug_database.py": {
        "status": "VERIFIED",
        "evidence": "Produced compressed inventory with 20,629 historical published CVE records and 1,560 outstanding syzbot index records; gzip integrity passes.",
        "outstanding": "Does not establish per-commit applicability to Linux 7.3.7 or deduplicate semantically overlapping reports.",
        "next_action": "Add commit-range applicability analysis against full upstream Git history.",
    },
    "scripts/fetch_sources.sh": {
        "status": "TESTING",
        "evidence": "Pinned URLs and kernel tarball SHA-256 correspond to data/source_manifest.json.",
        "outstanding": "Not yet exercised from a clean cache in CI because large source artifacts are intentionally not downloaded in the workflow.",
        "next_action": "Add a checksum-only dry run or periodic reproducibility job.",
    },
    "scripts/verify.sh": {
        "status": "VERIFIED",
        "evidence": "Executed locally and in the GitHub Actions rust-and-tools job; all component checks passed.",
        "outstanding": "Does not yet build or boot the Linux kernel.",
        "next_action": "Add kernel-build and QEMU stages once toolchains are available.",
    },
    ".github/workflows/ci.yml": {
        "status": "VERIFIED",
        "evidence": "GitHub Actions rust-and-tools job passed on PR #1.",
        "outstanding": "Covers host-side Rust/tooling only; no kernel build, QEMU, fuzzing, or benchmark validation.",
        "next_action": "Add kernel integration jobs after reproducible free toolchain setup exists.",
    },
    "data/defect_dispositions.json": {
        "status": "IN_PROGRESS",
        "evidence": "Tracks twelve defect records with explicit evidence-backed dispositions, including verified positive/negative controls for RDS zerocopy, WireGuard/macvtap, JFS rmdir, and NTFS3/iomap defects and a source-inspection non-applicability disposition for the OCFS2 report.",
        "outstanding": "Most syzbot records remain unenriched or undispositioned; exact reproduction limitations and upstream-review status are tracked per record.",
        "next_action": "Triage the next reproducer-backed candidates and keep dispositions evidence-backed.",
    },
    "data/validation/em28xx/unpatched-positive-control.txt": {
        "status": "VERIFIED",
        "evidence": "Records rc=10, qemu_exit=124, forced media allocation failure, and an oops in __media_device_register with the fix reverted.",
        "outstanding": "This is a targeted deterministic fault-injection control, not proof that the exact syzbot nth=22 reproducer reproduces in this environment.",
        "next_action": "Preserve alongside patched-control evidence and rerun through scripts/verify_media_fix.sh after kernel changes.",
    },
    "data/validation/em28xx/patched-negative-control.txt": {
        "status": "VERIFIED",
        "evidence": "Records rc=0 and no oops across repeated em28xx probe cycles with the same forced allocation failure and the fix applied.",
        "outstanding": "Bounded 12-second QEMU run; not a complete stress or fuzzing result.",
        "next_action": "Extend runtime and integrate into repeatable regression automation.",
    },
    "kernel-integration/fixes/0001-media-em28xx-null-media-device.patch": {
        "status": "VERIFIED",
        "evidence": "Targeted positive/negative-control QEMU validation passed: unpatched forced-failure kernel oopsed in __media_device_register; patched kernel survived identical fault injection.",
        "outstanding": "Exact syzbot nth=22 reproduction remains inconclusive; upstream review/submission has not been performed.",
        "next_action": "Improve exact reproducer fidelity or document it as environment-specific, then triage the next defect.",
    },
    "kernel-integration/test-fixtures/em28xx-force-media-allocation-failure.patch": {
        "status": "VERIFIED",
        "evidence": "Reverse dry-run matched the disposable kernel tree and produced the deterministic forced media-device allocation failure used in both control runs.",
        "outstanding": "Test-only fixture; it must never be applied by normal kernel builds.",
        "next_action": "Keep isolated under kernel-integration/test-fixtures and use only from verification scripts.",
    },
    "scripts/verify_crc_migrations.sh": {
        "status": "VERIFIED",
        "evidence": "Completed end-to-end: pristine patch-series rehearsal, kernel rebuild, ABI delegation checks, QEMU KUnit validation pass:13 fail:0, and benchmark-output checks.",
        "outstanding": "Covers current CRC leaf migrations only; not yet integrated into CI because kernel toolchain/cache setup is heavy.",
        "next_action": "Keep as the local CRC regression gate and extend as additional migrations land.",
    },
    "scripts/verify_media_fix.sh": {
        "status": "TESTING",
        "evidence": "Encodes the same patched/unpatched positive-control sequence that was manually validated in QEMU.",
        "outstanding": "The consolidated script itself has not yet completed an end-to-end run after being updated.",
        "next_action": "Run it end-to-end when another kernel-validation cycle is needed.",
    },
    "kernel-integration/fixes/0003-ext4-reject-runtime-casefold.patch": {
        "status": "VERIFIED",
        "evidence": "Unpatched kernel crashed in utf8nlookup under the original syzkaller reproducer; patched kernel completed the same bounded QEMU run without an oops.",
        "outstanding": "Upstream merge status is not established; broader ext4 regression/kselftest coverage remains.",
        "next_action": "Track upstream resolution and continue broader ext4 regression validation.",
    },
    "scripts/run_qemu_utf8_repro.sh": {
        "status": "VERIFIED",
        "evidence": "Compiled the original syzkaller C reproducer, booted it in QEMU, detected the unpatched utf8nlookup crash, and completed cleanly with the fix.",
        "outstanding": "Bounded 15-second reproducer run; not a full ext4 regression suite.",
        "next_action": "Integrate into repeatable defect regression automation.",
    },
    "data/validation/utf8/unpatched-positive-control.txt": {
        "status": "VERIFIED",
        "evidence": "Records the reproduced NULL dereference in utf8nlookup and the ext4/unicode call chain on unpatched Linux 7.3.7.",
        "outstanding": "Evidence extract is concise rather than a full serial log.",
        "next_action": "Preserve with patched-control evidence.",
    },
    "data/validation/utf8/patched-negative-control.txt": {
        "status": "VERIFIED",
        "evidence": "Records completion of the original reproducer without an oops after runtime casefold enablement is rejected.",
        "outstanding": "Does not yet include a direct ioctl errno assertion or full ext4 test suite.",
        "next_action": "Add an ioctl-result assertion and broader filesystem regression coverage.",
    },
    "data/syzbot_detail_seed.json": {
        "status": "IN_PROGRESS",
        "evidence": "Contains 30 successful detail responses and accurately records that collection was rate-limited/incomplete.",
        "outstanding": "Does not cover the majority of the 1,560-record syzbot index.",
        "next_action": "Complete polite incremental enrichment.",
    },
    "data/actionable_syzbot_candidates.json": {
        "status": "IN_PROGRESS",
        "evidence": "Contains reproducer-backed candidates derived from the bounded detail seed; several have now been reproduced/dispositioned, while the seed itself is not globally representative.",
        "outstanding": "Detail enrichment remains incomplete, so the queue is not a complete global prioritisation of all syzbot records.",
        "next_action": "Continue reproduction/root-cause work for the next candidates and broaden detail enrichment.",
    },
    "kernel-integration/fixes/0008-tap-destruct-lockless.patch": {
        "status": "VERIFIED",
        "evidence": "Upstream fix b0d3ff0f5a22f6cbe8816815809b2ac6ceac00a1 applied to Linux 7.3.7; unpatched QEMU build #48 reproduced the WireGuard/macvtap lock-order warning and patched build #49 completed the same reproducer without it.",
        "outstanding": "Positive control demonstrates a lockdep warning rather than a full hang; broader tap/vhost-net regression tests and independent upstream submission are absent.",
        "next_action": "Track upstream integration status and broaden tap/macvtap regression coverage.",
    },
    "scripts/run_qemu_wg_lockdep_repro.sh": {
        "status": "VERIFIED",
        "evidence": "Built the static public reproducer, booted it in QEMU, classified unpatched rc=10 lock-order-warning-observed and patched rc=0 no-lock-order-warning-observed runs.",
        "outstanding": "Bounded reproduction harness focused on the lockdep ordering path; it is not a general WireGuard or macvtap test suite.",
        "next_action": "Keep as regression control and integrate into repeatable defect validation.",
    },
    "data/reproducibility/wg_socket_clear_peer_endpoint_src/repro.c": {
        "status": "VERIFIED",
        "evidence": "Compiled statically and executed in QEMU; unpatched kernel emitted the target lock-order warning and patched kernel completed without it.",
        "outstanding": "The reproducer validates the lock-order hazard, not an actual deadlock/hang.",
        "next_action": "Preserve with positive and negative control logs.",
    },
    "data/validation/wg-lockdep/unpatched-positive-control.txt": {
        "status": "VERIFIED",
        "evidence": "Records Linux 7.3.7 build #48, SOFTIRQ-safe to SOFTIRQ-unsafe lock-order warning, tap_sock_destruct consumer_lock acquisition, and peer->endpoint_lock held by wg_socket_send_skb_to_peer.",
        "outstanding": "Demonstrates lock-order inversion rather than a complete hang.",
        "next_action": "Preserve as positive control for regression comparisons.",
    },
    "data/validation/wg-lockdep/patched-negative-control.txt": {
        "status": "VERIFIED",
        "evidence": "Records Linux 7.3.7 build #49 completing the same reproducer with qemu_exit=0 and no lock-order warning after the lockless tap destructor fix.",
        "outstanding": "Bounded run; broader tap/vhost-net and WireGuard regression coverage remains.",
        "next_action": "Preserve as negative control and extend networking regression tests.",
    },
    "data/reproducibility/ocfs2_evict_inode/crash.txt": {
        "status": "NOT_APPLICABLE",
        "evidence": "Report chain requires osb->journal_shutdown_sem from cause commit f277230d002d03ed98b814b735f9d3d01b42020a, which is absent from pinned Linux 7.3.7.",
        "outstanding": "This does not disposition the older journal-shutdown race that the absent commit was designed to solve.",
        "next_action": "Retain as non-applicable upstream evidence while triaging applicable reports.",
    },
    "kernel-integration/fixes/0009-jfs-rmdir-validate-parent-nlink.patch": {
        "status": "VERIFIED",
        "evidence": "Unpatched QEMU build #49 reproduced the jfs_rmdir drop_nlink warning; patched build #50 rejected the corrupt parent link count with EIO before mutation and completed without the warning.",
        "outstanding": "Project-authored fix lacks upstream review/submission and full JFS xfstests/fsck regression coverage.",
        "next_action": "Seek upstream review and broaden filesystem regression validation.",
    },
    "scripts/run_qemu_jfs_rmdir_repro.sh": {
        "status": "VERIFIED",
        "evidence": "Compiled and booted the exact public reproducer; classified unpatched warning-observed and patched no-warning-observed QEMU runs.",
        "outstanding": "Targeted corrupted-image control only, not a general JFS regression suite.",
        "next_action": "Preserve as regression control and integrate repeatable filesystem validation.",
    },
    "data/reproducibility/jfs_rmdir/repro.c": {
        "status": "VERIFIED",
        "evidence": "Compiled statically and reproduced the drop_nlink warning on the unpatched kernel; patched kernel rejected the corrupt operation with EIO.",
        "outstanding": "Exercises one crafted corruption shape only.",
        "next_action": "Preserve with positive and negative controls.",
    },
    "data/validation/jfs-rmdir/unpatched-positive-control.txt": {
        "status": "VERIFIED",
        "evidence": "Records the unpatched WARNING in drop_nlink called from jfs_rmdir while removing the second crafted subdirectory.",
        "outstanding": "Bounded targeted reproducer run.",
        "next_action": "Preserve as positive control.",
    },
    "data/validation/jfs-rmdir/patched-negative-control.txt": {
        "status": "VERIFIED",
        "evidence": "Records patched build #50 logging corrupt parent directory link count 1, rejecting rmdir with EIO, and completing without the warning.",
        "outstanding": "Does not include fsck or xfstests validation.",
        "next_action": "Preserve as negative control and broaden JFS regression coverage.",
    },
    "kernel-integration/fixes/0010-ntfs3-read-folio-iomap-uptodate.patch": {
        "status": "VERIFIED",
        "evidence": "Unpatched QEMU build #50 reproduced the ifs_free/iomap_release_folio warning; patched build #51 passed three negative-control race runs with hundreds of race faults each and no warning.",
        "outstanding": "Project-authored fix lacks upstream review/submission, compressed-NTFS validation, and broader xfstests coverage; race nondeterminism remains a limitation.",
        "next_action": "Seek upstream review and broaden NTFS3/iomap regression coverage.",
    },
    "scripts/run_qemu_iomap_repro.sh": {
        "status": "VERIFIED",
        "evidence": "Compiled and booted the exact public race reproducer; classified the unpatched warning-observed run and three patched no-warning-observed runs.",
        "outstanding": "Targeted timing-dependent control only, not a general NTFS3 or iomap test suite.",
        "next_action": "Preserve as regression control and integrate repeatable filesystem validation.",
    },
    "data/reproducibility/iomap_release_folio/repro.c": {
        "status": "VERIFIED",
        "evidence": "Compiled statically and reproduced the ifs_free warning on the unpatched kernel; patched repetitions continued to exercise hundreds of race faults without warning.",
        "outstanding": "Exercises one NTFS cluster-size/race shape only.",
        "next_action": "Preserve with positive and repeated negative controls.",
    },
    "data/validation/iomap/unpatched-positive-control.txt": {
        "status": "VERIFIED",
        "evidence": "Records WARNING in ifs_free called from iomap_release_folio on the unpatched kernel during the exact public NTFS3 race reproducer.",
        "outstanding": "Positive-control kernel contained unrelated project fixes 0008/0009, though they do not affect NTFS3/iomap state.",
        "next_action": "Preserve as positive control.",
    },
    "data/validation/iomap/patched-negative-control.txt": {
        "status": "VERIFIED",
        "evidence": "Records patched build #51 completing 1141 iterations with 515 race faults and no ifs_free/iomap warning.",
        "outstanding": "Single-run evidence is supplemented by two repeat controls but remains timing-dependent.",
        "next_action": "Preserve with repeat negative controls.",
    },
    "data/validation/iomap/patched-negative-control-2.txt": {
        "status": "VERIFIED",
        "evidence": "Records patched build #51 completing 1168 iterations with 566 race faults and no ifs_free/iomap warning.",
        "outstanding": "Timing-dependent targeted control only.",
        "next_action": "Preserve with the other negative controls.",
    },
    "data/validation/iomap/patched-negative-control-3.txt": {
        "status": "VERIFIED",
        "evidence": "Records patched build #51 completing 1383 iterations with 591 race faults and no ifs_free/iomap warning.",
        "outstanding": "Timing-dependent targeted control only.",
        "next_action": "Preserve with the other negative controls.",
    },
    "kernel-integration/fixes/0007-rds-zcopy-dead-socket.patch": {
        "status": "VERIFIED",
        "evidence": "Unpatched diagnostic QEMU control reproduced a completion-after-SOCK_DEAD path and a 64-byte rds_sendmsg kmemleak object with cookie 0x42; patched diagnostic and exact kernels completed with empty kmemleak dumps.",
        "outstanding": "Lifecycle-faithful targeted reproducer rather than byte-for-byte syzkaller execution; no upstream submission/review; x86_64 QEMU only.",
        "next_action": "Keep as a regression-controlled candidate fix and continue broader RDS/socket regression validation.",
    },
    "scripts/run_qemu_rds_repro.sh": {
        "status": "VERIFIED",
        "evidence": "Produced positive unpatched kmemleak evidence and patched negative-control evidence in QEMU, including direct race-path diagnostic confirmation.",
        "outstanding": "Generated syzkaller program remains environment-mismatched; harness currently relies on a lifecycle-faithful targeted reduction.",
        "next_action": "Integrate into repeatable defect regression automation and improve exact reproducer environment fidelity.",
    },
    "data/reproducibility/rds_sendmsg/targeted_zcopy_close_repro.c": {
        "status": "VERIFIED",
        "evidence": "Successfully exercised the post-SOCK_DEAD zerocopy completion race in QEMU; unpatched control leaked the expected 64-byte object and patched controls did not.",
        "outstanding": "Targeted reduction rather than the original generated syzkaller program.",
        "next_action": "Preserve as the RDS regression reproducer alongside the public artifacts.",
    },
    "data/validation/rds/unpatched-positive-control.txt": {
        "status": "VERIFIED",
        "evidence": "Summarizes reproduced completion-after-SOCK_DEAD events and kmemleak detection on unpatched diagnostic Linux 7.3.7 build #45.",
        "outstanding": "Temporary printk instrumentation was used to prove the race path, though the kmemleak object itself was reported by the kernel.",
        "next_action": "Preserve with unpatched-positive-kmemleak.txt as positive-control evidence.",
    },
    "data/validation/rds/unpatched-positive-kmemleak.txt": {
        "status": "VERIFIED",
        "evidence": "Contains the leaked 64-byte object hex dump and rds_message_copy_from_user/rds_sendmsg allocation backtrace matching the syzbot report pattern.",
        "outstanding": "Evidence extract rather than complete serial log.",
        "next_action": "Preserve as positive-control evidence.",
    },
    "data/validation/rds/patched-negative-control.txt": {
        "status": "VERIFIED",
        "evidence": "Patched diagnostic build #46 repeatedly exercised the new SOCK_DEAD drop path and produced an empty kmemleak dump.",
        "outstanding": "Temporary printk instrumentation proves path exercise but means this is not the exact final binary.",
        "next_action": "Use together with patched-exact-negative-control.txt.",
    },
    "data/validation/rds/patched-exact-negative-control.txt": {
        "status": "VERIFIED",
        "evidence": "Exact patched build #47 with no diagnostic instrumentation completed with qemu_exit=0, rds_repro=no-leak-observed, and an empty kmemleak dump.",
        "outstanding": "Meaning depends on the diagnostic patched control for proof that the race path is exercised by this harness.",
        "next_action": "Preserve as final patched regression evidence.",
    },

}

DATA_GENERATED_VERIFIED = {
    "data/kernel_inventory.json",
    "data/bug_inventory_summary.json",
    "data/bug_inventory.jsonl.gz",
    "data/dependency_summary.json",
    "data/include_dependencies.jsonl.gz",
    "data/syzbot_upstream.json",
    "data/source_manifest.json",
}


def run_git(root: Path, *args: str) -> str:
    return subprocess.check_output(["git", *args], cwd=root, text=True).strip()


def classify(path: Path) -> str:
    name = path.name
    suffix = path.suffix
    if suffix == ".rs":
        return "rust_source"
    if suffix == ".c":
        return "c_source"
    if suffix == ".py":
        return "python_script"
    if suffix == ".sh":
        return "shell_script"
    if suffix in {".md", ".rst"}:
        return "documentation"
    if suffix == ".json":
        return "machine_readable_data"
    if suffix == ".gz":
        return "compressed_machine_readable_data"
    if name in {"Cargo.toml", "Cargo.lock", "rustfmt.toml", ".gitignore"} or path.parts[0] == ".github":
        return "build_or_configuration"
    return "other"


def default_annotation(path: Path, kind: str) -> dict:
    if kind == "build_or_configuration":
        return {
            "status": "VERIFIED",
            "evidence": "Consumed by successful cargo/clippy/CI verification.",
            "outstanding": "Kernel-target build configuration is not yet represented.",
            "next_action": "Extend when kernel integration build infrastructure exists.",
        }
    if str(path) in DATA_GENERATED_VERIFIED:
        return {
            "status": "VERIFIED",
            "evidence": "Generated by project scripts from pinned/free sources; JSON or gzip integrity validated.",
            "outstanding": "Snapshot represents collection time and must be refreshed; it is inventory evidence, not defect remediation.",
            "next_action": "Regenerate from pinned or updated sources when inputs change.",
        }
    if kind == "documentation":
        return dict(DOC_STATUS)
    return {
        "status": "IN_PROGRESS",
        "evidence": "Present in repository; no narrower file-specific verification evidence is currently recorded.",
        "outstanding": "Requires semantic review and explicit validation evidence.",
        "next_action": "Audit and test in the appropriate target environment.",
    }


def scan_file(root: Path, rel: str) -> dict:
    path = root / rel
    kind = classify(Path(rel))
    exists = path.exists()
    blob = path.read_bytes() if exists else b""
    text = blob.decode("utf-8", errors="replace")
    annotation = dict(ANNOTATIONS.get(rel, default_annotation(Path(rel), kind)))
    annotation.setdefault("dependencies", "None beyond repository/free system tools")
    row = {
        "path": rel,
        "exists": exists,
        "kind": kind,
        "bytes": len(blob),
        "lines": text.count("\n") + bool(text and not text.endswith("\n")),
        "sha256": hashlib.sha256(blob).hexdigest(),
        "todo_markers": sum(text.count(marker) for marker in ("TODO", "FIXME", "XXX", "HACK", "placeholder", "stub")) if kind not in {"machine_readable_data", "compressed_machine_readable_data"} else 0,
        **annotation,
    }
    if not exists:
        row.update({
            "status": "NOT_APPLICABLE",
            "evidence": "Tracked deletion is pending in the working tree; no current file exists to audit.",
            "outstanding": "Stage the deletion or restore the file before final repository-state validation.",
            "next_action": "Commit the intended deletion or restore the file.",
        })
    return row


def validate_inputs(root: Path) -> dict:
    checks = {}
    for rel in ("data/kernel_inventory.json", "data/bug_inventory_summary.json", "data/syzbot_upstream.json", "data/actionable_syzbot_candidates.json", "data/dependency_summary.json", "data/source_manifest.json"):
        try:
            json.loads((root / rel).read_text())
            checks[rel] = "json-ok"
        except Exception as error:  # audit must record, not hide
            checks[rel] = f"json-error: {error}"
    for rel in ("data/bug_inventory.jsonl.gz", "data/include_dependencies.jsonl.gz"):
        try:
            with gzip.open(root / rel, "rt", encoding="utf-8") as handle:
                first = handle.readline()
            checks[rel] = "gzip-jsonl-ok" if first.startswith("{") else "gzip-unexpected-first-line"
        except Exception as error:
            checks[rel] = f"gzip-error: {error}"
    return checks


def requirement_rows() -> list[dict]:
    rows = [
        ("Complete upstream source reconnaissance", "TESTING", "Kernel inventory and include dependency inventory generated for Linux 7.3.7", "Symbol-level, configuration-aware call graph missing"),
        ("Exhaustive bug/vulnerability discovery", "IN_PROGRESS", "20,629 published kernel CVEs and 1,560 syzbot records indexed", "Applicability, deduplication, reproduction, root-cause and full detail enrichment missing"),
        ("Separate historical/outstanding/new defect inventories", "IMPLEMENTED", "Historical CVEs and outstanding syzbot records separated in generated inventory", "Newly discovered defect inventory empty; continuous pipeline missing"),
        ("Rust-first kernel migration", "IN_PROGRESS", "CRC4, CRC7, CRC8, CRC16, CRC ITU-T, CRC-CCITT, and gcd algorithm implementations now sit behind their upstream C function ABIs and passed in-kernel C ABI KUnit validation; idiomatic Rust leaf integrations also passed QEMU KUnit", "No complete subsystem migration; thin C ABI shims/data tables remain and consumers/performance are not exhaustively validated"),
        ("Core kernel migration", "NOT_STARTED", "No implementation", "Everything"),
        ("Memory-management migration", "NOT_STARTED", "No implementation", "Everything"),
        ("Block/storage migration", "NOT_STARTED", "No implementation", "Everything"),
        ("Filesystem migration", "NOT_STARTED", "No implementation", "Everything"),
        ("Networking migration", "NOT_STARTED", "No implementation", "Everything"),
        ("Driver migration", "NOT_STARTED", "CRC8 candidate has driver relevance but no integration", "Driver API integration and migrations"),
        ("Security infrastructure migration", "NOT_STARTED", "No implementation", "Everything"),
        ("Cryptography migration", "NOT_STARTED", "No implementation", "Everything"),
        ("Virtualisation migration", "NOT_STARTED", "No implementation", "Everything"),
        ("Architecture-support migration", "NOT_STARTED", "Architecture inventory only", "Per-architecture implementation analysis and migration"),
        ("C interoperability", "TESTING", "Differential host C/Rust CRC8 vectors match; compile-time checked Rust FFI entry points behind the C ABI passed randomized/interrupt-context in-kernel C KUnit validation", "Additional FFI boundaries, ABI compatibility checks, and broader C consumer validation"),
        ("Reproducible kernel build with Rust support", "TESTING", "Linux 7.3.7 x86_64 bzImage built with CONFIG_RUST=y using pinned kernel.org LLVM/Rust and local free tooling", "Clean-cache reproducibility rehearsal and package hash pinning"),
        ("QEMU boot/integration testing", "TESTING", "End-to-end migration regression boots validated crc4/crc7/crc8/crc16/crc-ccitt/crc-itu-t public-C-ABI KUnit cases with pass:14 fail:0 skip:8 total:22 and gcd_test 11/11 plus rust_gcd 3/3, with direct ABI delegation", "Broader boot matrix, structured parsing, regression automation"),
        ("Syzbot reproduction/remediation", "IN_PROGRESS", "Six high-priority candidates dispositioned; ntfs/utf8/JFS reproduction-verified fixes, em28xx targeted-control validated fix, UAC2 singleton regression validated fix, and update_super_work reproduced with no-fix intended-watchdog disposition; 20 bounded-enrichment candidates identified", "Exact em28xx nth=22 and UAC2 kmemleak reproduction remain inconclusive; broader applicability analysis, additional defects, upstream tracking and regression automation remain"),
        ("Static analysis/sanitizers/fuzzing", "IN_PROGRESS", "KASAN kernel infrastructure builds and boots in QEMU with 63 passes/13 skips/0 failures after the sized_strscpy instrumentation fix", "Rust instrumentation semantics, broader sanitizers and fuzzing infrastructure"),
        ("Performance benchmarking", "TESTING", "In-kernel comparative microbenchmarks for four migrated CRC leaf ABIs passed and recorded throughput in two QEMU runs", "Only leaf microbenchmarks; no subsystem/workload/storage/network/scheduling benchmarks or separate pre-migration kernel comparison"),
        ("ABI/userspace compatibility validation", "NOT_STARTED", "Compatibility matrix framework only", "Evidence"),
        ("Continuous regression infrastructure", "IN_PROGRESS", "Free host-side CI passes; local verify_crc_migrations.sh end-to-end gate passes patch rehearsal, kernel build, ABI delegation, QEMU KUnit, and benchmark checks", "CI does not yet run kernel/QEMU/fuzzing/benchmark jobs"),
        ("Unsafe-code audit", "IN_PROGRESS", "Repository crate forbids unsafe; upstream lexical indicator recorded", "Semantic audit of upstream unsafe blocks and future FFI"),
    ]
    return [
        {
            "requirement": requirement,
            "status": status if status in STATUSES else "TESTING",
            "evidence": evidence,
            "outstanding": outstanding,
            "next_action": outstanding if outstanding != "Everything" else "Start subsystem-specific analysis and implementation sequencing.",
        }
        for requirement, status, evidence, outstanding in rows
    ]


def render_markdown(file_rows: list[dict], requirements: list[dict], validation: dict) -> str:
    lines = [
        "# Completion Matrix",
        "",
        "Generated by `scripts/audit_repository.py`. Statuses are conservative and evidence-bound; `VERIFIED` applies only to the narrow purpose explicitly evidenced, never to completion of the overall Linux rewrite mission.",
        "",
        "## Mission requirements",
        "",
        "| Requirement | Status | Evidence | Outstanding work |",
        "| --- | --- | --- | --- |",
    ]
    for row in requirements:
        requirement = row['requirement'].replace('|', '\\|')
        evidence = row['evidence'].replace('|', '\\|')
        outstanding = row['outstanding'].replace('|', '\\|')
        lines.append(f"| {requirement} | {row['status']} | {evidence} | {outstanding} |")

    lines.extend([
        "",
        "## Required deliverables",
        "",
        "| Deliverable | Status | Evidence | Outstanding work |",
        "| --- | --- | --- | --- |",
    ])
    by_path = {row["path"]: row for row in file_rows}
    for deliverable in REQUIRED_DELIVERABLES:
        row = by_path.get(deliverable)
        if row:
            lines.append(f"| `{deliverable}` | {row['status']} | {row['evidence']} | {row['outstanding']} |")
        else:
            lines.append(f"| `{deliverable}` | NOT_STARTED | Missing | Create and validate it |")

    lines.extend([
        "",
        "## File-by-file audit",
        "",
        "| File | Kind | Status | TODO markers | Evidence | Outstanding work | Next action |",
        "| --- | --- | --- | ---: | --- | --- | --- |",
    ])
    for row in file_rows:
        evidence = str(row["evidence"]).replace("|", "\\|")
        outstanding = str(row["outstanding"]).replace("|", "\\|")
        action = str(row["next_action"]).replace("|", "\\|")
        lines.append(f"| `{row['path']}` | {row['kind']} | {row['status']} | {row['todo_markers']} | {evidence} | {outstanding} | {action} |")

    lines.extend(["", "## Input validation", ""])
    for path, result in sorted(validation.items()):
        lines.append(f"- `{path}`: `{result}`")
    lines.append("")
    return "\n".join(lines)


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--root", type=Path, default=Path.cwd())
    parser.add_argument("--json-out", type=Path, default=Path("data/file_audit.json"))
    parser.add_argument("--markdown-out", type=Path, default=Path("COMPLETION_MATRIX.md"))
    args = parser.parse_args()
    root = args.root.resolve()

    files = sorted(set(run_git(root, "ls-files", "--cached", "--others", "--exclude-standard").splitlines()))
    file_rows = [scan_file(root, rel) for rel in files]
    validation = validate_inputs(root)
    requirements = requirement_rows()
    payload = {
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "git_head": run_git(root, "rev-parse", "HEAD"),
        "git_branch": run_git(root, "branch", "--show-current"),
        "statuses": STATUSES,
        "file_count": len(file_rows),
        "files": file_rows,
        "requirements": requirements,
        "required_deliverables": REQUIRED_DELIVERABLES,
        "input_validation": validation,
    }
    args.json_out.parent.mkdir(parents=True, exist_ok=True)
    args.json_out.write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n")
    args.markdown_out.write_text(render_markdown(file_rows, requirements, validation))


if __name__ == "__main__":
    main()

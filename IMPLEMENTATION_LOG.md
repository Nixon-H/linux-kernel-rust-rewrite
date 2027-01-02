# Implementation Log

## 2027-01-02 — call graph, CRC8 generated corpora, in-kernel QEMU experiment, syzbot enrichment

- Extended the host CRC8 differential harness with a generated corpus (48 pseudo-random configurations covering all lengths 0..4095, chunked incremental calls, and FNV-1a digests of both table orientations across all 256 polynomials); added unit property tests for all polynomials and generated corpora. 12/12 tests pass and the differential harness matches.
- Added `scripts/extract_call_graph.py` and generated `data/call_graph_summary.json` plus `data/call_graph.jsonl.gz` for `lib/`, `mm/`, `kernel/`, and `fs/`: 3,777 files scanned, 76,466 functions, 199,543 resolved edges (256,764 resolved call sites, 225,247 unresolved call sites, mostly macros and cross-directory helpers).
- Added `scripts/summarize_compile_commands.py`; generated a `compile_commands.json` from a Clang 18 Linux 7.3.7 build: 2,975 entries total and 1,034 under the target directories (`fs` 316, `kernel` 384, `lib` 235, `mm` 99).
- Implemented the Option-B Rust-for-Linux integration experiment (`integration/rust-crc8/`): a Rust kernel module implements CRC8 in safe Rust and merges with `CONFIG_RUST=y`; during init it compares tables and CRC output against the exported C `lib/crc/crc8.c` functions for 64 generated cases. `integration/rust-crc8/run_experiment.sh` built the Rust-enabled kernel and booted it in QEMU; the boot log reports `rust_crc8: differential_ok=1 vector=0xd8 cases=64` and the initramfs reached userspace. This validates the Option-B path only; it does not replace C callers and is not counted as migrated coverage.
- Resumed polite syzbot detail enrichment: 250 records enriched (from 30) with 126 C reproducers and 100 syz reproducers, no rate-limit hits or errors; regenerated the actionable queue to 50 candidates. No candidate has yet been reproduced in a local kernel.
- Verified with `cargo fmt --check`, `cargo test --workspace` (12/12), `cargo clippy --workspace --all-targets -- -D warnings`, and the CRC8 differential harness.

## 2026-12-04 — initial discovery/foundation checkpoint

- Created repository architecture for a Rust-first Linux migration programme.
- Downloaded upstream Linux 7.3.7 source into the local analysis cache.
- Downloaded the Linux kernel project's public CVE repository into the local analysis cache.
- Implemented dependency-free `no_std` crate `kernel-core` with `#![forbid(unsafe_code)]`.
- Implemented CRC8 table generation and incremental checksum logic in safe Rust using upstream `lib/crc/crc8.c` as the behavioral reference. Status: implemented and host-tested, not integrated into the kernel and therefore not yet counted as migrated upstream coverage.
- Implemented a bounds-checked fixed-capacity bitmap.
- Implemented an allocation-free FIFO ring buffer.
- Implemented typed Linux errno-compatible kernel error values.
- Added inventory collectors for kernel source coverage, syzbot reports, and kernel CVE records.
- Generated initial machine-readable inventories under `data/`.
- Added an executable CRC8 differential harness comparing deterministic Rust output with a transcribed upstream C reference; all compared vectors matched.
- Generated an initial actionable syzbot candidate queue from detail-enriched public records.
- Extracted a conservative include-level dependency graph: 382,280 edges across 50,514 source files.
- Created `CRC8_MIGRATION_DESIGN.md`, including integration options, validation gates, and rollback policy.
- Verified with `cargo fmt --check`, `cargo test --workspace`, `cargo check --workspace --release`, `cargo clippy --workspace --all-targets -- -D warnings`, Python syntax compilation, and the CRC8 differential harness; 10 unit tests passed.

No upstream kernel component is claimed migrated in this checkpoint.

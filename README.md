# Linux Kernel Rust Rewrite

A Rust-first Linux kernel migration research and implementation project. The repository treats upstream Linux as the compatibility baseline and builds auditable inventories, migration tooling, reusable `no_std` Rust foundations, tests, and eventually subsystem-specific Rust implementations.

This is a long-term engineering programme, not a claim that Linux has already been rewritten. Current status is **Phase 1/2 checkpoint: discovery infrastructure plus foundational Rust primitives**.

## Principles

- Use only free and open-source tooling and public data sources.
- Preserve Linux userspace ABI, filesystem formats, protocols, driver interfaces, and architecture compatibility.
- Prefer Rust-first design over mechanical C translation.
- Measure real implementation coverage; a Rust wrapper around C is not migration.
- Keep unsafe Rust exceptional, reviewed, and documented.
- Distinguish historical upstream-fixed defects from outstanding syzbot reports and newly discovered defects.
- Never claim fixes or migration coverage without reproducible evidence.

## Current implementation

- `crates/kernel-core`: dependency-free `no_std` Rust primitives with `#![forbid(unsafe_code)]`:
  - CRC8 table generation and incremental checksum logic ported from upstream `lib/crc/crc8.c` as the first leaf-component implementation candidate;
  - bounds-checked fixed-capacity bitmap;
  - allocation-free FIFO ring buffer;
  - typed Linux errno-compatible error values.
- `scripts/kernel_inventory.py`: indexes upstream kernel source, subsystem language coverage, architectures, and Rust/unsafe indicators.
- `scripts/collect_syzbot.py`: retrieves the free public syzbot upstream JSON inventory and classifies reports.
- `scripts/build_bug_database.py`: combines the Linux kernel project's public CVE repository with syzbot data into a compressed machine-readable inventory.
- `scripts/extract_dependencies.py`: builds a conservative include-level dependency graph for migration sequencing.
- `scripts/extract_call_graph.py`: extracts a conservative symbol-level call graph for `lib/`, `mm/`, `kernel/`, and `fs/`; the committed summary is `data/call_graph_summary.json`.
- `scripts/summarize_compile_commands.py`: summarises a kernel `compile_commands.json` for the target directories (`data/compile_commands_summary.json`).
- `integration/rust-crc8/`: Option-B Rust-for-Linux experiment; `run_experiment.sh` applies the integration to an upstream tree, builds a Rust-enabled kernel, and boots it in QEMU. The kernel module compares the Rust CRC8 implementation against the exported C implementation during init.
- `data/`: generated inventory snapshots and summary metrics.

## Verification

```sh
cargo fmt --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
sh scripts/verify.sh
python3 scripts/kernel_inventory.py .cache/linux-7.3.7 --json-out /tmp/kernel_inventory.json
```

The unit suite now passes 12/12 tests. `sh scripts/differential_crc8.sh` compares deterministic vectors plus a generated corpus (48 pseudo-random configurations with chunked CRC checks and table digests for all 256 polynomials in both bit orders) between the Rust port and the transcribed upstream C reference; all outputs match.

On 2027-01-02 the Option-B experiment built a Rust-for-Linux enabled Linux 7.3.7 kernel with Clang 18 and booted it under QEMU; the in-kernel module reported `rust_crc8: differential_ok=1 vector=0xd8 cases=64`, and the test initramfs reached userspace.

## Data sources

All are public/free:

- upstream Linux source: <https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/>
- Linux kernel CVE repository: <https://git.kernel.org/pub/scm/linux/security/vulns.git>
- syzbot upstream dashboard: <https://syzkaller.appspot.com/upstream>
- kernel documentation: <https://docs.kernel.org/>
- Rust for Linux roadmap: <https://goals.rust-lang.org/2026/roadmap-rust-for-linux.html>

## Next milestones

1. Integrate upstream Linux as a reproducible external baseline rather than vendoring it.
2. Generate per-subsystem dependency and API boundary maps.
3. Select a small self-contained kernel library component for the first true migration.
4. Add Rust-for-Linux integration builds in QEMU.
5. Triage highest-confidence open syzbot memory-safety reports with reproducers.

#!/bin/sh
set -eu

cargo fmt --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
python3 -m py_compile scripts/kernel_inventory.py scripts/collect_syzbot.py scripts/enrich_syzbot.py scripts/select_actionable_syzbot.py scripts/extract_dependencies.py scripts/build_bug_database.py scripts/extract_call_graph.py scripts/summarize_compile_commands.py integration/rust-crc8/apply_integration.py
scripts/differential_crc8.sh

#!/usr/bin/env python3
"""regenerate_inventory_summary.py — derive data/rust_migration_targets_summary.json
from data/rust_migration_targets.jsonl.gz (the machine-readable inventory is the
source of truth; the summary is a pure derived artifact).

Schema notes (reconciled 2026-12-29):
  - status_counts / kind_counts / total_upstream_files_indexed are exact recomputations;
  - verified_migrations is the sorted list of every VERIFIED row's source_path
    (test rows included, matching the established 2026-12-22 list composition);
  - verified_migration_count and verified_rows both equal len(verified_migrations).
    The 2026-12-22 generated summary carried inconsistent values (159 vs 158 vs a
    stale status count of 161); regenerated output is internally consistent by
    construction.
"""
import gzip
import json
import sys
from datetime import datetime, timezone
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
JSONL = REPO / "data/rust_migration_targets.jsonl.gz"
OUT = REPO / "data/rust_migration_targets_summary.json"


def main() -> int:
    status_counts: dict[str, int] = {}
    kind_counts: dict[str, int] = {}
    verified = []
    total = 0
    with gzip.open(JSONL, "rt") as f:
        for line in f:
            row = json.loads(line)
            total += 1
            st = row.get("migration_status")
            status_counts[st] = status_counts.get(st, 0) + 1
            kind = row.get("kind")
            kind_counts[kind] = kind_counts.get(kind, 0) + 1
            if st == "VERIFIED":
                verified.append(row["source_path"])

    verified.sort()
    summary = {
        "baseline": "Linux 7.3.7 pinned tarball sha256 c4cbb90c12f90d59e49320b9ab0b5e7b7de0c15dd56ede5bc0c81ba16b30e59d",
        "generated_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "kind_counts": dict(sorted(kind_counts.items())),
        "machine_readable_inventory": "data/rust_migration_targets.jsonl.gz",
        "not_started_rows": status_counts.get("NOT_STARTED", 0),
        "status_counts": dict(sorted(status_counts.items())),
        "target_namespace": "kernel-rust/<upstream-path>.rs for C/header/assembly sources; kernel-rust/<upstream-path> for files already in Rust",
        "total_upstream_files_indexed": total,
        "verified_migration_count": len(verified),
        "verified_rows": len(verified),
        "warning": "Target filenames are a migration namespace only. VERIFIED applies only within the recorded test scope and never implies full-kernel completion.",
        "verified_migrations": verified,
    }
    OUT.write_text(json.dumps(summary, indent=1) + "\n")
    print(f"rows={total} verified={len(verified)} status={summary['status_counts']}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

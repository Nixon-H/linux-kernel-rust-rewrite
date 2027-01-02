#!/usr/bin/env python3
"""Summarise a kernel `compile_commands.json` for the migration target directories and optionally
write a filtered database containing only compilation units under those directories.
"""

from __future__ import annotations

import argparse
import json
from collections import Counter
from datetime import datetime, timezone
from pathlib import Path

DEFAULT_DIRS = ("lib", "mm", "kernel", "fs")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compile_commands", type=Path)
    parser.add_argument("--directories", default=",".join(DEFAULT_DIRS))
    parser.add_argument("--json-out", type=Path, default=None)
    parser.add_argument("--filter-out", type=Path, default=None)
    args = parser.parse_args()

    directories = [d.strip() for d in args.directories.split(",") if d.strip()]
    entries = json.loads(args.compile_commands.read_text())

    counts = Counter()
    filtered = []
    sample = {}
    for entry in entries:
        file = entry.get("file", "")
        parts = Path(file).parts
        matched = None
        for directory in directories:
            if f"/{directory}/" in file:
                matched = directory
                break
        if matched is None:
            continue
        counts[matched] += 1
        filtered.append(entry)
        if matched not in sample or len(file) < len(sample[matched]):
            sample[matched] = entry

    summary = {
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "source": str(args.compile_commands),
        "total_entries": len(entries),
        "target_directories": directories,
        "target_entries": len(filtered),
        "entries_per_directory": dict(sorted(counts.items())),
        "compiler_sample": {directory: sample[directory].get("command", "").split()[0] for directory in sample},
    }
    if args.json_out is not None:
        args.json_out.parent.mkdir(parents=True, exist_ok=True)
        args.json_out.write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n")
    if args.filter_out is not None:
        args.filter_out.parent.mkdir(parents=True, exist_ok=True)
        args.filter_out.write_text(json.dumps(filtered, indent=2) + "\n")
    print(json.dumps({k: summary[k] for k in ("total_entries", "target_entries", "entries_per_directory")}))


if __name__ == "__main__":
    main()

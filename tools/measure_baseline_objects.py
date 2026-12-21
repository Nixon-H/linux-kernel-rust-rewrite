#!/usr/bin/env python3
"""Measure which verified baseline Rust artifacts produced objects in a clean kernel build."""

from __future__ import annotations

import argparse
import json
from pathlib import Path


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest", required=True, type=Path)
    parser.add_argument("--build", required=True, type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()

    manifest = json.loads(args.manifest.read_text(encoding="utf-8"))
    rows = []
    seen_objects: set[str] = set()
    for row in manifest["artifacts"]:
        integrated = row["integrated_path"]
        if not integrated.endswith(".rs"):
            raise SystemExit(f"integrated artifact is not a Rust source path: {integrated}")
        obj = integrated[:-3] + ".o"
        present = (args.build / obj).is_file()
        rows.append(
            {
                "source_path": row["source_path"],
                "integrated_path": integrated,
                "object": obj,
                "present": present,
                "duplicate_integrated_path": obj in seen_objects,
            }
        )
        seen_objects.add(obj)

    unique_objects = sorted(seen_objects)
    present_unique = [obj for obj in unique_objects if (args.build / obj).is_file()]
    absent_unique = [obj for obj in unique_objects if not (args.build / obj).is_file()]
    summary = {
        "artifact_rows": len(rows),
        "unique_object_targets": len(unique_objects),
        "present_unique_objects": len(present_unique),
        "absent_unique_objects": len(absent_unique),
        "absent_objects": absent_unique,
        "rows": rows,
        "note": "Object presence in a clean build proves compilation in that configuration, not necessarily runtime execution or linkage into vmlinux.",
    }
    text = json.dumps(summary, indent=2, sort_keys=True) + "\n"
    if args.output:
        args.output.write_text(text, encoding="utf-8")
    print(text, end="")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

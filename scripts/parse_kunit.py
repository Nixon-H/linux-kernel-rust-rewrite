#!/usr/bin/env python3
"""Parse KUnit TAP output from a serial console log into machine-readable JSON."""

from __future__ import annotations

import argparse
import json
import re
import sys
from datetime import datetime, timezone
from pathlib import Path

RESULT_RE = re.compile(r"#\s+([A-Za-z0-9_.-]+):\s+pass:(\d+)\s+fail:(\d+)\s+skip:(\d+)\s+total:(\d+)")
TIMESTAMP_RE = re.compile(r"^\s*\[\s*\d+\.\d+\]\s*")


def clean(line: str) -> str:
    return TIMESTAMP_RE.sub("", line.rstrip("\r\n"))


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("log", type=Path)
    parser.add_argument("--json-out", type=Path)
    args = parser.parse_args()

    suites = {}
    for raw in args.log.read_bytes().decode("utf-8", errors="replace").splitlines():
        match = RESULT_RE.search(clean(raw))
        if match:
            name, passed, failed, skipped, total = match.groups()
            if name == "Totals":
                continue
            suites[name] = {
                "name": name,
                "pass": int(passed),
                "fail": int(failed),
                "skip": int(skipped),
                "total": int(total),
            }

    payload = {
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "source_log": str(args.log),
        "suite_count": len(suites),
        "suites": sorted(suites.values(), key=lambda row: row["name"]),
    }
    text = json.dumps(payload, indent=2, sort_keys=True) + "\n"
    if args.json_out:
        args.json_out.parent.mkdir(parents=True, exist_ok=True)
        args.json_out.write_text(text)
    else:
        sys.stdout.write(text)

    if not suites or any(suite["fail"] for suite in suites.values()):
        raise SystemExit(1)


if __name__ == "__main__":
    main()

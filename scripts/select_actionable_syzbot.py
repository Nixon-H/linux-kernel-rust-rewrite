#!/usr/bin/env python3
"""Select actionable syzbot candidates from enriched dashboard data."""

from __future__ import annotations

import argparse
import json
from datetime import datetime, timezone
from pathlib import Path


def compact(record: dict) -> dict:
    crash = next((crash for crash in record.get("crashes", []) if crash.get("c-reproducer")), {})
    if not crash:
        crash = next((crash for crash in record.get("crashes", []) if crash.get("syz-reproducer")), {})
    return {
        "title": record.get("title"),
        "url": record.get("url"),
        "category": record.get("category"),
        "subsystem": record.get("subsystem"),
        "triage_priority": record.get("triage_priority"),
        "status": record.get("dashboard_status"),
        "first_crash": record.get("first_crash"),
        "last_crash": record.get("last_crash"),
        "cause_commit": record.get("cause_commit"),
        "kernel_source_commits": record.get("kernel_source_commits", []),
        "c_reproducer": crash.get("c-reproducer"),
        "syz_reproducer": crash.get("syz-reproducer"),
        "kernel_config": crash.get("kernel-config"),
        "crash_report": crash.get("crash-report-link"),
        "verification_state": "reported-open; not yet reproduced by this project",
    }


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--input", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--limit", type=int, default=50)
    args = parser.parse_args()

    payload = json.loads(args.input.read_text())
    candidates = [
        compact(record)
        for record in payload.get("bugs", [])
        if "detail_error" not in record
        and not record.get("detail_pending")
        and record.get("triage_priority") in {"high", "medium"}
    ]
    candidates.sort(key=lambda record: (record["triage_priority"] != "high", record["title"] or ""))
    selected = candidates[: args.limit]
    output = {
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "input_complete": payload.get("complete"),
        "input_rate_limited": payload.get("rate_limited"),
        "input_enriched_records": payload.get("enriched_records"),
        "input_requested_records": payload.get("requested_records"),
        "candidate_count": len(selected),
        "candidates": selected,
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(output, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()

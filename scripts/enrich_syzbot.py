#!/usr/bin/env python3
"""Incrementally enrich syzbot index entries through public free JSON endpoints.

The dashboard rate-limits detail requests. This collector is therefore deliberately sequential,
polite, and resumable rather than parallel and aggressive.
"""

from __future__ import annotations

import argparse
import json
import time
import urllib.error
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

USER_AGENT = "linux-rust-research/0.1"
DASHBOARD = "https://syzkaller.appspot.com"


def absolute(path: str | None) -> str | None:
    if not path:
        return path
    return DASHBOARD + path if path.startswith("/") else path


def priority(record: dict) -> str:
    high_impact = {
        "use_after_free",
        "out_of_bounds",
        "data_race",
        "memory_corruption",
        "memory_leak",
        "null_dereference",
        "kernel_panic",
        "deadlock",
    }
    if record.get("has_c_reproducer") and record.get("category") in high_impact:
        return "high"
    if record.get("has_c_reproducer") or record.get("has_syz_reproducer"):
        return "medium"
    return "low"


def fetch_detail(bug: dict) -> dict:
    url = bug["url"] + ("&" if "?" in bug["url"] else "?") + "json=1"
    request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(request, timeout=45) as response:
        detail = json.load(response)

    crashes = []
    kernel_commits = sorted(
        {
            crash.get("kernel-source-commit")
            for crash in detail.get("crashes", [])
            if crash.get("kernel-source-commit")
        }
    )
    for crash in detail.get("crashes", []):
        item = dict(crash)
        for key in ("syz-reproducer", "c-reproducer", "kernel-config", "crash-report-link"):
            item[key] = absolute(item.get(key))
        crashes.append(item)

    return {
        **bug,
        "dashboard_id": detail.get("id"),
        "dashboard_status": detail.get("status"),
        "first_crash": detail.get("first-crash"),
        "last_crash": detail.get("last-crash"),
        "cause_commit": detail.get("cause-commit"),
        "fix_commits": detail.get("fix-commits", []),
        "discussions": detail.get("discussions", []),
        "crashes": crashes,
        "has_syz_reproducer": any(crash.get("syz-reproducer") for crash in crashes),
        "has_c_reproducer": any(crash.get("c-reproducer") for crash in crashes),
        "kernel_source_commits": kernel_commits,
    }


def load_cached_successes(path: Path | None) -> dict[str, dict]:
    if not path or not path.exists():
        return {}
    try:
        payload = json.loads(path.read_text())
    except (OSError, json.JSONDecodeError):
        return {}
    return {
        bug["url"]: bug
        for bug in payload.get("bugs", [])
        if "detail_error" not in bug and bug.get("dashboard_id")
    }


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--input", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--delay", type=float, default=1.0, help="seconds between detail requests")
    parser.add_argument("--limit", type=int, default=0, help="debugging limit; zero means all records")
    args = parser.parse_args()

    source = json.loads(args.input.read_text())
    bugs = source.get("bugs", [])
    if args.limit:
        bugs = bugs[: args.limit]

    cached = load_cached_successes(args.output)
    enriched = []
    errors = 0
    rate_limited = False
    pending = []

    for index, bug in enumerate(bugs):
        if bug["url"] in cached:
            enriched.append(cached[bug["url"]])
            continue
        if rate_limited:
            pending.append({**bug, "detail_pending": True})
            continue
        try:
            enriched.append(fetch_detail(bug))
        except urllib.error.HTTPError as error:
            if error.code == 429:
                rate_limited = True
                pending.append({**bug, "detail_pending": True})
                continue
            errors += 1
            enriched.append({**bug, "detail_error": f"HTTP {error.code}: {error.reason}"})
        except (OSError, urllib.error.URLError, json.JSONDecodeError) as error:
            errors += 1
            enriched.append({**bug, "detail_error": str(error)})
        if index + 1 < len(bugs):
            time.sleep(args.delay)

    for record in enriched:
        record["triage_priority"] = priority(record)
    for bug in pending:
        bug["triage_priority"] = priority(bug)
    enriched.extend(pending)

    payload = {
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "source": source.get("source_url"),
        "requested_records": len(bugs),
        "enriched_records": sum(
            1 for record in enriched if record.get("dashboard_id") and "detail_error" not in record
        ),
        "errors": errors,
        "rate_limited": rate_limited,
        "complete": len(enriched) == len(bugs) and not rate_limited,
        "with_c_reproducer": sum(1 for record in enriched if record.get("has_c_reproducer")),
        "with_syz_reproducer": sum(1 for record in enriched if record.get("has_syz_reproducer")),
        "bugs": enriched,
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Build a deduplicated machine-readable kernel defect inventory.

Inputs are the Linux kernel project's public CVE repository and the JSON produced by
`collect_syzbot.py`. Published kernel CVEs are treated as historical upstream-fixed defects,
not as outstanding work. The generated JSONL stream is gzip-compressed because the complete
inventory is large and changes frequently.
"""

from __future__ import annotations

import argparse
import gzip
import json
from collections import Counter
from datetime import datetime, timezone
from pathlib import Path

CATEGORY_KEYWORDS = [
    ("memory_corruption", ("memory corruption", "corruption")),
    ("use_after_free", ("use-after-free", "use after free")),
    ("out_of_bounds", ("out-of-bounds", "out of bounds", "oob")),
    ("buffer_overflow", ("buffer overflow", "overflowing buffer")),
    ("integer_overflow", ("integer overflow", "integer underflow")),
    ("data_race", ("data race", "race condition")),
    ("deadlock", ("deadlock",)),
    ("memory_leak", ("memory leak",)),
    ("uninitialised_memory", ("uninitialised", "uninitialized")),
    ("reference_counting", ("reference count", "refcount")),
    ("locking", ("locking", "lockdep")),
    ("privilege_escalation", ("privilege escalation", "gain privileges", "root privileges")),
    ("information_disclosure", ("information disclosure", "sensitive information", "leak information")),
    ("denial_of_service", ("denial of service", "crash", "panic", "null pointer dereference")),
]


def classify(text: str) -> str:
    lowered = text.lower()
    for category, needles in CATEGORY_KEYWORDS:
        if any(needle in lowered for needle in needles):
            return category
    return "other"


def first_paragraph(text: str) -> str:
    return " ".join(text.strip().split())[:600]


def load_kernel_cves(vulns_repo: Path) -> list[dict]:
    records = []
    published = vulns_repo / "cve" / "published"
    for path in sorted(published.glob("*/CVE-*.json")):
        try:
            cve = json.loads(path.read_text())
            cna = cve["containers"]["cna"]
        except (OSError, json.JSONDecodeError, KeyError):
            continue
        description = ""
        for item in cna.get("descriptions", []):
            if item.get("lang") == "en":
                description = item.get("value", "")
                break
        affected = cna.get("affected", [])
        files = sorted({file for entry in affected for file in entry.get("programFiles", [])})
        fix_refs = [ref.get("url", "") for ref in cna.get("references", []) if "git.kernel.org" in ref.get("url", "")]
        metrics = cna.get("metrics", [])
        cvss = None
        if metrics and "cvssV3_1" in metrics[0]:
            cvss = metrics[0]["cvssV3_1"].get("baseScore")
        text = cna.get("title", "") + "\n" + description
        records.append(
            {
                "id": path.stem,
                "source": "kernel-cve-repo",
                "inventory": "historical_defect",
                "status": "upstream-fixed-published",
                "title": cna.get("title", ""),
                "category": classify(text),
                "subsystem": files[0].split("/", 1)[0] if files else "unknown",
                "program_files": files,
                "cvss_v3_1": cvss,
                "fix_references": fix_refs[:8],
                "summary": first_paragraph(description),
                "url": f"https://www.cve.org/CVERecord?id={path.stem}",
            }
        )
    return records


def load_syzbot(path: Path) -> list[dict]:
    payload = json.loads(path.read_text())
    records = []
    for index, bug in enumerate(payload.get("bugs", [])):
        records.append(
            {
                "id": f"syzbot-{index:05d}",
                **bug,
                "program_files": [],
                "fix_references": [],
                "cvss_v3_1": None,
                "summary": bug.get("title", ""),
            }
        )
    return records


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--kernel-vulns", type=Path, required=True)
    parser.add_argument("--syzbot-json", type=Path, required=True)
    parser.add_argument("--jsonl-gz", type=Path, required=True)
    parser.add_argument("--summary-json", type=Path, required=True)
    args = parser.parse_args()

    records = load_kernel_cves(args.kernel_vulns) + load_syzbot(args.syzbot_json)
    seen = set()
    deduplicated = []
    for record in records:
        key = (record["source"], record["id"], record["title"])
        if key not in seen:
            seen.add(key)
            deduplicated.append(record)

    args.jsonl_gz.parent.mkdir(parents=True, exist_ok=True)
    with gzip.open(args.jsonl_gz, "wt", encoding="utf-8", compresslevel=9) as output:
        for record in deduplicated:
            output.write(json.dumps(record, sort_keys=True) + "\n")

    summary = {
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "record_count": len(deduplicated),
        "by_inventory": dict(Counter(record["inventory"] for record in deduplicated)),
        "by_status": dict(Counter(record["status"] for record in deduplicated)),
        "by_category": dict(Counter(record["category"] for record in deduplicated).most_common()),
        "by_subsystem": dict(Counter(record["subsystem"] for record in deduplicated).most_common(30)),
        "machine_readable_inventory": str(args.jsonl_gz),
        "notes": [
            "Published kernel CVEs are historical upstream-fixed defects unless independently proven otherwise.",
            "Syzbot records are reported-open defects and require reproduction/triage before remediation.",
        ],
    }
    args.summary_json.parent.mkdir(parents=True, exist_ok=True)
    args.summary_json.write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()

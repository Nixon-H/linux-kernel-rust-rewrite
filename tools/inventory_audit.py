#!/usr/bin/env python3
"""Full-inventory audit for the Linux 7.3.7 C-to-Rust migration program.

Classifies every .c file in the pristine kernel source into migration-relevant
categories, producing the canonical inventory database tracked in the repo.

Categories:
  migrated          — byte-exact Rust transcription recorded in the manifest
  kernel-runtime    — kernel runtime code, migration target (non-arch)
  arch-boundary     — arch/ machine-level code, permanent boundary per directive
  host-tooling      — tools/ + scripts/: userspace/host build utilities, not kernel runtime
  samples           — samples/: example modules, not kernel runtime
  rust-support      — rust/: kernel Rust infrastructure C helpers
  docs-misc         — Documentation/, certs/, usr/ residue

Output: data/inventory-audit.json — the single source of truth for program scope.
"""
import json
import os
import sys

PRISTINE = "/home/nixon/kernel-build-env/pristine-7.3.7"
MANIFEST = "/home/nixon/linux-kernel-rust-rewrite/data/current-verified-manifest.json"
OUT = "/home/nixon/linux-kernel-rust-rewrite/data/inventory-audit.json"


def classify(rel: str) -> str:
    if rel.startswith("arch/"):
        return "arch-boundary"
    if rel.startswith("tools/") or rel.startswith("scripts/"):
        return "host-tooling"
    if rel.startswith("samples/"):
        return "samples"
    if rel.startswith("rust/"):
        return "rust-support"
    if rel.startswith("Documentation/") or rel.startswith("certs/") or rel.startswith("usr/"):
        return "docs-misc"
    return "kernel-runtime"


def main():
    m = json.load(open(MANIFEST))
    migrated = {a["source_path"] for a in m["artifacts"]}

    rows = []
    counts = {}
    for root, _dirs, files in os.walk(PRISTINE):
        for f in files:
            if not f.endswith(".c"):
                continue
            rel = os.path.relpath(os.path.join(root, f), PRISTINE)
            cat = classify(rel)
            status = "migrated" if rel in migrated else "pending"
            rows.append({"path": rel, "category": cat, "status": status})
            key = f"{cat}/{status}"
            counts[key] = counts.get(key, 0) + 1

    rows.sort(key=lambda r: r["path"])
    summary = {
        "total_c_files": len(rows),
        "by_category_status": dict(sorted(counts.items())),
        "migrated_total": sum(1 for r in rows if r["status"] == "migrated"),
        "kernel_runtime_pending": sum(
            1 for r in rows if r["category"] == "kernel-runtime" and r["status"] == "pending"
        ),
    }
    db = {"format": "inventory-audit-v1", "summary": summary, "files": rows}
    json.dump(db, open(OUT, "w"), indent=1)
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()

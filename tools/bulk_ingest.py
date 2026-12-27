#!/usr/bin/env python3
"""Ingest bulk-wave results into the canonical manifest + inventory audit.

Scans /tmp/bulk-wave-*/results.json, adds PASS artifacts to the manifest with
provenance (reference object hash where recorded, artifact hash, wave tag,
verification method), and marks the inventory entries migrated.

Idempotent: existing entries are skipped by artifact_path.
"""
import glob
import hashlib
import json
import os

REPO = "/home/nixon/linux-kernel-rust-rewrite"
MANIFEST = f"{REPO}/data/current-verified-manifest.json"
INVENTORY = f"{REPO}/data/inventory-audit.json"


def sha(p):
    return hashlib.sha256(open(p, "rb").read()).hexdigest()


def main():
    m = json.load(open(MANIFEST))
    existing = {a["artifact_path"] for a in m["artifacts"]}
    added = 0
    waves_seen = set()

    for res_file in sorted(glob.glob("/tmp/bulk-wave-*/results.json")):
        res = json.load(open(res_file))
        tag = res_file.split("bulk-wave-")[1].split("/")[0]
        waves_seen.add(tag)
        wdir = os.path.dirname(res_file)
        for row in res["rows"]:
            if row["verdict"] != "PASS":
                continue
            rel_obj = row["obj"]
            rel_c = rel_obj[:-2] + ".c.rs"
            canon = f"kernel-rust/{rel_c}"
            if canon in existing:
                continue
            full = os.path.join(REPO, canon)
            if not os.path.isfile(full):
                continue
            entry = {
                "artifact_path": canon,
                "integrated_path": None,
                "kind": "bulk-transcription",
                "sha256": sha(full),
                "source_path": rel_obj[:-2] + ".c",
                "reference_obj": rel_obj,
                "wave": tag,
                "verification": "verify_artifact positional deep gate PASS",
            }
            if row.get("obj_sha256"):
                entry["reference_obj_sha256"] = row["obj_sha256"]
            m["artifacts"].append(entry)
            existing.add(canon)
            added += 1

    json.dump(m, open(MANIFEST, "w"), indent=2)

    # inventory status update
    inv = json.load(open(INVENTORY))
    migrated = {a["source_path"] for a in m["artifacts"]}
    changed = 0
    for r in inv["files"]:
        if r["status"] != "migrated" and r["path"] in migrated:
            r["status"] = "migrated"
            changed += 1
    inv["summary"]["migrated_total"] = sum(1 for r in inv["files"] if r["status"] == "migrated")
    inv["summary"]["kernel_runtime_pending"] = sum(
        1 for r in inv["files"] if r["category"] == "kernel-runtime" and r["status"] != "migrated"
    )
    json.dump(inv, open(INVENTORY, "w"), indent=1)

    print(f"manifest +{added} artifacts (total {len(m['artifacts'])}); inventory reclassified {changed}; waves ingested: {len(waves_seen)}")


if __name__ == "__main__":
    main()

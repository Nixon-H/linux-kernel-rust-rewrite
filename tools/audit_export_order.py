#!/usr/bin/env python3
"""Audit `.export_symbol` relocation order for integrated Rust objects.

This is a representation-fidelity audit, not a correctness gate.  In the
current kernel build, modpost consumes `.export_symbol` records and emits one
`___ksymtab+<name>` section per export; the final vmlinux linker script then
uses `SORT(___ksymtab+*)`.  Consequently record order inside one input object
is not a runtime symbol-order semantic.  Count or name differences are more
significant and must be adjudicated separately.

The scan compares manifest rows whose paradigm is `source-level-rust`, whose
source and integrated objects both exist in the active objtree, and whose
oracle object contains at least two export records.
"""

from __future__ import annotations

import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from typing import Any

HEX_RE = re.compile(r"^[0-9a-fA-F]+$")

KNOWN_ADJUDICATIONS = {
    "kernel-rust/lib/objpool.c.rs": (
        "count/name difference is the documented objpool inline-composition deviation: "
        "upstream objpool_pop/objpool_push are header-inline and unexported, while the "
        "migration header declares them out-of-line and the Rust object exports them for "
        "consumers; this remains SYS-OBJPOOL-INLINE structural debt rather than a new "
        "unexplained export mismatch"
    ),
}


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def export_relocations(path: Path) -> list[dict[str, Any]]:
    """Return `.export_symbol` relocations in section-offset order."""
    proc = subprocess.run(
        ["readelf", "-W", "-r", str(path)],
        check=False,
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        raise RuntimeError(f"readelf failed for {path}: {proc.stderr.strip()}")

    entries: list[dict[str, Any]] = []
    in_export_section = False
    for line in proc.stdout.splitlines():
        if line.startswith("Relocation section"):
            in_export_section = ".export_symbol" in line
            continue
        if not in_export_section:
            continue
        if not line.strip():
            if entries:
                break
            continue
        if "Offset" in line and "Type" in line:
            continue
        parts = line.split()
        if len(parts) < 5 or not HEX_RE.match(parts[0]):
            continue
        entries.append(
            {
                "offset": int(parts[0], 16),
                "type": parts[2],
                "symbol": parts[4],
            }
        )
    entries.sort(key=lambda entry: entry["offset"])
    return entries


def oracle_object_path(build: Path, source_path: str) -> Path:
    if source_path.endswith(".c"):
        return build / (source_path[:-2] + ".o")
    return build / (source_path + ".o")


def integrated_object_path(build: Path, integrated_path: str) -> Path:
    if integrated_path.endswith(".rs"):
        return build / (integrated_path[:-3] + ".o")
    return build / (os.path.splitext(integrated_path)[0] + ".o")


def classify(oracle_order: list[str], rust_order: list[str]) -> str:
    if oracle_order == rust_order:
        return "match"
    if Counter(oracle_order) == Counter(rust_order):
        return "order-only"
    if len(oracle_order) != len(rust_order):
        return "count-and/or-name"
    return "name-set"


def scan(manifest_path: Path, build: Path) -> dict[str, Any]:
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    rows: list[dict[str, Any]] = []
    skipped: Counter[str] = Counter()

    for artifact in manifest.get("artifacts", []):
        if artifact.get("paradigm") != "source-level-rust":
            skipped["paradigm-not-source-level-rust"] += 1
            continue
        source_path = artifact.get("source_path")
        integrated_path = artifact.get("integrated_path")
        if not source_path or not integrated_path:
            skipped["missing-source-or-integrated-path"] += 1
            continue
        oracle = oracle_object_path(build, source_path)
        rust = integrated_object_path(build, integrated_path)
        if not oracle.is_file() or not rust.is_file():
            skipped["object-missing-in-active-objtree"] += 1
            continue

        oracle_relocs = export_relocations(oracle)
        rust_relocs = export_relocations(rust)
        oracle_order = [entry["symbol"] for entry in oracle_relocs]
        rust_order = [entry["symbol"] for entry in rust_relocs]
        row = {
            "artifact_path": artifact.get("artifact_path"),
            "kind": artifact.get("kind"),
            "source_path": source_path,
            "integrated_path": integrated_path,
            "oracle_object": str(oracle),
            "rust_object": str(rust),
            "oracle_object_sha256": sha256_file(oracle),
            "rust_object_sha256": sha256_file(rust),
            "oracle_export_count": len(oracle_order),
            "rust_export_count": len(rust_order),
            "oracle_export_order": oracle_order,
            "rust_export_order": rust_order,
            "comparison": classify(oracle_order, rust_order),
        }
        if row["comparison"] != "match":
            oracle_counts = Counter(oracle_order)
            rust_counts = Counter(rust_order)
            row["missing_in_rust"] = sorted((oracle_counts - rust_counts).elements())
            row["extra_in_rust"] = sorted((rust_counts - oracle_counts).elements())
            if row["artifact_path"] in KNOWN_ADJUDICATIONS:
                row["adjudication"] = KNOWN_ADJUDICATIONS[row["artifact_path"]]
        rows.append(row)

    comparable = [row for row in rows if row["oracle_export_count"] >= 2]
    mismatches = [row for row in comparable if row["comparison"] != "match"]
    return {
        "scope": (
            "manifest rows with paradigm=source-level-rust, a source_path, an "
            "integrated_path, and both objects present in the active objtree; "
            "comparable rows are the subset whose oracle object has at least "
            "two .export_symbol relocations"
        ),
        "build": str(build),
        "manifest": str(manifest_path),
        "scanned_rows": len(rows),
        "skipped_rows": dict(sorted(skipped.items())),
        "comparable_multi_export_rows": len(comparable),
        "exact_order_matches": sum(1 for row in comparable if row["comparison"] == "match"),
        "mismatch_rows": len(mismatches),
        "order_only_mismatches": sum(1 for row in mismatches if row["comparison"] == "order-only"),
        "count_or_name_mismatches": sum(1 for row in mismatches if row["comparison"] != "order-only"),
        "comparison_classes": {
            "match": "oracle and Rust relocation-symbol sequences are identical",
            "order-only": "the same relocation-symbol multiset appears in a different section order",
            "count-and/or-name": "export counts differ; missing/extra symbol multisets are listed",
            "name-set": "export counts match but at least one export name differs",
        },
        "semantic_note": (
            "Record order inside .export_symbol is representation fidelity, not a proven "
            "runtime ordering semantic in this build: modpost emits per-symbol ___ksymtab+<name> "
            "sections and the vmlinux linker script applies SORT(___ksymtab+*). Count/name "
            "differences nevertheless require separate adjudication."
        ),
        "known_adjudications": KNOWN_ADJUDICATIONS,
        "pilot_rows": {
            row["artifact_path"]: {
                "comparison": row["comparison"],
                "oracle_export_order": row["oracle_export_order"],
                "rust_export_order": row["rust_export_order"],
                "rust_object_sha256": row["rust_object_sha256"],
            }
            for row in rows
            if row["artifact_path"] in {"kernel-rust/lib/bsearch.c.rs", "kernel-rust/lib/sort.c.rs"}
        },
        "mismatches": mismatches,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest", type=Path, required=True)
    parser.add_argument("--build", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args(argv)

    result = scan(args.manifest.resolve(), args.build.resolve())
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(result, indent=1, sort_keys=True) + "\n", encoding="utf-8")
    print(
        "export-order scan: "
        f"scanned={result['scanned_rows']} "
        f"comparable={result['comparable_multi_export_rows']} "
        f"matches={result['exact_order_matches']} "
        f"mismatches={result['mismatch_rows']} "
        f"order_only={result['order_only_mismatches']} "
        f"count_or_name={result['count_or_name_mismatches']}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())

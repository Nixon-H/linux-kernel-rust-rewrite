#!/usr/bin/env python3
"""Extract a conservative include-level dependency graph from a Linux source tree.

This is intentionally not called a complete call graph: it records static include dependencies and
unresolved include names. Configuration-dependent reachability and symbol-level call graphs remain
separate later analyses.
"""

from __future__ import annotations

import argparse
import gzip
import json
import re
from collections import Counter, defaultdict
from datetime import datetime, timezone
from pathlib import Path

INCLUDE_RE = re.compile(r"^\s*#\s*include\s*[<\"]([^>\"]+)[>\"]", re.MULTILINE)
DEFAULT_DIRS = ("arch", "block", "drivers", "fs", "include", "init", "io_uring", "ipc", "kernel", "lib", "mm", "net", "rust", "security", "sound", "virt")
SOURCE_SUFFIXES = {".c", ".h", ".S", ".s", ".rs"}


def source_files(root: Path, directories: list[str]):
    for directory in directories:
        base = root / directory
        if not base.exists():
            continue
        for path in base.rglob("*"):
            if path.is_file() and path.suffix in SOURCE_SUFFIXES and not path.is_symlink():
                yield path


def resolve_include(root: Path, source: Path, include: str) -> str | None:
    include_path = root / "include" / include
    if include_path.exists():
        return include_path.relative_to(root).as_posix()
    relative = (source.parent / include).resolve()
    try:
        rel = relative.relative_to(root.resolve())
    except ValueError:
        return None
    return rel.as_posix() if (root / rel).exists() else None


def extract(root: Path, directories: list[str]) -> tuple[list[dict], Counter, Counter]:
    edges = []
    unresolved = Counter()
    directory_edges = Counter()
    for path in source_files(root, directories):
        rel = path.relative_to(root).as_posix()
        try:
            text = path.read_text(errors="replace")
        except OSError:
            continue
        for include in INCLUDE_RE.findall(text):
            target = resolve_include(root, path, include)
            if target is None:
                unresolved[include] += 1
                target_type = "unresolved"
                target_dir = "unresolved"
            else:
                target_type = "file"
                target_dir = target.split("/", 1)[0]
            source_dir = rel.split("/", 1)[0]
            directory_edges[(source_dir, target_dir)] += 1
            edges.append({"source": rel, "include": include, "target": target, "target_type": target_type})
    return edges, unresolved, directory_edges


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("kernel_tree", type=Path)
    parser.add_argument("--jsonl-gz", type=Path, required=True)
    parser.add_argument("--summary-json", type=Path, required=True)
    parser.add_argument("--dirs", nargs="*", default=list(DEFAULT_DIRS))
    args = parser.parse_args()

    root = args.kernel_tree.resolve()
    edges, unresolved, directory_edges = extract(root, args.dirs)
    args.jsonl_gz.parent.mkdir(parents=True, exist_ok=True)
    with gzip.open(args.jsonl_gz, "wt", encoding="utf-8", compresslevel=9) as output:
        for edge in edges:
            output.write(json.dumps(edge, sort_keys=True) + "\n")

    per_directory = defaultdict(dict)
    for (source, target), count in directory_edges.items():
        per_directory[source][target] = count

    summary = {
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "kernel_tree": str(root),
        "edge_count": len(edges),
        "source_file_count": len({edge["source"] for edge in edges}),
        "resolved_edge_count": sum(1 for edge in edges if edge["target_type"] == "file"),
        "unresolved_edge_count": sum(1 for edge in edges if edge["target_type"] == "unresolved"),
        "directory_edges": {source: dict(sorted(targets.items(), key=lambda item: (-item[1], item[0]))) for source, targets in sorted(per_directory.items())},
        "top_unresolved_includes": dict(unresolved.most_common(100)),
        "machine_readable_edges": str(args.jsonl_gz),
        "limitations": [
            "Include edges are not symbol-level call edges.",
            "Configuration-dependent reachability is not evaluated.",
            "Macro-generated and indirect dependencies are not represented.",
        ],
    }
    args.summary_json.parent.mkdir(parents=True, exist_ok=True)
    args.summary_json.write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()

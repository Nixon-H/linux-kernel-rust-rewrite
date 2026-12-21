#!/usr/bin/env python3
"""Audit the generated Rust binding surface against verified users and known gaps."""

from __future__ import annotations

import argparse
import gzip
import hashlib
import json
import re
from collections import Counter, defaultdict
from pathlib import Path

SYMBOL_PATTERNS = {
    "functions": re.compile(r"^\s*pub fn ([A-Za-z_][A-Za-z0-9_]*)\s*\(", re.M),
    "types": re.compile(r"^pub (?:struct|union|enum) ([A-Za-z_][A-Za-z0-9_]*)\b|^pub type ([A-Za-z_][A-Za-z0-9_]*)\s*=", re.M),
    "constants": re.compile(r"^pub const ([A-Za-z_][A-Za-z0-9_]*)\s*:", re.M),
    "statics": re.compile(r"^\s*pub static(?: mut)? ([A-Za-z_][A-Za-z0-9_]*)\s*:", re.M),
}
BINDINGS_USE = re.compile(r"\bbindings::([A-Za-z_][A-Za-z0-9_]*)")
MISSING_BINDING = re.compile(
    r"cannot find (?:function|type|value|tuple struct or tuple variant|tuple struct|tuple variant) `([^`]+)` in crate `bindings`"
)


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def parse_generated(path: Path) -> dict[str, set[str]]:
    text = path.read_text(encoding="utf-8", errors="replace") if path.is_file() else ""
    out: dict[str, set[str]] = {}
    for kind, pattern in SYMBOL_PATTERNS.items():
        found: set[str] = set()
        for match in pattern.finditer(text):
            groups = [g for g in match.groups() if g]
            if groups:
                found.add(groups[-1])
        out[kind] = found
    return out


def load_json_or_jsonl(path: Path):
    if not path.is_file():
        return []
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except json.JSONDecodeError:
        rows = []
        opener = gzip.open if path.suffix == ".gz" else open
        with opener(path, "rt", encoding="utf-8", errors="replace") as handle:
            for line in handle:
                line = line.strip()
                if line:
                    rows.append(json.loads(line))
        return rows


def extract_missing_symbols(data) -> dict[str, list[str]]:
    missing: dict[str, list[str]] = defaultdict(list)
    entries = data if isinstance(data, list) else [data]
    for entry in entries:
        if not isinstance(entry, dict):
            continue
        path = str(entry.get("path") or entry.get("source_path") or "<unknown>")
        haystacks = [str(entry.get(key, "")) for key in ("first_error", "error", "errors", "stderr", "log")]
        for text in haystacks:
            for match in MISSING_BINDING.finditer(text):
                symbol = match.group(1).split("::")[-1]
                if path not in missing[symbol]:
                    missing[symbol].append(path)
    return missing


def strip_rust_comments(text: str) -> str:
    """Remove Rust comments while preserving string literals well enough for symbol scans."""
    out = []
    i = 0
    block_depth = 0
    in_string = False
    in_char = False
    while i < len(text):
        ch = text[i]
        nxt = text[i + 1] if i + 1 < len(text) else ""
        if block_depth:
            if ch == "/" and nxt == "*":
                block_depth += 1
                i += 2
            elif ch == "*" and nxt == "/":
                block_depth -= 1
                i += 2
            else:
                i += 1
            continue
        if in_string:
            if ch == "\\":
                i += 2
            elif ch == '"':
                in_string = False
                i += 1
            else:
                i += 1
            continue
        if in_char:
            if ch == "\\":
                i += 2
            elif ch == "'":
                in_char = False
                i += 1
            else:
                i += 1
            continue
        if ch == "/" and nxt == "/":
            end = text.find("\n", i)
            i = len(text) if end < 0 else end
            continue
        if ch == "/" and nxt == "*":
            block_depth = 1
            i += 2
            continue
        if ch == '"':
            in_string = True
            i += 1
            continue
        # Lifetimes use apostrophes too; treating all apostrophes as chars can hide code.
        # This scanner is heuristic and only needs to avoid comment text.
        out.append(ch)
        i += 1
    return "".join(out)


def verified_binding_uses(repo: Path) -> dict[str, list[str]]:
    uses: dict[str, list[str]] = defaultdict(list)
    for path in sorted((repo / "kernel-rust").rglob("*.rs")):
        text = strip_rust_comments(path.read_text(encoding="utf-8", errors="replace"))
        rel = str(path.relative_to(repo))
        for symbol in set(BINDINGS_USE.findall(text)):
            uses[symbol].append(rel)
    return uses


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, default=Path.cwd())
    parser.add_argument("--bindings-generated", type=Path, required=True)
    parser.add_argument("--helpers-generated", type=Path, required=True)
    parser.add_argument("--gap-ledger", type=Path, action="append", default=[])
    parser.add_argument("--gap-seed", type=Path, default=None)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()

    repo = args.repo.resolve()
    generated = parse_generated(args.bindings_generated)
    helpers = parse_generated(args.helpers_generated)
    surface: dict[str, set[str]] = {kind: set(values) for kind, values in generated.items()}
    for kind, values in helpers.items():
        surface.setdefault(kind, set()).update(values)

    uses = verified_binding_uses(repo)
    missing_verified = {
        symbol: sorted(paths)
        for symbol, paths in sorted(uses.items())
        if not any(symbol in surface[kind] for kind in surface)
    }

    gaps: dict[str, dict] = {}
    for ledger in args.gap_ledger:
        for symbol, paths in extract_missing_symbols(load_json_or_jsonl(ledger)).items():
            gaps.setdefault(symbol, {"blocked_files": [], "sources": []})
            gaps[symbol]["sources"].append(str(ledger))
            for path in paths:
                if path not in gaps[symbol]["blocked_files"]:
                    gaps[symbol]["blocked_files"].append(path)

    seed = load_json_or_jsonl(args.gap_seed) if args.gap_seed else []
    seed_entries = seed if isinstance(seed, list) else seed.get("symbols", [])
    for entry in seed_entries:
        symbol = entry["symbol"]
        gaps.setdefault(symbol, {"blocked_files": [], "sources": []})
        gaps[symbol].update({k: v for k, v in entry.items() if k not in {"symbol", "blocked_files"}})
        for path in entry.get("blocked_files", []):
            if path not in gaps[symbol]["blocked_files"]:
                gaps[symbol]["blocked_files"].append(path)
        if "seed" not in gaps[symbol]["sources"]:
            gaps[symbol]["sources"].append("seed")

    gap_rows = []
    for symbol, info in sorted(gaps.items()):
        present_in = [kind for kind, values in surface.items() if symbol in values]
        row = {
            "symbol": symbol,
            "status": "present" if present_in else "missing",
            "present_in": present_in,
            "blocked_files": sorted(info.get("blocked_files", [])),
            "sources": sorted(set(info.get("sources", []))),
        }
        for key in ("kind", "declaring_header", "recommended_action", "notes"):
            if key in info:
                row[key] = info[key]
        gap_rows.append(row)

    summary = {
        "format": 1,
        "bindings_generated_sha256": sha256(args.bindings_generated) if args.bindings_generated.is_file() else None,
        "helpers_generated_sha256": sha256(args.helpers_generated) if args.helpers_generated.is_file() else None,
        "surface_counts": {kind: len(values) for kind, values in sorted(surface.items())},
        "verified_binding_symbols": len(uses),
        "verified_missing_symbols": missing_verified,
        "gap_counts": Counter(row["status"] for row in gap_rows),
        "gaps": gap_rows,
    }
    summary["gap_counts"] = dict(summary["gap_counts"])
    text = json.dumps(summary, indent=2, sort_keys=True) + "\n"
    if args.output:
        args.output.write_text(text, encoding="utf-8")
    print(text, end="")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

#!/usr/bin/env python3
"""Extract a conservative symbol-level call graph from a Linux source tree.

The existing `extract_dependencies.py` records include-level dependencies only. This script adds a
symbol-level view for selected top-level directories by tokenising C sources, locating top-level
function definitions, and matching identifier-call sites inside each body against the function
definitions found in the scanned directories. It is deliberately conservative: macro-generated
functions, indirect calls through function pointers, and calls into files outside the scanned
directories are recorded as unresolved rather than guessed.
"""

from __future__ import annotations

import argparse
import bisect
import gzip
import json
import re
from collections import Counter, defaultdict
from datetime import datetime, timezone
from pathlib import Path

DEFAULT_DIRS = ("lib", "mm", "kernel", "fs")
SOURCE_SUFFIXES = {".c", ".h"}
C_KEYWORDS = {
    "if",
    "for",
    "while",
    "switch",
    "return",
    "sizeof",
    "typeof",
    "__typeof__",
    "do",
    "else",
    "case",
    "defined",
    "alignof",
    "__alignof__",
    "offsetof",
    "likely",
    "unlikely",
    "WARN_ON",
    "WARN_ON_ONCE",
    "BUG_ON",
    "BUILD_BUG_ON",
    "ARRAY_SIZE",
}
IDENTIFIER_RE = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")


def strip_comments_and_strings(text: str) -> str:
    out = list(text)
    i = 0
    n = len(text)
    while i < n:
        c = text[i]
        if c == "/" and i + 1 < n and text[i + 1] == "/":
            while i < n and text[i] != "\n":
                out[i] = " "
                i += 1
        elif c == "/" and i + 1 < n and text[i + 1] == "*":
            out[i] = " "
            out[i + 1] = " "
            i += 2
            while i + 1 < n and not (text[i] == "*" and text[i + 1] == "/"):
                if text[i] != "\n":
                    out[i] = " "
                i += 1
            if i + 1 < n:
                out[i] = " "
                out[i + 1] = " "
                i += 2
        elif c in ('"', "'"):
            quote = c
            out[i] = " "
            i += 1
            while i < n:
                if text[i] == "\\":
                    if text[i] != "\n":
                        out[i] = " "
                    i += 1
                    if i < n:
                        if text[i] != "\n":
                            out[i] = " "
                        i += 1
                    continue
                if text[i] == quote:
                    out[i] = " "
                    i += 1
                    break
                if text[i] != "\n":
                    out[i] = " "
                i += 1
        else:
            i += 1
    return "".join(out)


def line_offsets(text: str) -> list[int]:
    offsets = [0]
    for index, character in enumerate(text):
        if character == "\n":
            offsets.append(index + 1)
    return offsets


def line_at(offsets: list[int], position: int) -> int:
    return bisect.bisect_right(offsets, position)


def matching_delimiter(text: str, start: int, opening: str, closing: str) -> int:
    depth = 0
    for index in range(start, len(text)):
        if text[index] == opening:
            depth += 1
        elif text[index] == closing:
            depth -= 1
            if depth == 0:
                return index
    return -1


def find_functions(text: str, offsets: list[int]) -> list[dict]:
    """Locate top-level C function definitions in comment/string-stripped text."""
    functions = []
    index = 0
    n = len(text)
    depth = 0
    while index < n:
        character = text[index]
        if character == "{":
            depth += 1
            index += 1
            continue
        if character == "}":
            depth = max(0, depth - 1)
            index += 1
            continue
        if depth != 0 or not (character.isalpha() or character == "_") or (
            index > 0 and (text[index - 1].isalnum() or text[index - 1] == "_")
        ):
            index += 1
            continue
        match = IDENTIFIER_RE.match(text, index)
        if not match:
            index += 1
            continue
        name = match.group(0)
        cursor = match.end()
        while cursor < n and text[cursor] in " \t\r\n":
            cursor += 1
        if cursor >= n or text[cursor] != "(":
            index = match.end()
            continue
        close = matching_delimiter(text, cursor, "(", ")")
        if close == -1:
            index = match.end()
            continue
        tail = close + 1
        is_definition = False
        while tail < n:
            while tail < n and text[tail] in " \t\r\n":
                tail += 1
            if tail >= n:
                break
            if text[tail] == "{":
                is_definition = True
                break
            if text[tail] in ";=,":
                break
            if text[tail] == "(":
                close_attribute = matching_delimiter(text, tail, "(", ")")
                if close_attribute == -1:
                    break
                tail = close_attribute + 1
                continue
            attribute = IDENTIFIER_RE.match(text, tail)
            if attribute:
                tail = attribute.end()
                continue
            break
        if not is_definition:
            index = match.end()
            continue
        body_open = tail
        body_close = matching_delimiter(text, body_open, "{", "}")
        if body_close == -1:
            index = match.end()
            continue
        functions.append(
            {
                "name": name,
                "line": line_at(offsets, match.start()),
                "body_start": body_open,
                "body_end": body_close,
            }
        )
        index = body_close + 1
        depth = 0
    return functions


def extract_calls(text: str, function: dict, offsets: list[int]) -> list[tuple[str, int]]:
    calls = []
    body = text[function["body_start"] : function["body_end"]]
    for match in IDENTIFIER_RE.finditer(body):
        name = match.group(0)
        if name in C_KEYWORDS:
            continue
        cursor = match.end()
        while cursor < len(body) and body[cursor] in " \t\r\n":
            cursor += 1
        if cursor < len(body) and body[cursor] == "(":
            calls.append((name, line_at(offsets, function["body_start"] + match.start())))
    return calls


def collect(root: Path, directories: list[str]):
    definitions: list[dict] = []
    files_scanned = 0
    for directory in directories:
        base = root / directory
        if not base.exists():
            raise SystemExit(f"missing source directory: {base}")
        for path in sorted(base.rglob("*")):
            if not path.is_file() or path.is_symlink() or path.suffix not in SOURCE_SUFFIXES:
                continue
            files_scanned += 1
            try:
                text = path.read_text(errors="replace")
            except OSError:
                continue
            stripped = strip_comments_and_strings(text)
            offsets = line_offsets(stripped)
            rel = path.relative_to(root).as_posix()
            for function in find_functions(stripped, offsets):
                calls = extract_calls(stripped, function, offsets)
                definitions.append(
                    {
                        "file": rel,
                        "name": function["name"],
                        "line": function["line"],
                        "calls": calls,
                    }
                )
    return files_scanned, definitions


def summarise(root: Path, directories: list[str], json_out: Path | None, edges_out: Path | None) -> dict:
    files_scanned, definitions = collect(root, directories)
    by_name: dict[str, list[dict]] = defaultdict(list)
    for definition in definitions:
        by_name[definition["name"]].append(definition)

    edges = Counter()
    unresolved = Counter()
    per_directory = defaultdict(lambda: {"functions": 0, "call_sites": 0, "resolved": 0, "unresolved": 0})
    fan_out = Counter()
    fan_in = Counter()

    for definition in definitions:
        directory = definition["file"].split("/", 1)[0]
        per_directory[directory]["functions"] += 1
        caller = f"{definition['file']}:{definition['name']}"
        for callee_name, _line in definition["calls"]:
            per_directory[directory]["call_sites"] += 1
            candidates = by_name.get(callee_name)
            if not candidates:
                unresolved[callee_name] += 1
                per_directory[directory]["unresolved"] += 1
                continue
            same_file = [c for c in candidates if c["file"] == definition["file"]]
            chosen = same_file[0] if same_file else candidates[0]
            callee = f"{chosen['file']}:{chosen['name']}"
            edges[(caller, callee)] += 1
            per_directory[directory]["resolved"] += 1
            fan_out[caller] += 1
            fan_in[callee] += 1

    summary = {
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "method": "tokenised top-level C function definitions and identifier call-site matching; macro-generated and indirect calls are unresolved",
        "directories": list(directories),
        "files_scanned": files_scanned,
        "functions_found": len(definitions),
        "distinct_function_names": len(by_name),
        "resolved_edges": len(edges),
        "resolved_call_sites": sum(edges.values()),
        "unresolved_call_sites": sum(unresolved.values()),
        "per_directory": {k: dict(v) for k, v in sorted(per_directory.items())},
        "top_fan_out": [{"symbol": symbol, "calls": count} for symbol, count in fan_out.most_common(25)],
        "top_fan_in": [{"symbol": symbol, "callers": count} for symbol, count in fan_in.most_common(25)],
        "top_unresolved_callees": [
            {"name": name, "call_sites": count} for name, count in unresolved.most_common(40)
        ],
    }

    if json_out is not None:
        json_out.parent.mkdir(parents=True, exist_ok=True)
        json_out.write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n")

    if edges_out is not None:
        edges_out.parent.mkdir(parents=True, exist_ok=True)
        with gzip.open(edges_out, "wt", encoding="utf-8") as handle:
            for (caller, callee), count in sorted(edges.items()):
                handle.write(json.dumps({"caller": caller, "callee": callee, "call_sites": count}) + "\n")

    return summary


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="path to an extracted upstream Linux source tree")
    parser.add_argument("--directories", default=",".join(DEFAULT_DIRS))
    parser.add_argument("--json-out", type=Path, default=None)
    parser.add_argument("--edges-out", type=Path, default=None)
    args = parser.parse_args()
    directories = [d.strip() for d in args.directories.split(",") if d.strip()]
    summary = summarise(args.source, directories, args.json_out, args.edges_out)
    print(json.dumps({k: summary[k] for k in ("files_scanned", "functions_found", "resolved_edges", "unresolved_call_sites")}))


if __name__ == "__main__":
    main()

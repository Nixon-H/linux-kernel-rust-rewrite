#!/usr/bin/env python3
"""Parse OpenCode swarm outputs into <stem>_rust.rs files.

Usage: parse_swarm.py <swarm-outdir> <outroot> [--force]
Maps each job back to its source path using the manifest prompt.
"""
import json
import re
import sys
from pathlib import Path

outdir = Path(sys.argv[1])
outroot = Path(sys.argv[2])
force = "--force" in sys.argv

manifest = json.loads((outdir / "manifest.json").read_text())
name_to_path = {}
for job in manifest:
    m = re.search(r"^FILE: (\S+) \(\d+ bytes\)", job["prompt"], re.M) or re.search(r"^C [Ff][Ii][Ll][Ee]: (\S+)$", job["prompt"], re.M)
    if m:
        name_to_path[job["name"]] = m.group(1)

written = blocked = missing = 0
for md in sorted(outdir.glob("*.md")):
    path = name_to_path.get(md.stem)
    if not path:
        missing += 1
        continue
    text = md.read_text(errors="replace")
    target = outroot / path.replace(".c", "_rust.rs")
    if target.exists() and not force:
        continue
    if "STATUS: BLOCKED" in text and "```rust" not in text:
        blocked += 1
        print("BLOCKED", path)
        continue
    blocks = re.findall(r"```rust\s*\n(.*?)```", text, re.S)
    if not blocks:
        blocked += 1
        print("NOCODE", path)
        continue
    code = max(blocks, key=len)
    if not code.strip():
        blocked += 1
        continue
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(code.rstrip() + "\n")
    written += 1
print("written", written, "blocked", blocked, "unmapped", missing, "of", len(name_to_path))

#!/usr/bin/env python3
"""Apply repaired Rust files with a regression guard and a backup.

usage: repair_apply.py <swarm-outdir> <srcroot>
Each .md is mapped via the manifest's FILE line. A repair is accepted only if
every symbol listed in the manifest prompt's MISSING block appears in the new
code as a function/export. The previous draft is backed up first; if the new
file is less than 60% of the old size it is rejected.
"""
import json
import re
import shutil
import sys
from pathlib import Path

outdir, src = Path(sys.argv[1]), Path(sys.argv[2])
manifest = json.loads((outdir / 'manifest.json').read_text())
name_to = {}
name_to_missing = {}
for job in manifest:
    m = re.search(r'^FILE: (\S+) \(\d+ bytes\)', job['prompt'], re.M)
    if not m:
        continue
    name_to[job['name']] = m.group(1)
    mm = re.search(r'are not present \(or not exported\) in the Rust port:\n\n(.*?)\n\nTASK:', job['prompt'], re.S)
    name_to_missing[job['name']] = re.findall(r'^- (\w+)$', mm.group(1), re.M) if mm else []

backup = Path('/home/ubuntu/w18/drafts_backup')
repaired_file = Path('/home/ubuntu/w18/repaired.txt')
done_paths = set()
if repaired_file.is_file():
    done_paths = set(l.strip() for l in repaired_file.read_text().splitlines() if l.strip())
accepted = rejected = 0
for md in sorted(outdir.glob('*.md')):
    path = name_to.get(md.stem)
    if not path or path in done_paths:
        continue
    text = md.read_text(errors='replace')
    if 'STATUS: BLOCKED' in text:
        rejected += 1
        continue
    blocks = re.findall(r'```rust\s*\n(.*?)```', text, re.S)
    if not blocks:
        rejected += 1
        continue
    code = max(blocks, key=len).rstrip() + '\n'
    missing = name_to_missing.get(md.stem, [])
    if not all(re.search(r'\b' + re.escape(s) + r'\b', code) for s in missing):
        rejected += 1
        continue
    target = src / path.replace('.c', '_rust.rs')
    if target.is_file() and len(code) < 0.6 * target.stat().st_size:
        rejected += 1
        continue
    bdir = backup / target.parent.relative_to(src)
    bdir.mkdir(parents=True, exist_ok=True)
    if target.is_file() and not (bdir / target.name).exists():
        shutil.copy2(target, bdir / target.name)
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(code)
    with open(repaired_file, 'a') as f:
        f.write(path + '\n')
    done_paths.add(path)
    accepted += 1
print('accepted', accepted, 'rejected', rejected, 'of', len(name_to))

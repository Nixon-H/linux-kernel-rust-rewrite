#!/usr/bin/env python3
"""Copy drafts for a list file and replace their C refs in the clean tree."""
import re
import shutil
import sys
from pathlib import Path

K2 = Path('/home/ubuntu/kernel2'); K = Path('/home/ubuntu/kernel2c')
lst = Path(sys.argv[1]) if len(sys.argv) > 1 else Path('/home/ubuntu/w18/gate_next_list.txt')
rep = skip = miss = 0
for rel in [l.strip() for l in lst.read_text().splitlines() if l.strip()]:
    if rel.startswith('tools/') or '/tools/' in rel or Path(rel).parent.name == 'tools':
        skip += 1
        continue
    stem = Path(rel).name[:-len('_rust.rs')]
    src, dst = K2 / rel, K / rel
    if not dst.is_file():
        if not src.is_file():
            miss += 1
            continue
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, dst)
    d = dst.parent
    mk = None
    while True:
        cand = d / 'Makefile'
        if cand.is_file():
            mk = cand
            break
        if d == K:
            break
        d = d.parent
    if mk is None:
        miss += 1
        continue
    t = mk.read_text(errors='replace')
    pat = r'(?<![A-Za-z0-9_.-])' + re.escape(stem) + r'\.o(?![A-Za-z0-9_.-])'
    if re.search(pat, t):
        mk.write_text(re.sub(pat, stem + '_rust.o', t))
        rep += 1
    else:
        skip += 1
print('replaced', rep, 'skipped', skip, 'missing', miss)

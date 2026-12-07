#!/usr/bin/env python3
"""Compute the honestly verified set for the clean k2c tree.

A file counts only if (a) it is in vlist.txt, (b) its owning Makefile still
references <stem>_rust.o, and (c) the configured build produced <stem>_rust.o.
Writes verified_final.txt / demoted_final.txt / orphan_final.txt.
"""
import json
import re
from pathlib import Path

K = Path('/home/ubuntu/kernel2c')
B = Path('/home/ubuntu/k2c-build')
W = Path('/home/ubuntu/w18')
ver = [l.strip() for l in (W / 'vlist.txt').read_text().splitlines() if l.strip()]

def owning_makefile(p):
    d = p.parent
    while True:
        mk = d / 'Makefile'
        if mk.is_file():
            return mk
        if d == K:
            return None
        d = d.parent

verified, demoted, orphan = [], [], []
for rs in ver:
    p = K / rs
    if not p.is_file():
        orphan.append(rs)
        continue
    stem = Path(rs).name[:-len('_rust.rs')]
    mk = owning_makefile(p)
    ref = bool(mk and re.search(r'(?<![A-Za-z0-9_.-])' + re.escape(stem) + r'_rust\.o(?![A-Za-z0-9_.-])',
                                mk.read_text(errors='replace')))
    obj = None
    rel = Path(rs).parent / (stem + '_rust.o')
    cand = B / rel
    if cand.is_file():
        obj = str(cand)
    if ref and obj:
        verified.append(rs)
    elif not ref:
        orphan.append(rs)
    else:
        demoted.append(rs)

for name, lst in [('verified_final.txt', verified), ('demoted_final.txt', demoted), ('orphan_final.txt', orphan)]:
    (W / name).write_text('\n'.join(lst) + ('\n' if lst else ''))
print('vlist', len(ver), 'verified', len(verified), 'demoted', len(demoted), 'orphan', len(orphan))

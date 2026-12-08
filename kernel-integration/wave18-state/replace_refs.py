#!/usr/bin/env python3
"""Copy drafts for a list file and replace their C refs in the clean tree.

Also enforces C linkage (#[no_mangle]) on every copied draft, because swarm
outputs are routinely copied over the corrected tree and lose that attribute.
"""
import re
import shutil
import sys
from pathlib import Path

K2 = Path('/home/ubuntu/kernel2'); K = Path('/home/ubuntu/kernel2c')
lst = Path(sys.argv[1]) if len(sys.argv) > 1 else Path('/home/ubuntu/w18/gate_next_list.txt')
rep = skip = miss = 0

def enforce_mangle(p):
    t = p.read_text(errors='replace')
    if 'extern "C" fn' not in t:
        return
    out, changed = [], False
    for l in t.splitlines():
        m = re.match(r'^(\s*)(pub\s+(?:unsafe\s+)?extern\s+"C"\s+fn\b)', l)
        if m and not (out and out[-1].strip() == '#[no_mangle]'):
            out.append(m.group(1) + '#[no_mangle]')
            changed = True
        out.append(l)
    if changed:
        p.write_text('\n'.join(out) + '\n')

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
    enforce_mangle(dst)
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

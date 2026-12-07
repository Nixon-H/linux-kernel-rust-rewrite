#!/usr/bin/env python3
"""Select the next batch of buildable drafts that are not yet integrated."""
import re
from pathlib import Path

W = Path('/home/ubuntu/w18'); K2 = Path('/home/ubuntu/kernel2'); K = Path('/home/ubuntu/kernel2c')
N = 25
buildable = [l.strip() for l in (W / 'buildable_c.txt').read_text().splitlines() if l.strip()]
done = set()
for f in ('gate_done.txt', 'gate_boot_failed.txt'):
    p = W / f
    if p.is_file():
        done |= set(l.strip() for l in p.read_text().splitlines() if l.strip())
demoted = set()
p = W / 'k2c_fix.log'
if p.is_file():
    for l in p.read_text().splitlines():
        if l.startswith('DEMOTE '):
            demoted.add(l.split(' ', 1)[1])
# existing refs in the clean tree
refs = set()
for mk in K.rglob('Makefile'):
    try:
        t = mk.read_text(errors='replace')
    except Exception:
        continue
    d = mk.parent.relative_to(K)
    for m in re.finditer(r'(?<![A-Za-z0-9_.-])([A-Za-z0-9_.-]+)_rust\.o', t):
        refs.add(str(d / (m.group(1) + '_rust.rs')).lstrip('./'))
sel = []
for c in buildable:
    if c.startswith('arch/x86/boot/'):
        continue
    if c.startswith('tools/') or '/tools/' in c or c.endswith('/tools'):
        continue
    rs = c[:-2] + '_rust.rs'
    if rs in done or rs in demoted or rs in refs:
        continue
    if not (K2 / rs).is_file():
        continue
    sel.append(rs)
    if len(sel) >= N:
        break
(W / 'gate_next_list.txt').write_text('\n'.join(sel) + ('\n' if sel else ''))
print('selected', len(sel))

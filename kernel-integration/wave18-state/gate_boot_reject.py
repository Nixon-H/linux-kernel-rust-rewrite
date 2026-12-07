#!/usr/bin/env python3
"""Revert refs for a batch whose boot failed, so the tree stays bootable.

Restores `<stem>.o` when the C source exists, otherwise drops the token.
The drafts themselves are never deleted; they are marked for repair.
"""
import re
import sys
from pathlib import Path

K = Path('/home/ubuntu/kernel2c')
lst = Path(sys.argv[1])
for rel in [l.strip() for l in lst.read_text().splitlines() if l.strip()]:
    stem = Path(rel).name[:-len('_rust.rs')]
    d = (K / rel).parent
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
        continue
    t = mk.read_text(errors='replace')
    mkd = mk.parent
    pat = (r'(?<![A-Za-z0-9_.-])((?:[A-Za-z0-9_.-]+/)*)'
           + re.escape(stem) + r'_rust\.o(?![A-Za-z0-9_.-])')
    def _repl(m):
        prefix = m.group(1)
        if (mkd / prefix / (stem + '.c')).is_file():
            return prefix + stem + '.o'
        return ''
    lines = []
    for l in t.splitlines():
        if stem + '_rust.o' in l:
            l = re.sub(pat, _repl, l).rstrip()
            if re.match(r'^\s*obj-[^+]*\+=\s*$', l):
                continue
        lines.append(l)
    t2 = '\n'.join(lines) + '\n'
    if t2 != t:
        mk.write_text(t2)
print('rejected', len([l for l in lst.read_text().splitlines() if l.strip()]))

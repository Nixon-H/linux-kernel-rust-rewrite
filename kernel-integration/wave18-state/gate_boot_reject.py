#!/usr/bin/env python3
"""Revert refs for a batch whose boot failed, so the tree stays bootable.

Only files actually replaced in the current batch are reverted; files that were
already integrated before the batch are left alone. Restores `<stem>.o` when the
C source exists, otherwise drops the token. Drafts are never deleted.
"""
import re
import sys
from pathlib import Path

W = Path('/home/ubuntu/w18')
K = Path('/home/ubuntu/kernel2c')
replaced = W / 'replaced_this_batch.txt'
if replaced.is_file() and replaced.read_text().strip():
    rels = [l.strip() for l in replaced.read_text().splitlines() if l.strip()]
else:
    lst = Path(sys.argv[1]) if len(sys.argv) > 1 else W / 'gate_next_list.txt'
    rels = [l.strip() for l in lst.read_text().splitlines() if l.strip()]

for rel in rels:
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
print('rejected', len(rels))

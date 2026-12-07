#!/usr/bin/env python3
"""Record which entries of a gated batch are linked with symbols."""
import sys
from pathlib import Path

W = Path('/home/ubuntu/w18')
lst = Path(sys.argv[1])
ver = set((W / 'verified_linked.txt').read_text().split())
ok, bad = [], []
for rel in [l.strip() for l in lst.read_text().splitlines() if l.strip()]:
    (ok if rel in ver else bad).append(rel)
with open(W / 'gate_ok.txt', 'a') as f:
    f.write('\n'.join(ok) + ('\n' if ok else ''))
with open(W / 'gate_bad.txt', 'a') as f:
    f.write('\n'.join(bad) + ('\n' if bad else ''))
with open(W / 'gate_done.txt', 'a') as f:
    f.write('\n'.join(ok + bad) + '\n')
print('gate_ok', len(ok), 'gate_bad', len(bad))

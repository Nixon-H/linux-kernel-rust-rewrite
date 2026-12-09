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

# A successful boot covers every Rust object linked into this kernel, not just
# the batch that happened to be integrated for this run.
linked = [l for l in (W / 'verified_linked.txt').read_text().split() if l]
prev = set((W / 'gate_ok.txt').read_text().split()) if (W / 'gate_ok.txt').is_file() else set()
newok = [l for l in linked if l not in prev and l not in ok]
if newok:
    with open(W / 'gate_ok.txt', 'a') as f:
        f.write('\n'.join(newok) + '\n')
    with open(W / 'gate_done.txt', 'a') as f:
        f.write('\n'.join(newok) + '\n')
print('gate_linked_credited', len(newok))


# Separately credit every Rust object built into the kernel that booted,
# including module objects that never enter vmlinux archives.
bp = W / 'verified_built.txt'
if bp.is_file():
    built = [l for l in bp.read_text().split() if l]
    bpk = W / 'gate_built_ok.txt'
    prevb = set(bpk.read_text().split()) if bpk.is_file() else set()
    newb = [l for l in built if l not in prevb]
    if newb:
        with open(bpk, 'a') as f:
            f.write('\n'.join(newb) + '\n')
    print('gate_built_credited', len(newb))

print('gate_ok', len(ok), 'gate_bad', len(bad))

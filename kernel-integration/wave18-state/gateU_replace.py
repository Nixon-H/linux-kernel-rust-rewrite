#!/usr/bin/env python3
"""Replace C object refs with gate-U Rust objects in the clean tree."""
import re
import shutil
import sys
from pathlib import Path

K = Path('/home/ubuntu/kernel2c'); D = Path('/home/ubuntu/kernel2')
W = Path('/home/ubuntu/w18'); S = W / 'state'
tsv = Path('/home/ubuntu/w18-evidence26/gU.tsv')

replaced = skipped = missing = 0
log = []
for line in tsv.read_text().splitlines():
    parts = line.split('\t')
    if len(parts) != 2 or parts[0] != 'PASS':
        continue
    rel = parts[1]
    if rel.startswith('arch/x86/boot/'):
        continue
    stem = Path(rel).name[:-len('_rust.rs')]
    src, dst = D / rel, K / rel
    if not dst.is_file():
        if src.is_file():
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(src, dst)
        else:
            missing += 1
            log.append('MISSING ' + rel)
            continue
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
        missing += 1
        log.append('NOMK ' + rel)
        continue
    t = mk.read_text(errors='replace')
    t = re.sub(r'(?m)^obj-y \+= ' + re.escape(stem) + r'_rust\.o # gate-gU\n', '', t)
    pat = r'(?<![A-Za-z0-9_.-])' + re.escape(stem) + r'\.o(?![A-Za-z0-9_.-])'
    if re.search(pat, t):
        t = re.sub(pat, stem + '_rust.o', t)
        mk.write_text(t)
        replaced += 1
        log.append('REPLACE ' + rel)
    else:
        mk.write_text(t)
        skipped += 1
        log.append('SKIP ' + rel)
(W / 'gateU_replace.log').write_text('\n'.join(log) + '\n')
for f in ('k2c_build.fail', 'k2c_build.done', 'k2c_boot.done'):
    try:
        (S / f).unlink()
    except FileNotFoundError:
        pass
print('replaced', replaced, 'skipped', skipped, 'missing', missing)

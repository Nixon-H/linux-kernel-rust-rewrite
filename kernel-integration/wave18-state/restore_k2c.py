#!/usr/bin/env python3
"""Restore the verification source tree's Makefiles to the canonical state and
re-apply the known fixes plus refs for the verified set."""
import re
import shutil
from pathlib import Path

K = Path('/home/ubuntu/kernel2c'); REF = Path('/home/ubuntu/k2ref'); W = Path('/home/ubuntu/w18')

# 1. canonical Makefiles
n = 0
for mk in REF.rglob('Makefile'):
    dst = K / mk.relative_to(REF)
    dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(mk, dst)
    n += 1

# 2. known canonical fixes lost by the series
z = K / 'lib/zstd/Makefile'
t = z.read_text()
if 'CONFIG_ZSTD_COMMON' not in t:
    t = t.replace('obj-$(CONFIG_ZSTD_DECOMPRESS) += zstd_decompress.o',
                  'obj-$(CONFIG_ZSTD_DECOMPRESS) += zstd_decompress.o\nobj-$(CONFIG_ZSTD_COMMON) += zstd_common.o')
    z.write_text(t)
lm = K / 'lib/Makefile'
t = lm.read_text()
t = t.replace('obj-$(CONFIG_BTREE) += btree_rust.o', 'obj-y += btree_rust.o')
t = t.replace('obj-$(CONFIG_TEXTSEARCH_BM) += ts_bm.o', 'obj-$(CONFIG_TEXTSEARCH_BM) += ts_bm_rust.o')
t = t.replace('obj-$(CONFIG_TEXTSEARCH_FSM) += ts_fsm.o', 'obj-$(CONFIG_TEXTSEARCH_FSM) += ts_fsm_rust.o')
lm.write_text(t)

# 3. refs for the verified set
ver = set((W / 'verified_linked.txt').read_text().split()) if (W / 'verified_linked.txt').is_file() else set()
added = 0
for rs in sorted(ver):
    p = K / rs
    if not p.is_file():
        continue
    stem = Path(rs).name[:-len('_rust.rs')]
    d = p.parent; mk = None
    while True:
        c = d / 'Makefile'
        if c.is_file():
            mk = c; break
        if d == K: break
        d = d.parent
    if mk is None: continue
    t = mk.read_text(errors='replace')
    if re.search(r'(?<![A-Za-z0-9_.-])' + re.escape(stem) + r'_rust\.o(?![A-Za-z0-9_.-])', t):
        continue
    pat = r'(?<![A-Za-z0-9_.-])' + re.escape(stem) + r'\.o(?![A-Za-z0-9_.-])'
    if re.search(pat, t):
        mk.write_text(re.sub(pat, stem + '_rust.o', t)); added += 1
    else:
        mk.write_text(t.rstrip('\n') + f'\nobj-y += {stem}_rust.o\n'); added += 1
print('makefiles_reset', n, 'refs_added', added, 'verified', len(ver))

#!/usr/bin/env python3
"""Copy drafts for a list file and replace their C refs in the clean tree.

Also enforces C linkage (#[no_mangle]) on every copied draft, because swarm
outputs are routinely copied over the corrected tree and lose that attribute.

If a draft's Makefile entry was dropped entirely (C source deleted and a failed
batch removed the ref), the entry is restored using the variable that referenced
the original C object in the draft store, falling back to obj-y.
"""
import re
import shutil
import sys
from pathlib import Path

W = Path('/home/ubuntu/w18')
K2 = Path('/home/ubuntu/kernel2'); K = Path('/home/ubuntu/kernel2c')
lst = Path(sys.argv[1]) if len(sys.argv) > 1 else Path('/home/ubuntu/w18/gate_next_list.txt')
rep = skip = miss = 0
replaced = []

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

def nearest_mk(root, start):
    d = start
    while True:
        c = d / 'Makefile'
        if c.is_file():
            return c
        if d == root:
            return None
        d = d.parent

def obj_var_for(stem):
    """Variable used for the original C object in the draft store, if simple."""
    smk = nearest_mk(K2, (K2 / rel).parent)
    if smk is None:
        return None
    for line in smk.read_text(errors='replace').splitlines():
        if not re.search(r'(?<![A-Za-z0-9_.-])' + re.escape(stem) + r'\.o(?![A-Za-z0-9_.-])', line):
            continue
        m = re.match(r'^\s*(obj-[A-Za-z0-9_$()@.-]*|lib-y|[A-Za-z0-9_$()@.-]+-(?:y|objs))\s*(?:\+=|=)', line)
        if m:
            return m.group(1)
    return None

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
    mk = nearest_mk(K, dst.parent)
    if mk is None:
        miss += 1
        continue
    t = mk.read_text(errors='replace')
    cpat = r'(?<![A-Za-z0-9_.-])' + re.escape(stem) + r'\.o(?![A-Za-z0-9_.-])'
    rpat = r'(?<![A-Za-z0-9_.-])' + re.escape(stem) + r'_rust\.o(?![A-Za-z0-9_.-])'
    if re.search(cpat, t):
        mk.write_text(re.sub(cpat, stem + '_rust.o', t))
        rep += 1
        replaced.append(rel)
    elif re.search(rpat, t):
        skip += 1
    else:
        var = obj_var_for(stem)
        line = (var or 'obj-y') + ' += ' + stem + '_rust.o'
        mk.write_text(t.rstrip('\n') + '\n' + line + '\n')
        rep += 1
        replaced.append(rel)
(W / 'replaced_this_batch.txt').write_text('\n'.join(replaced) + ('\n' if replaced else ''))
print('replaced', rep, 'skipped', skip, 'missing', miss)

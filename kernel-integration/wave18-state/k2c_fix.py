#!/usr/bin/env python3
"""Fix or demote failing Rust drafts in the clean k2c tree based on a build log.

usage: k2c_fix.py <buildlog> [<buildlog2>]
- E0659 `X` is ambiguous: insert `use kernel::bindings::X;` into the file.
- Any other compile error in <file>_rust.rs: demote the Makefile reference to C.
- Link-time undefined symbol: demote the owning _rust.o if identifiable.
Prints counts; appends every demotion/repair to /home/ubuntu/w18/k2c_fix.log.
"""
import os
import subprocess
import re
import sys
from pathlib import Path

root = Path('/home/ubuntu/kernel2c')
drafts = Path('/home/ubuntu/kernel2')
log = '\n'.join(Path(p).read_text(errors='replace') for p in sys.argv[1:])

# 0. references with no source: restore the draft if it exists, else demote
import shutil
no_rule = []
for m in re.finditer(r"No rule to make target '([^']+?_rust\.o)'", log):
    rel = m.group(1)
    rs = rel[:-2] + '.rs'
    src = drafts / rs
    if not (root / rs).is_file() and src.is_file():
        (root / rs).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, root / rs)
    elif not (root / rs).is_file():
        no_rule.append(rs)

repaired = []
demoted = []

# 1. ambiguity repairs
for m in re.finditer(r'error\[E0659\]: `(\w+)` is ambiguous\n(?:.*?\n){0,8}?\s*--> ([^\s:]+\.rs):(\d+):', log):
    name, rel, line = m.group(1), m.group(2), int(m.group(3))
    p = Path(rel)
    if not p.is_absolute():
        p = root / rel
    if not p.is_file() or '/rust/' in str(p):
        continue
    t = p.read_text(errors='replace')
    if re.search(r'^use kernel::bindings::' + re.escape(name) + r'\s*;', t, re.M):
        continue
    # insert after the last top-level `use ...;` line
    lines = t.splitlines()
    idx = 0
    for i, l in enumerate(lines[:80]):
        if re.match(r'^use .*;\s*$', l):
            idx = i + 1
    lines.insert(idx, 'use kernel::bindings::%s;' % name)
    p.write_text('\n'.join(lines) + '\n')
    repaired.append((rel, name))

# 2. compile failures -> demote (files repaired above get another chance)
repaired_abs = {'/home/ubuntu/kernel2c/' + rel for rel, _ in repaired}
failed_rs = set()
for m in re.finditer(r'Error \d+\]\s+(/home/ubuntu/kernel2c/\S+?_rust\.rs)', log):
    failed_rs.add(m.group(1))
# kbuild target errors carry paths relative to the source tree
for m in re.finditer(r'Makefile(?:\.build)?:\d+: ([A-Za-z0-9_./-]+_rust\.o)\] Error', log):
    failed_rs.add('/home/ubuntu/kernel2c/' + m.group(1)[:-2] + '.rs')
for m in re.finditer(r'--> (/home/ubuntu/kernel2c/\S+?_rust\.rs):\d+:\d+\n(?:.*?\n){0,3}?error', log):
    failed_rs.add(m.group(1))
for m in re.finditer(r'-->\s*(/home/ubuntu/kernel2c/\S+?_rust\.rs):', log):
    failed_rs.add(m.group(1))
for rel_abs in sorted(failed_rs - repaired_abs):
    rel = rel_abs.replace('/home/ubuntu/kernel2c/', '')
    if (root / rel).is_file():
        demoted.append(rel)

# 3. link-level undefined symbols
syms = set(re.findall(r'undefined symbol: (\w+)', log))
if syms:
    # a) a Rust port declares the global but forgot #[no_mangle]: insert it
    for p in root.rglob('*_rust.rs'):
        try:
            t = p.read_text(errors='replace')
        except Exception:
            continue
        for sym in sorted(syms):
            pat = r'(?m)^(pub\s+(?:unsafe\s+)?static\s+(?:mut\s+)?' + re.escape(sym) + r'\b)'
            if not re.search(pat, t):
                continue
            if re.search(r'#\[no_mangle\]\s*\n\s*(?:pub\s+)?(?:unsafe\s+)?static\s+(?:mut\s+)?' + re.escape(sym) + r'\b', t):
                continue
            t2 = re.sub(pat, '#[no_mangle]\n\\1', t, count=1)
            if t2 != t:
                p.write_text(t2)
                t = t2
                repaired.append((str(p.relative_to(root)), sym + ' (no_mangle)'))
    # a2) a Rust port defines the fn but lacks C linkage: insert #[no_mangle]
    for sym in sorted(syms):
        for rp in root.rglob('*.rs'):
            try:
                rt = rp.read_text(errors='replace')
            except Exception:
                continue
            if not re.search(r'extern\s+"C"\s+fn\s+' + re.escape(sym) + r'\b', rt):
                continue
            if re.search(r'#\[no_mangle\]\s*(?:\n\s*#\[[^\]]*\]\s*)*\n?\s*(?:pub\s+)?(?:unsafe\s+)?extern\s+"C"\s+fn\s+' + re.escape(sym) + r'\b', rt):
                continue
            rt2 = re.sub(r'(?m)^(\s*)((?:pub\s+)?(?:unsafe\s+)?extern\s+"C"\s+fn\s+' + re.escape(sym) + r'\b)',
                         r'\1#[no_mangle]\n\1\2', rt, count=1)
            if rt2 != rt:
                rp.write_text(rt2)
                repaired.append((str(rp.relative_to(root)), sym + ' (fn no_mangle)'))
    # a3) a Rust static defines the symbol but lacks C linkage: insert #[no_mangle]
    for sym in sorted(syms):
        for rp in root.rglob('*.rs'):
            try:
                rt = rp.read_text(errors='replace')
            except Exception:
                continue
            m = re.search(r'(?m)^(\s*)((?:pub\s+)?static\s+(?:mut\s+)?' + re.escape(sym) + r'\b)', rt)
            if not m:
                continue
            if re.search(r'#\[no_mangle\]\s*\n\s*(?:pub\s+)?static\s+(?:mut\s+)?' + re.escape(sym) + r'\b', rt):
                continue
            rt2 = re.sub(r'(?m)^(\s*)((?:pub\s+)?static\s+(?:mut\s+)?' + re.escape(sym) + r'\b)',
                         r'\1#[no_mangle]\n\1\2', rt, count=1)
            if rt2 != rt:
                rp.write_text(rt2)
                repaired.append((str(rp.relative_to(root)), sym + ' (static no_mangle)'))
    # Symbols that have a Rust definition are integration gaps, not breakage:
    # defer them to the ref-restoration path instead of demoting the provider.
    rust_defs = {}
    for rs in root.rglob('*_rust.rs'):
        try:
            rt = rs.read_text(errors='replace')
        except Exception:
            continue
        for sym in sorted(syms):
            has_body = re.search(r'extern\s+\"C\"\s+fn\s+' + re.escape(sym) + r'\s*\([^;{]*\)\s*(?:->\s*[^;{]+)?\{', rt)
            has_static = re.search(r'#\[no_mangle\][\s\S]{0,200}?\bstatic\s+(?:mut\s+)?' + re.escape(sym) + r'\b', rt)
            if has_body or has_static:
                rust_defs.setdefault(sym, str(rs.relative_to(root)))
    for sym in sorted(rust_defs):
        print('DEFER', sym, rust_defs[sym])
    INLINE_ONLY = {'atomic_read','atomic_set','atomic_dec_and_test','atomic_inc','atomic_dec',
                   'spin_lock_init','spin_lock_irq','spin_lock_irqsave','spin_unlock_irq',
                   'spin_unlock_irqrestore','kzalloc','kcalloc','schedule_work','wake_up',
                   'init_waitqueue_head','kunit_fail_current_test','kunit_kzalloc',
                   'kmalloc','kfree','spin_lock','spin_unlock','spin_lock_bh','spin_unlock_bh',
                   'mutex_lock','mutex_unlock','kunit_log'}
    syms_to_demote = [s for s in sorted(syms) if s not in rust_defs or s in INLINE_ONLY]
    # b) demote the port whose C source defines the symbol (provider)
    for sym in syms_to_demote:
        try:
            hit = subprocess.run(['grep','-rlE', r'^[A-Za-z_].*\b'+sym+r'\s*\(', '--include=*.c', str(root)],
                                 capture_output=True, text=True, timeout=60).stdout
        except Exception:
            hit = ''
        for cf in hit.split()[:6]:
            crs = cf[:-2] + '_rust.rs'
            if Path(crs).is_file():
                demoted.append(crs.replace(str(root)+'/', ''))
                break
    # c) otherwise demote the port that references the unresolved symbol
    #    (macros like get_current are not symbols; the consumer port is broken)
    import subprocess
    build = Path(os.environ.get('KBUILD_DIR', '/home/ubuntu/k2c-build'))
    for obj in build.rglob('*_rust.o'):
        try:
            out = subprocess.run(['nm', str(obj)], capture_output=True, text=True, timeout=20).stdout
        except Exception:
            continue
        if any(re.search(r'\bU ' + re.escape(s) + r'\b', out) for s in syms_to_demote):
            demoted.append(str(obj.relative_to(build))[:-2] + '.rs')


# 4. duplicate symbols: remove the Rust side of the conflict
dups = set(re.findall(r'duplicate symbol: (\w+)', log))
if dups:
    build = Path(os.environ.get('KBUILD_DIR', '/home/ubuntu/k2c-build'))
    core = ('lib/', 'lib/crypto/', 'mm/', 'kernel/', 'fs/', 'net/', 'block/')
    hits = {s: [] for s in dups}
    for obj in build.rglob('*_rust.o'):
        try:
            out = subprocess.run(['nm', '-g', '--defined-only', str(obj)],
                                 capture_output=True, text=True, timeout=20).stdout
        except Exception:
            continue
        for s in dups:
            if re.search(r'\b[TDRB] ' + re.escape(s) + r'\b', out):
                hits[s].append(str(obj.relative_to(build))[:-2] + '.rs')
    for s, rels in hits.items():
        if len(rels) < 2:
            continue
        noncore = [r for r in rels if not r.startswith(core)]
        for r in (noncore or []):
            demoted.append(r)

demoted = sorted(set(demoted) | set(no_rule))
# apply demotions: replace <stem>_rust.o -> <stem>.o in the owning Makefile
demoted_files = []
CORE = ('lib/', 'lib/crypto/', 'mm/', 'kernel/', 'fs/', 'net/', 'block/')
for rel in demoted:
    p = root / rel
    stem = Path(rel).name[:-len('_rust.rs')]
    if rel.startswith(CORE) and not (p.parent / (stem + '.c')).is_file():
        print('KEEP core', rel)
        continue
    d = p.parent
    mk = None
    while True:
        cand = d / 'Makefile'
        if cand.is_file():
            mk = cand
            break
        if d == root:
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
        # C source lives under the same subdirectory prefix as the object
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
        demoted_files.append(rel)

with open('/home/ubuntu/w18/k2c_fix.log', 'a') as f:
    for rel, name in repaired:
        f.write('REPAIR %s %s\n' % (rel, name))
    for rel in demoted_files:
        f.write('DEMOTE %s\n' % rel)
print('ambiguity_repairs', len(repaired), 'demoted', len(demoted_files))

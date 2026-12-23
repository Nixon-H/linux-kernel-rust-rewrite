#!/usr/bin/env python3
"""Classify unmigrated kernel C files by migration-blocking class.

Implements the bulk-pipeline grouping step: for every remaining C source,
determine (a) kbuild wiring and config gate, (b) whether the validation
config builds it, (c) migration state, (d) blocking class — arch-override,
composite-object, already-migrated, config-disabled, or available.

Output: machine-readable JSON + human summary. Classification is
evidence-based heuristics; `available` candidates still require manual
coupling review before batch selection.
"""
import json, os, re, sys

TREE = '/home/nixon/kernel-build-env/tree'
CONFIG = '/home/nixon/kernel-build-env/build/.config'
ARTIFACTS = '/home/nixon/linux-kernel-rust-rewrite/kernel-rust'

def load_config():
    cfg = {}
    for line in open(CONFIG):
        line = line.strip()
        m = re.match(r'^CONFIG_([A-Z0-9_]+)=(y|m)$', line)
        if m: cfg[m.group(1)] = m.group(2)
        m = re.match(r'^# CONFIG_([A-Z0-9_]+) is not set', line)
        if m: cfg[m.group(1)] = 'n'
    return cfg

def parse_makefile(path):
    """Return list of (objname, config-or-objy, lineno) for obj- entries."""
    entries = []
    try:
        lines = open(path).read().splitlines()
    except FileNotFoundError:
        return entries
    # join continuations
    joined, buf = [], ''
    for i, l in enumerate(lines, 1):
        if l.rstrip().endswith('\\'):
            buf += l.rstrip()[:-1] + ' '
            continue
        l2 = buf + l
        buf = ''
        joined.append((i, l2))
    for i, l in joined:
        m = re.match(r'^obj-\$\(CONFIG_([A-Z0-9_]+)\)\s*\+=\s*(.+)$', l.strip())
        if m:
            for obj in m.group(2).split():
                entries.append((obj, m.group(1), i))
            continue
        m = re.match(r'^obj-y\s*\+=\s*(.+)$', l.strip())
        if m:
            for obj in m.group(1).split():
                entries.append((obj, 'y-always', i))
    return joined, entries


# --- kconfig arch/prompt analysis (batch 0175 enhancement) ---
_KSYMS = None
def kconfig_symbols():
    global _KSYMS
    if _KSYMS is not None:
        return _KSYMS
    syms = {}
    for root, dirs, files in os.walk(TREE):
        for f in files:
            if not f.startswith('Kconfig'):
                continue
            try:
                text = open(os.path.join(root, f), errors='ignore').read()
            except OSError:
                continue
            for b in re.split(r'(?m)^(?=(?:menu)?config )', text):
                m = re.match(r'(?:menu)?config\s+([A-Z0-9_]+)', b)
                if not m:
                    continue
                e = syms.setdefault(m.group(1), {'depends': [], 'prompt': False})
                e['depends'].extend(d.strip() for d in re.findall(r'^\s*depends on (.+)$', b, re.M))
                e['prompt'] = e['prompt'] or bool(re.search(r'^\s*(?:tristate|bool)\s+"', b, re.M))
    _KSYMS = syms
    return syms

def arch_gate_classes(gate):
    """Trap classes learned in batches 0172-0173: x86-excluded arch deps,
    promptless (not user-enableable) config symbols."""
    if not gate or gate == 'y-always':
        return []
    info = kconfig_symbols().get(gate)
    if info is None:
        return []
    out = []
    joined = ' && '.join(info['depends'])
    arch_names = ['ARM64','ARM','XTENSA','MICROBLAZE','RISCV','SPARC','MIPS','PPC','S390','ALPHA','M68K','SH','ARC','LOONGARCH','PARISC','X86']
    mentioned = [a for a in arch_names if re.search(r'\b' + a + r'\b', joined)]
    if mentioned and 'X86' not in mentioned:
        out.append('x86-arch-excluded')
    if not info['prompt']:
        out.append('promptless-config')
    return out

def composite_objects(joined):
    """Objects with X-y multi-source composition."""
    comp = {}
    for i, l in joined:
        m = re.match(r'^([A-Za-z0-9_.-]+)-y\s*[:+]?=\s*(.+)$', l.strip())
        if m:
            comp[m.group(1)] = m.group(2).split()
    return comp

def classify_dir(subdir):
    tree = os.path.join(TREE, subdir)
    cfg = load_config()
    mk = os.path.join(tree, 'Makefile')
    joined, entries = parse_makefile(mk)
    comp = composite_objects(joined)
    rows = []
    try:
        files = sorted(f for f in os.listdir(tree) if f.endswith('.c'))
    except FileNotFoundError:
        return rows
    for f in files:
        base = f[:-2]
        obj = base + '.o'
        rust_obj = base + '_rust.o'
        # migration state
        wired = None
        gate = None
        for o, c, i in entries:
            if o in (obj, rust_obj, base + '_rust.o'):
                wired = o
                gate = c
        state = 'unmigrated'
        if any(o == rust_obj for o, c, i in entries):
            state = 'migrated'
        elif not os.path.exists(os.path.join(tree, f)):
            state = 'deleted'
        cls = []
        if state == 'migrated':
            cls.append('already-migrated')
        if base in comp or obj in comp:
            cls.append('composite-object')
        # arch delegation heuristic: same-named file/object in arch/x86
        arch_paths = [os.path.join(TREE, 'arch/x86/lib', f),
                      os.path.join(TREE, 'arch/x86/lib', obj)]
        if any(os.path.exists(p) for p in arch_paths):
            cls.append('arch-shadowed-check')
        if gate and gate != 'y-always':
            v = cfg.get(gate, 'absent')
            if v == 'n' or v == 'absent':
                cls.append(f'config-disabled({gate})')
            else:
                cls.append(f'config-enabled({gate}={v})')
        elif gate == 'y-always':
            cls.append('always-built')
        elif wired is None:
            cls.append('not-wired')
        cls.extend(arch_gate_classes(gate))
        rows.append({
            'file': f'{subdir}/{f}',
            'state': state,
            'wired_obj': wired,
            'gate': gate,
            'classes': cls,
            'loc': sum(1 for _ in open(os.path.join(tree, f), errors='ignore')) if os.path.exists(os.path.join(tree, f)) else 0,
        })
    return rows

def main():
    dirs = sys.argv[1:] or ['lib']
    allrows = []
    for d in dirs:
        allrows.extend(classify_dir(d))
    unmig = [r for r in allrows if r['state'] == 'unmigrated']
    avail = [r for r in unmig if any(c.startswith('config-enabled') or c == 'always-built' for c in r['classes'])
             and not any('arch-shadowed' in c or 'composite' in c or 'x86-arch-excluded' in c or 'promptless' in c for c in r['classes'])]
    ceiling = [r for r in unmig if any('config-disabled' in c for c in r['classes'])
               and not any('arch-shadowed' in c or 'composite' in c or 'x86-arch-excluded' in c or 'promptless' in c for c in r['classes'])]
    shadow = [r for r in unmig if any('arch-shadowed' in c for c in r['classes'])]
    print(f"total scanned: {len(allrows)}  unmigrated: {len(unmig)}")
    print(f"  available-in-validation-config: {len(avail)}")
    for r in sorted(avail, key=lambda x: x['loc']):
        print(f"    {r['loc']:5d}  {r['file']}  [{r['gate']}]")
    print(f"  config-ceilinged (enable to validate): {len(ceiling)}")
    for r in sorted(ceiling, key=lambda x: x['loc'])[:25]:
        print(f"    {r['loc']:5d}  {r['file']}  [{r['gate']}]")
    print(f"  arch-shadowed (needs review): {len(shadow)}")
    json.dump(allrows, open('/home/nixon/linux-kernel-rust-rewrite/data/candidate-classification.json', 'w'), indent=1)
    print("machine-readable: data/candidate-classification.json")

if __name__ == '__main__':
    main()

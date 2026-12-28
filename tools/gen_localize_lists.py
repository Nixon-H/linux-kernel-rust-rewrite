#!/usr/bin/env python3
"""gen_localize_lists.py — generate per-unit objcopy localization lists for
kbuild-integrated rust objects. Composition doctrine 22: oracle-local statics
that rust artifacts emit as exact-name globals must be localized post-compile
to (a) match oracle binding class, (b) avoid vmlinux link collisions.

For each wired unit: scan the canonical artifact for no_mangle extern-C
emissions, compare against oracle binding classes, emit the intersection list
to <tree>/rust-localize/<unit-basename>.list
"""
import os, re, subprocess, sys, json

REPO = '/home/nixon/linux-kernel-rust-rewrite'
TREE = '/home/nixon/kernel-build-env/tree'
BUILD = '/home/nixon/kernel-build-env/build'
OUT = os.path.join(BUILD, 'rust-localize')  # objtree — where kbuild looks
os.makedirs(OUT, exist_ok=True)

def oracle_locals(oracle):
    if not os.path.exists(oracle):
        return set()
    out = subprocess.run(['nm', oracle], capture_output=True, text=True).stdout
    locs = set()
    for line in out.splitlines():
        parts = line.split()
        if len(parts) >= 3 and parts[1] in ('t', 'd', 'b', 'r'):
            locs.add(parts[2])
    return locs

def artifact_globals(path):
    """extract no_mangle'd extern-C fn/static names from the artifact source."""
    try:
        s = open(path, errors='replace').read()
    except Exception:
        return []
    names = []
    # transcription paradigm: .globl directives inside global_asm!
    for m in re.finditer(r'\.globl\s+(\w+)', s):
        names.append(m.group(1))
    # export_name emissions: #[export_name = "sym"]
    for m in re.finditer(r'#\[export_name = "(\w+)"\]', s):
        names.append(m.group(1))
    # fn emissions: #[no_mangle] ... extern "C" fn NAME
    for m in re.finditer(r'#\[no_mangle\][^;{]{0,200}?extern "C" fn (\w+)', s):
        names.append(m.group(1))
    # static emissions
    for m in re.finditer(r'#\[no_mangle\][^;{]{0,120}?static (\w+)', s):
        names.append(m.group(1))
    # global_asm labels are already local-by-default — skip
    return names

results = {}
for root, _, files in os.walk(f'{REPO}/kernel-rust'):
    for f in files:
        if not f.endswith('.c.rs'):
            continue
        rel = os.path.relpath(os.path.join(root, f), f'{REPO}/kernel-rust')
        unit = rel[:-5]  # strip .c.rs
        oracle = os.path.join(BUILD, unit + '.o')
        locs = oracle_locals(oracle)
        if not locs:
            continue
        globals_ = artifact_globals(os.path.join(root, f))
        targets = sorted(set(globals_) & locs)
        # builtin wiring can never expose module entry points — every module-style
        # object emits init_module/cleanup_module as global; linked builtin they
        # collide across objects. Force-localize them whenever the artifact emits.
        for ep in ('init_module', 'cleanup_module'):
            if ep in globals_ and ep not in targets:
                targets.append(ep)
        # list filename must match the kbuild object basename: <base>_rust.o → <base>_rust.list
        base = os.path.basename(unit) + '_rust'
        if targets:
            with open(os.path.join(OUT, base + '.list'), 'w') as fh:
                fh.write('\n'.join(targets) + '\n')
            results[unit] = targets
        else:
            # remove stale list
            p = os.path.join(OUT, base + '.list')
            if os.path.exists(p):
                os.remove(p)
print(f"generated lists for {len(results)} units")
for u, t in sorted(results.items())[:10]:
    print(f"  {u}: {len(t)} syms")
json.dump(results, open('/tmp/localize-manifest.json', 'w'), indent=1)

#!/usr/bin/env python3
"""Mass oracle-validation pipeline — the user's bulk directive applied to validation.

Compiles + oracle-diffs every wired transcription-tier artifact in parallel,
producing a complete scoreboard. MATCH units are then mass-validatable.
"""
import json, os, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

def classify(u):
    """Compile + diff one unit. Returns (unit, verdict, details)."""
    p = f'kernel-rust/{u}.c.rs'
    n = u.replace('/', '_')
    bn = os.path.basename(u)
    oracle = f'/home/nixon/kernel-build-env/build/{u}.o'
    out = f'/tmp/bv-{n}'
    if not os.path.exists(p):
        return (u, 'no-artifact', {})
    if not os.path.exists(oracle):
        return (u, 'no-oracle', {})
    try:
        subprocess.run(['python3', 'tools/compile_genuine_port.py', p, out],
                       capture_output=True, timeout=280)
    except Exception:
        return (u, 'compile-timeout', {})
    obj = f'{out}/{bn}.c.o'
    if not os.path.exists(obj):
        return (u, 'compile-fail', {})
    try:
        r = subprocess.run(['python3', 'tools/oracle_interface_diff.py', oracle, obj, '--json'],
                           capture_output=True, text=True, timeout=60)
        v = json.loads(r.stdout)
    except Exception:
        return (u, 'diff-err', {})
    if v['match']:
        return (u, 'MATCH', {})
    if v.get('shim_contamination'):
        return (u, 'shim', {'shims': v['shim_contamination'][:4]})
    return (u, 'div', {'md': len(v['missing_defined']), 'mu': len(v['missing_undefined']),
                       'xd': len(v['extra_defined_flagged']),
                       'md_list': v['missing_defined'][:4], 'xd_list': v['extra_defined_flagged'][:4]})

def main():
    m = json.load(open('data/current-verified-manifest.json'))
    tree = '/home/nixon/kernel-build-env/tree'
    wired = set()
    for root, _, files in os.walk(tree):
        for f in files:
            if f.endswith('_rust.rs'):
                wired.add(os.path.join(root, f).replace(tree + '/', '').replace('_rust.rs', '.c.rs'))
    frontier = []
    for a in m['artifacts']:
        if a.get('tier') is not None:
            continue
        p = a['artifact_path'].replace('kernel-rust/', '').replace('.c.rs', '')
        if (p + '.c.rs') in wired:
            frontier.append(p)
    frontier = sorted(set(frontier))
    print(f'frontier: {len(frontier)} wired untiered units', flush=True)
    results = {}
    workers = int(sys.argv[1]) if len(sys.argv) > 1 else 6
    with ThreadPoolExecutor(max_workers=workers) as ex:
        for i, (u, verdict, det) in enumerate(ex.map(classify, frontier)):
            results[u] = {'verdict': verdict, **det}
            if i % 20 == 0:
                print(f'{i}/{len(frontier)} done', flush=True)
    json.dump(results, open('data/bulk-validation-scoreboard.json', 'w'), indent=1)
    from collections import Counter
    c = Counter(v['verdict'] for v in results.values())
    print('SCOREBOARD:', dict(c), flush=True)
    matches = [u for u, v in results.items() if v['verdict'] == 'MATCH']
    print(f'MATCH units: {len(matches)}')

if __name__ == '__main__':
    main()

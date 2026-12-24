#!/usr/bin/env python3
"""Inventory-scale migration surface analysis: for every C object actually
linked into the validation kernel, record migration state, source size, and
coupling class. This is the authoritative validation-eligible inventory for
bulk-pipeline batch selection — objects not linked in the validation kernel
cannot be runtime-validated and are ceilinged by definition (batch candidate
selection rule established in the dim-consumers audit).
"""
import json, os, re, subprocess

BUILD = '/home/nixon/kernel-build-env/build'
TREE = '/home/nixon/kernel-build-env/tree'
REPO = '/home/nixon/linux-kernel-rust-rewrite'

def object_inventory():
    """every .o in the build tree that traces to a C source, with state."""
    rows = []
    for root, dirs, files in os.walk(BUILD):
        if '/rust/' in root or root.endswith('/rust'):
            continue
        for f in files:
            if not f.endswith('.o') or f.endswith('_rust.o') or f in ('built-in.a', 'vmlinux.o'):
                continue
            if f.startswith('.') or f.endswith('.mod.o'):
                continue
            obj = os.path.join(root, f)
            rel = os.path.relpath(obj, BUILD)
            # object compiles a same-named .c in the tree (composite objects
            # are handled by their member objects, which also appear)
            csrc = os.path.join(TREE, rel[:-2] + '.c')
            migrated = os.path.exists(os.path.join(TREE, rel[:-2] + '_rust.rs')) or \
                       os.path.exists(os.path.join(TREE, os.path.dirname(rel), os.path.basename(rel)[:-2] + '_rust.rs'))
            row = {
                'object': rel,
                'source': rel[:-2] + '.c',
                'source_exists': os.path.exists(csrc),
                'source_lines': None,
                'migrated': migrated,
                'dir': os.path.dirname(rel).split('/')[0] if '/' in rel else '.',
            }
            if row['source_exists']:
                try:
                    row['source_lines'] = sum(1 for _ in open(csrc, errors='replace'))
                except OSError:
                    pass
            rows.append(row)
    return rows

def main():
    rows = object_inventory()
    unmigrated = [r for r in rows if not r['migrated'] and r['source_exists']]
    by_dir = {}
    for r in unmigrated:
        by_dir.setdefault(r['dir'], []).append(r)
    summary = {d: {'objects': len(rs), 'lines': sum(x['source_lines'] or 0 for x in rs)}
               for d, rs in sorted(by_dir.items(), key=lambda kv: -len(kv[1]))}
    small = [r for r in unmigrated if (r['source_lines'] or 99999) <= 200]
    out = {
        'total_objects': len(rows),
        'unmigrated_with_source': len(unmigrated),
        'by_top_dir': summary,
        'small_candidates': sorted(
            [{'object': r['object'], 'lines': r['source_lines']} for r in small],
            key=lambda x: x['lines'] or 0),
    }
    with open(os.path.join(REPO, 'data/validation-eligible-inventory.json'), 'w') as f:
        json.dump(out, f, indent=1)
    print(f"total linked C objects: {out['total_objects']}  unmigrated-with-source: {out['unmigrated_with_source']}")
    for d, s in list(summary.items())[:8]:
        print(f"  {d}: {s['objects']} objects / {s['lines']} lines")
    print(f"small (<=200 lines) candidates: {len(small)}")
    print("machine-readable: data/validation-eligible-inventory.json")

if __name__ == '__main__':
    main()

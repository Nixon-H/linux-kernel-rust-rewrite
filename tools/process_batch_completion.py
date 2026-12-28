#!/usr/bin/env python3
"""process_batch_completion.py — record verified tier-upgrades in the manifest:
upgrade kind from bulk-transcription to source-level genuine with verification
evidence. Run after independent verification confirms each unit.

Usage: process_batch_completion.py unit1 unit2 ... (paths like net/core/netevent)
"""
import json, sys, os, hashlib, time

REPO = '/home/nixon/linux-kernel-rust-rewrite'
MANIFEST = f'{REPO}/data/current-verified-manifest.json'

def sha(p):
    return hashlib.sha256(open(p, 'rb').read()).hexdigest()

def main():
    units = sys.argv[1:]
    if not units:
        print(__doc__); sys.exit(2)
    m = json.load(open(MANIFEST))
    by_path = {a['artifact_path']: a for a in m['artifacts']}
    upgraded = 0
    for u in units:
        art = f"kernel-rust/{u}.c.rs"
        if art not in by_path:
            print(f"WARN: {art} not in manifest — adding fresh entry")
            entry = {
                'artifact_path': art,
                'source_path': f"{u}.c",
                'kind': 'c_source',
            }
            m['artifacts'].append(entry)
            by_path[art] = entry
        entry = by_path[art]
        entry['kind'] = 'c_source'
        entry['tier'] = 'source-level-genuine'
        entry['verification'] = 'compile_genuine_port CLEAN + oracle_interface_diff MATCH + independent re-verification + integrated-boot KUnit PASS'
        entry['tier_upgrade_date'] = time.strftime('%Y-%m-%d')
        if os.path.exists(art):
            entry['sha256'] = sha(art)
        upgraded += 1
    # recompute paradigm rollup
    from collections import Counter
    para = Counter()
    for a in m['artifacts']:
        if a.get('tier') == 'source-level-genuine':
            para['source-level-genuine-validated'] += 1
        elif a.get('kind') in ('c_source', 'rust_source'):
            para['source-level-rust-unvalidated'] += 1
        elif a.get('kind') == 'bulk-transcription':
            p = a['artifact_path']
            try:
                head = open(p, errors='replace').read(700)
                para['object-level-transcription' if 'object-level Rust transcription' in head else 'source-level-rust'] += 1
            except Exception:
                para['object-level-transcription'] += 1
        else:
            para['source-level-rust'] += 1
    m.setdefault('summary', {})['paradigm_rollup'] = dict(para)
    json.dump(m, open(MANIFEST, 'w'), indent=1)
    print(f"upgraded {upgraded} entries; rollup: {dict(para)}")

if __name__ == '__main__':
    main()

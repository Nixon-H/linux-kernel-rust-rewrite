#!/usr/bin/env python3
"""bulk_validate_csource.py — validate translation-era source-level artifacts against oracles.

For each unvalidated c_source artifact with an available oracle:
  1. compile with compile_genuine_port.py
  2. oracle interface diff (migration oracle preferred, allyes fallback)
  3. record verdict + divergences
Output: JSON report + summary. Designed for incremental resumable operation.
"""
import json, os, subprocess, sys, time

REPO = '/home/nixon/linux-kernel-rust-rewrite'
MIG = '/home/nixon/kernel-build-env/build'
ALLYES = '/home/nixon/kernel-build-env/bulk-build'
REPORT = '/tmp/bulk-validation-report.json'

def compile_unit(art, scratch):
    r = subprocess.run(
        ['python3', f'{REPO}/tools/compile_genuine_port.py', art, scratch],
        capture_output=True, text=True, cwd=REPO, timeout=300)
    return 'COMPILE CLEAN' in r.stdout

def verdict(oracle, obj):
    if not os.path.exists(obj):
        return None, []
    r = subprocess.run(
        ['python3', f'{REPO}/tools/oracle_interface_diff.py', oracle, obj, '--json'],
        capture_output=True, text=True, cwd=REPO, timeout=60)
    try:
        v = json.loads(r.stdout)
        return v['match'], v
    except Exception:
        return None, {'error': r.stdout[-300:] + r.stderr[-200:]}

def main():
    m = json.load(open(f'{REPO}/data/current-verified-manifest.json'))
    done = {}
    if os.path.exists(REPORT):
        done = {r['unit']: r for r in json.load(open(REPORT))}
    units = []
    for a in m['artifacts']:
        if a.get('kind') != 'c_source' or a.get('tier') == 'source-level-genuine':
            continue
        u = a['source_path'].replace('.c', '')
        # oracle selection: migration-build object if present AND not rust-
        # contaminated (integrated units rebuild as rust composites — detectable
        # by _RNv mangling); allyes pristine object as fallback.
        oracle = None
        mig = f'{MIG}/{u}.o'
        if os.path.exists(mig):
            nm = subprocess.run(['nm', mig], capture_output=True, text=True).stdout
            if '_RNv' not in nm and '_RINv' not in nm:
                oracle = mig
        if oracle is None and os.path.exists(f'{ALLYES}/{u}.o'):
            oracle = f'{ALLYES}/{u}.o'
        if oracle:
            units.append((u, a['artifact_path'], oracle))
    print(f"validation queue: {len(units)} units ({len(done)} already processed)")
    results = list(done.values())
    processed = set(done)
    batch = int(sys.argv[1]) if len(sys.argv) > 1 else 40
    count = 0
    for u, art, oracle in units:
        if u in processed or count >= batch:
            continue
        count += 1
        b = os.path.basename(u)
        scratch = f'/tmp/bv-{b}'
        subprocess.run(['rm', '-rf', scratch], capture_output=True)
        rec = {'unit': u, 'oracle': oracle.replace('/home/nixon/kernel-build-env/', ''), 'ts': time.strftime('%H:%M:%S')}
        if not compile_unit(art, scratch):
            rec['verdict'] = 'COMPILE_FAIL'
        else:
            obj = f'{scratch}/{b}.c.o'
            match, detail = verdict(oracle, obj)
            if match is True:
                rec['verdict'] = 'MATCH'
            elif match is False:
                rec['verdict'] = 'DIVERGENCE'
                rec['missing_defined'] = detail.get('missing_defined', [])[:4]
                rec['missing_undefined'] = detail.get('missing_undefined', [])[:4]
                rec['extra_flagged'] = detail.get('extra_defined_flagged', [])[:4]
            else:
                rec['verdict'] = 'ERROR'
        results.append(rec)
        json.dump(results, open(REPORT, 'w'), indent=1)
        print(f"  [{count}/{batch}] {u}: {rec['verdict']}")
    matches = sum(1 for r in results if r['verdict'] == 'MATCH')
    print(f"run complete: {count} processed this run; total {len(results)}; MATCH {matches}")

if __name__ == '__main__':
    main()

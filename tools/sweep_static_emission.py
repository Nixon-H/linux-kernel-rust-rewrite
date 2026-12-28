#!/usr/bin/env python3
"""Fleet-wide static-emission sweep: for div units whose missing_defined symbols
exist in the artifact as mangled/inlined private items, apply export_name renames
mechanically. Verify each with compile+diff; only keep repairs that reduce gaps."""
import json, subprocess, os, re, sys

os.environ['RUSTUP_TOOLCHAIN'] = '1.100.1'
BUILD = '/home/nixon/kernel-build-env/build'

def demangle_hint(sym):
    # rust v0 mangled names embed the fn name — check simple contains
    return sym

def analyze(unit, oracle, obj):
    r = subprocess.run(['python3','tools/oracle_interface_diff.py',oracle,obj,'--json'],
                       capture_output=True, text=True)
    try: v = json.loads(r.stdout)
    except: return None
    return v

def artifact_candidates(art, sym):
    """Check whether artifact source has a private fn/static whose name matches sym."""
    try: s = open(art).read()
    except: return None
    base = sym.lstrip('_')
    # candidate rust item names: exact, or artifact-style variants
    cands = []
    for pat in [rf'fn {re.escape(sym)}\s*\(', rf'fn {re.escape(sym)}_internal\s*\(',
                rf'static {re.escape(sym.upper())}\b', rf'static {re.escape(sym)}\b']:
        m = re.search(pat, s)
        if m:
            cands.append((pat, m.group(0)))
    return cands if cands else None

results = {}
sb = json.load(open('data/bulk-validation-scoreboard.json'))
m = json.load(open('data/current-verified-manifest.json'))
validated = {a['artifact_path'] for a in m['artifacts'] if a.get('tier')=='source-level-genuine'}
divs = [k for k,v in sb.items() if v.get('verdict')=='div']
for unit in divs:
    art = f'kernel-rust/{unit}.c.rs'
    oracle = f'{BUILD}/{unit}.o'
    if not os.path.exists(art) or art in validated: continue
    if not os.path.exists(oracle):
        oracle = f'/home/nixon/kernel-build-env/oracle-objects/{unit}.o'
        if not os.path.exists(oracle): continue
    outdir = f'/tmp/se-{unit.replace("/","_")}'
    r = subprocess.run(['python3','tools/compile_genuine_port.py',art,outdir],
                       capture_output=True, text=True, timeout=240)
    obj = f'{outdir}/{os.path.basename(art)[:-3]}.o'
    if not os.path.exists(obj): continue
    v = analyze(unit, oracle, obj)
    if not v: continue
    md = v.get('missing_defined', [])
    if not md or len(md) > 6: continue
    # for each missing sym — check if artifact has mangled emission in object
    nmout = subprocess.run(['nm', obj], capture_output=True, text=True).stdout
    repairable = []
    for sym in md:
        # look for mangled rust symbol ending in the name
        if re.search(rf'\bt \S*{re.escape(sym.lstrip("_"))}\b', nmout) or sym.lstrip('_') in nmout:
            repairable.append(sym)
    if repairable:
        results[unit] = {'missing': md, 'repairable': repairable}
        print(unit, '->', len(repairable), 'repairable of', len(md), flush=True)
json.dump(results, open('/tmp/emission-sweep.json','w'), indent=1)
print("DONE:", len(results), "units with repairable emissions")

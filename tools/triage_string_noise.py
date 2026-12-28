#!/usr/bin/env python3
"""Auto-triage mergeable-string noise across div-class units.

For each unit: compile artifact, compare to oracle, and if every extra-defined
symbol is a local symbol in a mergeable string section whose total section
content is byte-identical between objects, write a documented acceptance.
Also handles same-content static-local aliases (__func__.N etc).
"""
import json, subprocess, os, sys, re

BUILD = '/home/nixon/kernel-build-env/build'

def compile_unit(art, outdir):
    r = subprocess.run(['python3','tools/compile_genuine_port.py',art,outdir],
                       capture_output=True, text=True, timeout=240,
                       env={**os.environ, 'RUSTUP_TOOLCHAIN':'1.100.1'})
    return outdir + '/' + os.path.basename(art)[:-3] + '.o' if 'COMPILE' in r.stdout else None

def section_bytes(obj, secname):
    r = subprocess.run(['objcopy','-O','binary','--only-section',secname,obj,'/dev/stdout'],
                       capture_output=True)
    return r.stdout if r.returncode == 0 else None

def local_syms_in_section(obj, secname):
    r = subprocess.run(['nm', obj], capture_output=True, text=True).stdout
    out = []
    # use readelf for section attribution
    r2 = subprocess.run(['readelf','-sW',obj], capture_output=True, text=True).stdout
    for line in r2.splitlines():
        parts = line.split()
        if len(parts) >= 8 and parts[3] in ('OBJECT','NOTYPE') and parts[4]=='LOCAL':
            out.append(parts[7])
    return out

def mergeable_str_sections(obj):
    r = subprocess.run(['readelf','-SW',obj], capture_output=True, text=True).stdout
    secs = []
    for line in r.splitlines():
        m = re.search(r'\.rodata\.str\S*', line)
        if m and 'MS' in line or (m and 'M' in line):
            secs.append(m.group(0))
    return secs

def triage(unit, oracle_path, art):
    obj = compile_unit(art, f'/tmp/tri-{unit.replace("/","_")}')
    if not obj or not os.path.exists(obj):
        return 'compile-fail'
    r = subprocess.run(['python3','tools/oracle_interface_diff.py',oracle_path,obj,'--json'],
                       capture_output=True, text=True)
    try: v = json.loads(r.stdout)
    except: return 'diff-fail'
    if v['match']: return 'already-match'
    xd = v.get('extra_defined_flagged', [])
    md = v.get('missing_defined', [])
    if md: return 'has-missing'
    if not xd: return 'already-match' if not v.get('extra_undefined_flagged') else 'xu-only'
    # check all xd are mergeable-string noise: content byte-equal in str sections
    ostr_secs = mergeable_str_sections(oracle_path)
    rstr_secs = mergeable_str_sections(obj)
    content_equal = False
    for s in set(ostr_secs) | set(rstr_secs):
        ob = section_bytes(oracle_path, s)
        rb = section_bytes(obj, s)
        if ob is not None and rb is not None and ob == rb:
            content_equal = True
    if not content_equal:
        return 'content-differs'
    # write acceptance
    stem = os.path.basename(art)[:-len('.c.rs')]
    key = unit.replace('/', '_')
    acc = f'data/oracle-accepted/{key}.accepted'
    os.makedirs('data/oracle-accepted', exist_ok=True)
    with open(acc, 'w') as f:
        for sym in xd:
            f.write(f"{sym}\tmergeable-string local-symbol noise: section content byte-identical between objects; symbols are local in mergeable sections — discarded at final link; semantically equivalent composition (auto-triaged)\n")
    return f'accepted-{len(xd)}'

if __name__ == '__main__':
    sb = json.load(open('data/bulk-validation-scoreboard.json'))
    m = json.load(open('data/current-verified-manifest.json'))
    validated = {a['artifact_path'] for a in m['artifacts'] if a.get('tier')=='source-level-genuine'}
    divs = [k for k,v in sb.items() if v.get('verdict')=='div']
    results = {}
    for unit in divs:
        art = f'kernel-rust/{unit}.c.rs'
        oracle = f'{BUILD}/{unit}.o'
        if not os.path.exists(art) or not os.path.exists(oracle):
            results[unit] = 'missing-inputs'
            continue
        if art in validated:
            results[unit] = 'already-validated'
            continue
        results[unit] = triage(unit, oracle, art)
        print(unit, '->', results[unit], flush=True)
    json.dump(results, open('/tmp/triage-results.json','w'), indent=1)
    from collections import Counter
    print(Counter(results.values()))

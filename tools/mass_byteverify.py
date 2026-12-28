#!/usr/bin/env python3
"""mass_byteverify.py — byte-level verification of transcribed artifacts against oracles.
Unlike oracle_interface_diff (symbol-level), this compares section bytes + relocations."""
import subprocess, sys, os, json
from concurrent.futures import ThreadPoolExecutor

def get_sections(obj):
    out = subprocess.run(['objdump','-h',obj], capture_output=True, text=True).stdout
    secs = {}
    for line in out.splitlines():
        p = line.split()
        if len(p) >= 7 and p[0].isdigit():
            secs[p[1]] = int(p[2],16)
    return secs

def sec_bytes(obj, sec, tmp):
    r = subprocess.run(['objcopy','-O','binary','--only-section',sec,obj,tmp],capture_output=True)
    if r.returncode != 0: return b''
    with open(tmp,'rb') as f: d = f.read()
    os.unlink(tmp)
    return d

def relocs(obj):
    out = subprocess.run(['objdump','-r',obj], capture_output=True, text=True).stdout
    lines = []
    cur = ''
    for l in out.splitlines():
        if l.startswith('RELOCATION RECORDS FOR'):
            cur = l.split('[')[1].rstrip(']') if '[' in l else ''
        elif 'R_X86_64' in l:
            parts = l.split()
            lines.append((cur, parts[0], parts[-1]))
    return sorted(lines)

def verify_unit(artpath):
    unit = artpath.replace('kernel-rust/','').replace('.c.rs','').replace('.rs','')
    base = os.path.basename(unit)
    oracle = f"/home/nixon/kernel-build-env/build/{unit}.o"
    if not os.path.exists(oracle):
        return (unit, 'NO-ORACLE', [])
    out = f"/tmp/mbv-{unit.replace('/','-')}"
    subprocess.run(['rm','-rf',out]); os.makedirs(out, exist_ok=True)
    env = dict(os.environ, RUSTUP_TOOLCHAIN='1.100.1')
    r = subprocess.run(['python3','tools/compile_genuine_port.py',artpath,out],
                       capture_output=True, timeout=300, env=env)
    obj = f"{out}/{base}.c.o"
    if not os.path.exists(obj):
        return (unit, 'COMPILE-FAIL', [])
    o_secs, a_secs = get_sections(oracle), get_sections(obj)
    issues = []
    for s in sorted(set(o_secs) | set(a_secs)):
        if s.startswith('.llvm') or s in ('.comment',): continue
        if o_secs.get(s,0)==0 and a_secs.get(s,0)==0: continue
        tmp = f"/tmp/bvs-{os.getpid()}-{abs(hash(s+unit))%99999}"
        ob = sec_bytes(oracle, s, tmp+'a') if s in o_secs else b''
        ab = sec_bytes(obj, s, tmp+'b') if s in a_secs else b''
        if s not in o_secs and a_secs.get(s,0)>0: issues.append(f"extra:{s}")
        elif s not in a_secs and o_secs.get(s,0)>0: issues.append(f"missing:{s}")
        elif ob != ab: issues.append(f"diff:{s}({len(ob)}vs{len(ab)})")
    ro, ra = relocs(oracle), relocs(obj)
    if ro != ra: issues.append(f"reloc:{len(ro)}vs{len(ra)}")
    return (unit, 'BYTE-EXACT' if not issues else 'FAIL', issues)

if __name__ == '__main__':
    files = [l.strip() for l in open(sys.argv[1]) if l.strip()]
    results = {}
    with ThreadPoolExecutor(max_workers=6) as ex:
        for unit, verdict, issues in ex.map(verify_unit, files):
            results[unit] = {'verdict': verdict, 'issues': issues[:8]}
            print(f"{unit} {verdict}" + (f" {';'.join(issues[:3])}" if issues else ''), flush=True)
    json.dump(results, open(sys.argv[2],'w'), indent=1)

#!/usr/bin/env python3
"""mass_byteverify.py — byte-level verification of transcribed artifacts against oracles.
Unlike oracle_interface_diff (symbol-level), this compares section bytes + relocations."""
import subprocess, sys, os, json, re
from concurrent.futures import ThreadPoolExecutor
from functools import lru_cache

@lru_cache(maxsize=None)
def section_entries(obj):
    """Return ELF section entries in header order.

    objdump/objcopy identify sections only by name, which loses duplicate
    same-name sections (for example three Rust .modinfo emission records).
    readelf preserves index/order/offset/size, allowing byte comparison of the
    concatenated same-name section stream while still aggregating sizes.
    """
    out = subprocess.run(['readelf','-SW',obj], capture_output=True, text=True).stdout
    entries = []
    for line in out.splitlines():
        m = re.match(r'\s*\[\s*(\d+)\]\s+(\S+)\s+(\S+)\s+([0-9a-fA-F]+)\s+([0-9a-fA-F]+)\s+([0-9a-fA-F]+)', line)
        if not m:
            continue
        entries.append({
            'index': int(m.group(1)),
            'name': m.group(2),
            'type': m.group(3),
            'offset': int(m.group(5), 16),
            'size': int(m.group(6), 16),
        })
    return entries

def get_sections(obj):
    secs = {}
    for ent in section_entries(obj):
        secs[ent['name']] = secs.get(ent['name'], 0) + ent['size']
    return secs

def sec_bytes(obj, sec):
    entries = [ent for ent in section_entries(obj) if ent['name'] == sec]
    if not entries:
        return b''
    with open(obj, 'rb') as f:
        chunks = []
        for ent in entries:
            if ent['size'] == 0:
                continue
            if ent['type'] == 'NOBITS':
                chunks.append(b'\0' * ent['size'])
                continue
            f.seek(ent['offset'])
            chunks.append(f.read(ent['size']))
    return b''.join(chunks)

def relocs(obj):
    out = subprocess.run(['objdump','-r',obj], capture_output=True, text=True).stdout
    groups = {}
    cur = ''
    for l in out.splitlines():
        if l.startswith('RELOCATION RECORDS FOR'):
            m = re.search(r'\[([^\]]+)\]', l)
            cur = m.group(1) if m else ''
        elif 'R_X86_64' in l:
            parts = l.split()
            # Full relocation identity: section, offset, type, and target/addend
            # rendering.  The first archived implementation omitted parts[1]
            # (the type); a full-tuple rescan of the 491 post-repair objects
            # found no hidden type-only mismatches, but retaining the type is
            # necessary for the strict byte/reloc contract going forward.  The
            # value list preserves order within each relocation section.  Dict
            # equality deliberately ignores the order of the relocation sections
            # themselves because ELF section/container layout is outside the
            # verifier contract.
            groups.setdefault(cur, []).append((parts[0], parts[1], ' '.join(parts[2:])))
    return groups

def verify_unit(artpath):
    unit = artpath.replace('kernel-rust/','').replace('.c.rs','').replace('.rs','')
    base = os.path.basename(unit)
    oracle = f"/home/nixon/kernel-build-env/build/{unit}.o"
    if not os.path.exists(artpath):
        return (unit, 'NO-ARTIFACT', [])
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

    def metadata_section(name):
        types = {ent['type'] for ent in section_entries(oracle) if ent['name'] == name}
        types |= {ent['type'] for ent in section_entries(obj) if ent['name'] == name}
        return bool(types & {'REL', 'RELA', 'SYMTAB', 'STRTAB'})

    for s in sorted(set(o_secs) | set(a_secs)):
        if s.startswith('.llvm') or s in ('.comment',): continue
        # Match the archived verifier's semantic scope: compare allocated
        # payload sections by bytes and relocation tuples separately.  objcopy
        # yields empty output for non-allocated metadata sections, so symtab,
        # string tables, and relocation section containers were never part of
        # the archived byte comparison surface.  Use ELF types rather than a
        # naming convention because kbuild emits names such as .rela__param.
        if metadata_section(s):
            continue
        if o_secs.get(s,0)==0 and a_secs.get(s,0)==0: continue
        ob = sec_bytes(oracle, s) if s in o_secs else b''
        ab = sec_bytes(obj, s) if s in a_secs else b''
        if s not in o_secs and a_secs.get(s,0)>0: issues.append(f"extra:{s}")
        elif s not in a_secs and o_secs.get(s,0)>0: issues.append(f"missing:{s}")
        elif ob != ab: issues.append(f"diff:{s}({len(ob)}vs{len(ab)})")
    ro, ra = relocs(oracle), relocs(obj)
    if ro != ra:
        nro = sum(len(v) for v in ro.values())
        nra = sum(len(v) for v in ra.values())
        issues.append(f"reloc:{nro}vs{nra}")
    return (unit, 'BYTE-EXACT' if not issues else 'FAIL', issues)

if __name__ == '__main__':
    files = [l.strip() for l in open(sys.argv[1]) if l.strip()]
    results = {}
    with ThreadPoolExecutor(max_workers=6) as ex:
        for unit, verdict, issues in ex.map(verify_unit, files):
            # Keep the machine-readable JSON exhaustive.  The console line is
            # only a progress diagnostic and intentionally prints at most three.
            results[unit] = {'verdict': verdict, 'issue_count': len(issues), 'issues': issues}
            print(f"{unit} {verdict}" + (f" {';'.join(issues[:3])}" if issues else ''), flush=True)
    json.dump(results, open(sys.argv[2],'w'), indent=1)

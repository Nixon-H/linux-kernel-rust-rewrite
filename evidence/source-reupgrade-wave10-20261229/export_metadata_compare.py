#!/usr/bin/env python3
"""Exact .export_symbol metadata comparison for wave-10 standalone objects."""
import hashlib
import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path('/home/nixon/linux-kernel-rust-rewrite')
BUILD = pathlib.Path('/home/nixon/kernel-build-env/build')
OUT = pathlib.Path('/home/nixon/linux-kernel-rust-rewrite/evidence/source-reupgrade-wave10-20261229')
UNITS = [
    ('siphash', BUILD/'lib/siphash.o', pathlib.Path('/tmp/wave10-compile-siphash/siphash.c.o')),
    ('refcount', BUILD/'lib/refcount.o', pathlib.Path('/tmp/wave10-compile-refcount/refcount.c.o')),
    ('mm-interval_tree', BUILD/'mm/interval_tree.o', pathlib.Path('/tmp/wave10-compile-mm-interval/interval_tree.c.o')),
]
HEX = re.compile(r'^[0-9a-fA-F]+$')

def run(cmd):
    p = subprocess.run(cmd, text=True, capture_output=True)
    if p.returncode:
        raise RuntimeError((cmd, p.stderr))
    return p.stdout

def section_present(path, sec):
    for line in run(['readelf','-W','-S',str(path)]).splitlines():
        if sec in line.split():
            return True
    return False

def extract_section(path, sec, dest):
    p = subprocess.run(['objcopy','-O','binary',f'--only-section={sec}',str(path),str(dest)],capture_output=True,text=True)
    if p.returncode:
        return None
    return dest.read_bytes()

def relocs(path, sec):
    text=run(['readelf','-W','-r',str(path)])
    inside=False; out=[]
    for line in text.splitlines():
        if line.startswith('Relocation section'):
            inside = f"'{sec}'" in line or f'{sec}' in line
            continue
        if not inside: continue
        if not line.strip():
            if out: break
            continue
        parts=line.split()
        if len(parts) >= 5 and HEX.match(parts[0]):
            out.append({'offset':int(parts[0],16),'type':parts[2],'symbol':parts[4]})
    return sorted(out,key=lambda x:x['offset'])

def metadata(path, label, unit):
    tmp=OUT/(unit+'.'+label+'.export_symbol.bin')
    if not section_present(path, '.export_symbol'):
        if tmp.exists():
            tmp.unlink()
        return {'present':False,'relocation_count':0,'ordered_records':[]}
    data=extract_section(path,'.export_symbol',tmp)
    if data is None:
        return {'present':False,'relocation_count':0,'ordered_records':[]}
    tmp.write_bytes(data)
    rs=relocs(path,'.export_symbol')
    recsize=16
    records=[]
    for i in range(0,len(data),recsize):
        rec=data[i:i+recsize]
        lic=rec[:8].split(b'\0',1)[0].decode('ascii','replace')
        idx=len(records)
        target=next((r['symbol'] for r in rs if r['offset']==i+8),None)
        records.append({'index':idx,'section_offset':i,'license':lic,'symbol':target})
    return {
        'present': True,
        'size': len(data),
        'sha256': hashlib.sha256(data).hexdigest(),
        'record_count': len(records),
        'relocation_count': len(rs),
        'relocations': rs,
        'ordered_records': records,
        'raw_binary_evidence': str(tmp.name),
    }

result={}
allmatch=True
for unit, oracle, rust in UNITS:
    om=metadata(oracle,'oracle',unit)
    rm=metadata(rust,'rust',unit)
    comparable={
        'present_match': om['present']==rm['present'],
        'size_match': om.get('size',0)==rm.get('size',0),
        'raw_sha256_match': om.get('sha256')==rm.get('sha256'),
        'record_count_match': om.get('record_count',0)==rm.get('record_count',0),
        'relocation_count_match': om.get('relocation_count',0)==rm.get('relocation_count',0),
        'ordered_symbol_license_match': om.get('ordered_records')==rm.get('ordered_records'),
        'relocation_type_sequence_match': [r['type'] for r in om.get('relocations',[])] == [r['type'] for r in rm.get('relocations',[])],
    }
    exact=all(comparable.values())
    allmatch &= exact
    result[unit]={
        'oracle_object':str(oracle),'rust_object':str(rust),
        'oracle':om,'rust':rm,'comparisons':comparable,'exact_export_metadata':exact,
    }
result['all_units_exact_export_metadata']=allmatch
(OUT/'export-metadata-compare.json').write_text(json.dumps(result,indent=1,sort_keys=True)+'\n')
print(json.dumps({u[0]:result[u[0]]['exact_export_metadata'] for u in UNITS},indent=1))
print('all_exact=',allmatch)
sys.exit(0 if allmatch else 1)

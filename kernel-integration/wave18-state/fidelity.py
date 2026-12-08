import re, json
from pathlib import Path
K=Path('/home/ubuntu/kernel2')
KW={'if','for','while','switch','sizeof','return','do','else','typeof','defined'}
def strip_c(t):
    t=re.sub(r'/\*.*?\*/','',t,flags=re.S)
    t=re.sub(r'//[^\n]*','',t)
    t=re.sub(r'(?m)^\s*#.*$','',t)
    return t
def c_funcs(t):
    t=strip_c(t); out=set()
    for m in re.finditer(r'([A-Za-z_][A-Za-z0-9_ \t\*]*?)\b([A-Za-z_][A-Za-z0-9_]*)\s*\(([^;{}]*?)\)\s*\{', t, re.S):
        name=m.group(2)
        if name in KW: continue
        if name.startswith('__') and name.endswith('__'): continue
        out.add(name)
    return out
def c_types(t):
    out=set()
    for m in re.finditer(r'\b(?:struct|union|enum)\s+([A-Za-z_][A-Za-z0-9_]*)\s*\{', strip_c(t)): out.add(m.group(1))
    return out
def c_defines(t):
    out=set()
    for m in re.finditer(r'(?m)^\s*#define\s+([A-Za-z_][A-Za-z0-9_]*)', t):
        n=m.group(1)
        if n.startswith('_'): continue
        out.add(n)
    return out
def c_exports(t):
    ex=set(); gpl=set()
    for m in re.finditer(r'EXPORT_SYMBOL(?:_NS)?_GPL\s*\(\s*(\w+)', t): gpl.add(m.group(1))
    for m in re.finditer(r'EXPORT_SYMBOL(?:_NS)?\s*\(\s*(\w+)', t): ex.add(m.group(1))
    return ex, gpl
def rust_names(t):
    fns=set(re.findall(r'\bfn\s+([A-Za-z_][A-Za-z0-9_]*)', t))
    items=set(re.findall(r'\b(?:const|static)\s+(?:mut\s+)?([A-Za-z_][A-Za-z0-9_]*)', t))
    types=set(re.findall(r'\b(?:struct|enum|union)\s+([A-Za-z_][A-Za-z0-9_]*)', t))
    ex=set(re.findall(r'export_c_symbol(?:_ns)?(?:_gpl)?!\s*\(\s*([A-Za-z_][A-Za-z0-9_]*)', t))
    return fns, items, types, ex
recs=[]; complete=0; nfun=0
for p in sorted(K.rglob('*_rust.rs')):
    c=p.with_name(p.name[:-len('_rust.rs')]+'.c')
    if not c.is_file(): continue
    try: ct=c.read_text(errors='replace'); rt=p.read_text(errors='replace')
    except Exception: continue
    cf=c_funcs(ct); ctys=c_types(ct); cdefs=c_defines(ct); cex,cgpl=c_exports(ct)
    rf,ri,rtys,rex=rust_names(rt)
    have=rf|ri|rtys
    miss_fun=sorted(n for n in cf if n not in have)
    miss_typ=sorted(n for n in ctys if n not in have and n not in rt)
    miss_def=sorted(n for n in cdefs if n not in have)
    miss_exp=sorted((cex|cgpl)-rex)
    ok=not(miss_fun or miss_typ or miss_exp)
    if ok: complete+=1; nfun+=len(cf)
    recs.append({'p':str(c.relative_to(K)),'c_functions':len(cf),'missing_functions':miss_fun,
                 'missing_types':miss_typ,'missing_defines':miss_def[:10],'missing_exports':miss_exp,
                 'complete':ok})
Path('/home/ubuntu/w18/fidelity.json').write_text(json.dumps(recs,indent=1))
print('pairs', len(recs), 'complete', complete, 'incomplete', len(recs)-complete)
miss_counts=[len(r['missing_functions']) for r in recs]
print('files_with_missing_functions', sum(1 for x in miss_counts if x>0))
print('missing_functions_hist', {k:miss_counts.count(k) for k in (1,2,3,4,5) }, 'gt5', sum(1 for x in miss_counts if x>5))
print('files_with_missing_exports', sum(1 for r in recs if r['missing_exports']))
print('files_with_missing_types', sum(1 for r in recs if r['missing_types']))

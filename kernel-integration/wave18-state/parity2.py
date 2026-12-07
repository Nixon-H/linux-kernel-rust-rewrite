import re, sys, json
from pathlib import Path
from collections import Counter
root = Path('/home/ubuntu/zcode-lockdep-src')
rows = []
for tsv in sys.argv[1:]:
    for line in Path(tsv).read_text().splitlines():
        f = line.split('\t')
        if len(f) >= 5 and f[0] == 'PASS':
            rows.append(f[4])
def c_info(c):
    t = c.read_text(errors='replace')
    exp = set(re.findall(r'EXPORT_SYMBOL\s*\(\s*([A-Za-z_]\w*)\s*\)', t))
    gpl = set(re.findall(r'EXPORT_SYMBOL_GPL\s*\(\s*([A-Za-z_]\w*)\s*\)', t))
    ns  = set(re.findall(r'EXPORT_SYMBOL_NS\w*\s*\(\s*([A-Za-z_]\w*)', t))
    funcs = set(re.findall(r'^(?:static\s+)?(?:inline\s+)?(?:unsigned|signed|int|void|bool|long|u8|u16|u32|u64|s8|s16|s32|s64|size_t|ssize_t|char|struct\s+\w+|const\s+\w+)[\s\*]+([A-Za-z_]\w*)\s*\([^;]*\)\s*\{', t, re.M))
    return exp, gpl, ns, funcs
def r_info(r):
    t = r.read_text(errors='replace')
    exp = set(re.findall(r'export_c_symbol!\s*\(\s*([A-Za-z_]\w*)', t))
    gpl = set(re.findall(r'export_c_symbol_gpl!\s*\(\s*([A-Za-z_]\w*)', t))
    ns  = set(re.findall(r'export_c_symbol_ns!\s*\(\s*([A-Za-z_]\w*)', t))
    funcs = set(re.findall(r'#\[no_mangle\][^;{]*?\bfn\s+([A-Za-z_]\w*)', t, re.S))
    return exp, gpl, ns, funcs
out=[]
for rel in rows:
    c = root / rel.replace('_rust.rs', '.c'); r = root / rel
    if not (c.is_file() and r.is_file()): continue
    ce,cg,cn,cf = c_info(c); rex,rg,rn,rf = r_info(r)
    all_c = ce|cg|cn; all_r = rex|rg|rn
    missing = sorted(all_c - all_r); extra = sorted(all_r - all_c)
    gplc = cg; gplr = rg|rn
    gpl_mis = sorted((gplc ^ gplr) - ce)
    fgap = sorted(cf - rf)
    verdict = 'OK'
    if missing or extra: verdict='EXPORT_MISMATCH'
    elif gpl_mis: verdict='GPL_MISMATCH'
    elif fgap: verdict='FUNC_GAP'
    out.append({'path':rel,'verdict':verdict,'missing':missing,'extra':extra,'gpl':gpl_mis,'fgap':fgap[:8]})
Path('/home/ubuntu/w18/parity2.json').write_text(json.dumps(out,indent=1))
print(Counter(x['verdict'] for x in out)); print('checked',len(out))
for x in out:
    if x['verdict']!='OK': print(x['verdict'],x['path'],'miss',x['missing'],'extra',x['extra'],'gpl',x['gpl'],'fgap',x['fgap'])

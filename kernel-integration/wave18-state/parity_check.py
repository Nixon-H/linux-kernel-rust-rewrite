import re, sys, json
from pathlib import Path
root = Path('/home/ubuntu/zcode-lockdep-src')
rows = []
for tsv in sys.argv[1:]:
    for line in Path(tsv).read_text().splitlines():
        f = line.split('\t')
        if len(f) >= 5 and f[0] == 'PASS':
            rows.append(f[4])
def c_symbols(c):
    txt = c.read_text(errors='replace')
    exports = set(re.findall(r'EXPORT_SYMBOL(?:_GPL|_NS)?\s*\(\s*([A-Za-z_][A-Za-z0-9_]*)\s*[,)]', txt))
    gpl = set(re.findall(r'EXPORT_SYMBOL_GPL\s*\(\s*([A-Za-z_][A-Za-z0-9_]*)\s*\)', txt))
    # global function definitions (heuristic: type name(...) { at col 0)
    funcs = set(re.findall(r'^\s*(?:unsigned|signed|int|void|bool|long|u8|u16|u32|u64|s8|s16|s32|s64|size_t|ssize_t|char|struct\s+\w+|const\s+\w+)[\s\*]+([A-Za-z_][A-Za-z0-9_]*)\s*\(', txt, re.M))
    return exports, gpl, funcs
def r_symbols(r):
    txt = r.read_text(errors='replace')
    no_mangle = set(re.findall(r'#\[no_mangle\]\s*(?:pub\s+)?(?:unsafe\s+)?(?:extern\s+"C"\s+)?(?:fn|static)\s+(?:mut\s+)?([A-Za-z_][A-Za-z0-9_]*)', txt))
    exp = set(re.findall(r'export_c_symbol(?:_gpl|_ns)?!\s*\(\s*([A-Za-z_][A-Za-z0-9_]*)', txt))
    expg = set(re.findall(r'export_c_symbol_gpl!\s*\(\s*([A-Za-z_][A-Za-z0-9_]*)', txt))
    fns = set(re.findall(r'(?:pub\s+)?(?:unsafe\s+)?extern\s+"C"\s+fn\s+([A-Za-z_][A-Za-z0-9_]*)', txt))
    return no_mangle | exp, expg, fns
out = []
for rel in rows:
    c = root / rel.replace('_rust.rs', '.c')
    r = root / rel
    if not c.is_file() or not r.is_file():
        continue
    ce, cg, cf = c_symbols(c); rex, rg, rf = r_symbols(r)
    missing_exports = sorted(ce - rex)
    extra_exports = sorted(rex - ce)
    gpl_mismatch = sorted((cg - rg) | (rg - cg))
    missing_funcs = sorted(cf - (rf | rex))
    verdict = 'OK'
    if missing_exports or extra_exports or gpl_mismatch:
        verdict = 'EXPORT_MISMATCH'
    elif missing_funcs:
        verdict = 'FUNC_GAP'
    out.append({'path': rel, 'verdict': verdict, 'missing_exports': missing_exports,
                'extra_exports': extra_exports, 'gpl_mismatch': gpl_mismatch,
                'missing_funcs': missing_funcs[:10]})
Path('/home/ubuntu/w18/parity.json').write_text(json.dumps(out, indent=1))
from collections import Counter
print(Counter(x['verdict'] for x in out))
print('checked', len(out))

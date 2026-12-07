import json, re, sys
from pathlib import Path
out = Path('/home/ubuntu/w18/errors.json')
logs = Path('/home/ubuntu/w18-evidence/logs')
rows = {}
for tsv in ['/home/ubuntu/w18-evidence/gA.tsv', '/home/ubuntu/w18-evidence/gB.tsv']:
    p = Path(tsv)
    if not p.exists():
        continue
    for line in p.read_text().splitlines():
        parts = line.split('\t')
        if len(parts) < 5 or parts[0] != 'FAIL':
            continue
        rows[parts[4]] = parts
errs = {}
for rs in rows:
    cands = list(logs.glob(f'*{rs.replace("/", "_")}.log'))
    txt = '\n'.join(l for l in cands[0].read_text(errors='replace').splitlines()
                    if re.match(r'^(error|  -->|\s+\||\s+=)', l)) if cands else ''
    errs[rs] = txt[:12000]
out.write_text(json.dumps(errs))
print('errors', len(errs), 'bytes', out.stat().st_size)

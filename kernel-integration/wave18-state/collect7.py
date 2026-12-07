import json,re
from pathlib import Path
logs=Path('/home/ubuntu/w18-evidence7/logs'); tsv=Path('/home/ubuntu/w18-evidence7/gN.tsv')
out={}
for line in tsv.read_text().splitlines():
    p=line.split('\t')
    if len(p)<5 or p[0]!='FAIL': continue
    rs=p[4]; cands=list(logs.glob('*'+rs.replace('/','_')+'.log'))
    txt='\n'.join(l for l in cands[0].read_text(errors='replace').splitlines() if re.match(r'^(error|  -->|\s+\||\s+=)',l)) if cands else ''
    out[rs]=txt[:12000]
Path('/home/ubuntu/w18/errors7.json').write_text(json.dumps(out))
print('errors',len(out))

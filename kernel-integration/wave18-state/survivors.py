import re
from pathlib import Path
root=Path('/home/ubuntu/kernel2')
ver=set(l.strip() for l in Path('/tmp/verified_rs.txt').read_text().splitlines() if l.strip())
cur=set()
for mk in root.rglob('Makefile'):
    t=mk.read_text(errors='ignore')
    d=mk.parent.relative_to(root)
    for m in re.finditer(r'(?<![A-Za-z0-9_.-])([A-Za-z0-9_.-]+)_rust\.o', t):
        rel=(str(d)+'/'+m.group(1)+'_rust.rs').lstrip('./')
        if (root/rel).exists(): cur.add(rel)
new=sorted(cur-ver)
Path('/tmp/new_survivors.txt').write_text('\n'.join(new)+'\n')
print('current',len(cur),'verified',len(ver),'new',len(new))

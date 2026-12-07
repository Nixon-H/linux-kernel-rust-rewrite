import re
from pathlib import Path
root=Path('/home/ubuntu/kernel2')
pat=re.compile(r'\b(todo!|unimplemented!|unreachable!\(\)|panic!|TODO|FIXME|XXX|stub|not implemented)\b', re.I)
hits=[]
for rs in root.rglob('*_rust.rs'):
    t=rs.read_text(errors='ignore')
    m=[]
    for i,l in enumerate(t.splitlines(),1):
        if pat.search(l) and not l.strip().startswith('//!'):
            m.append(f'{i}:{l.strip()[:100]}')
    if m: hits.append((str(rs.relative_to(root)),m))
out=Path('/home/ubuntu/w18/stubscan.txt')
with out.open('w') as f:
    for p,m in hits:
        f.write(p+'\n')
        for x in m[:6]: f.write('  '+x+'\n')
print('files_with_markers',len(hits),'total_rust',sum(1 for _ in root.rglob('*_rust.rs')))

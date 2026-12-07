import re
from pathlib import Path
root=Path('/home/ubuntu/zcode-lockdep-src'); n=0
for mk in root.rglob('Makefile'):
    try: lines=mk.read_text().splitlines(keepends=True)
    except Exception: continue
    out=[]
    for l in lines:
        m=re.match(r'^obj-y \+= ([A-Za-z0-9_.-]+)\.o\s*$', l)
        if m and (mk.parent/(m.group(1)+'_rust.rs')).exists():
            n+=1; print('drop', mk.relative_to(root), m.group(1)); continue
        out.append(l)
    t=''.join(out)
    if t!=''.join(lines): mk.write_text(t)
print('dropped',n)
